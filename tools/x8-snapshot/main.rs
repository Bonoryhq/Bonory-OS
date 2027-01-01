use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::{self, Read},
    path::Path,
    process::{Command, ExitCode, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Map = BTreeMap<String, String>;
fn check(ok: bool, what: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(what.to_owned().into())
    }
}
fn digest(mut src: impl Read, expected: &str, name: &str) -> Result<u64> {
    let mut child = Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-binary"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let count = io::copy(&mut src, &mut child.stdin.take().unwrap());
    let out = child.wait_with_output()?;
    let hash: String = out.stdout.iter().map(|b| format!("{b:02x}")).collect();
    check(
        out.status.success() && hash == expected,
        &format!("SHA-256 {name}"),
    )?;
    Ok(count?)
}
fn manifest(dir: &Path, file: &str) -> Result<Map> {
    let mut m = Map::new();
    for line in fs::read_to_string(dir.join(file))?.lines() {
        let (hash, name) = line.split_once("  ").ok_or("manifest format")?;
        check(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                && hash.len() == 64
                && hash.bytes().all(|c| c.is_ascii_hexdigit())
                && m.insert(name.into(), hash.to_lowercase()).is_none(),
            file,
        )?;
    }
    Ok(m)
}
fn verify(dir: &Path, required: &[&str]) -> Result<Map> {
    let m = manifest(dir, "SHA256SUMS")?;
    for &name in required {
        check(m.contains_key(name), name)?;
    }
    for (name, hash) in &m {
        let file = dir.join(name);
        check(file.symlink_metadata()?.is_file(), name)?;
        digest(File::open(file)?, hash, name)?;
    }
    println!("OK  SHA256SUMS  {} files", m.len());
    Ok(m)
}
fn calibration(dir: &Path) -> Result<Map> {
    verify(
        dir,
        &[
            "motor",
            "keyStone.xml",
            "properties.txt",
            "sources.txt",
            "README.md",
        ],
    )?;
    let mut m = Map::new();
    for line in fs::read_to_string(dir.join("properties.txt"))?.lines() {
        let (k, v) = line.split_once('=').ok_or("property format")?;
        check(m.insert(k.into(), v.into()).is_none(), "duplicate property")?;
    }
    for k in [
        "ro.stellamore.devicetype",
        "ro.build.display.id",
        "ro.boot.slot_suffix",
        "persist.stm.motor_speed",
        "persist.stm.motor_step",
    ] {
        check(m.get(k).is_some_and(|s| !s.is_empty()), k)?;
    }
    for (key, n) in [
        ("persist.vendor.hwc.keystone", 8),
        ("persist.sys.sensor.baseangle", 4),
        ("persist.vendor.hwc.keystone.debug", 8),
    ] {
        let mut values = m.get(key).ok_or(key)?.split(',');
        check(
            values.clone().count() == n
                && values.all(|v| v.parse::<f64>().is_ok_and(f64::is_finite)),
            key,
        )?;
    }
    let motor = fs::read(dir.join("motor"))?;
    let digits = std::str::from_utf8(&motor)?.trim_end_matches('\0');
    check(
        motor.len() == 4 && !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()),
        "motor",
    )?;
    m.insert("motor".into(), digits.into());
    let xml = fs::read_to_string(dir.join("keyStone.xml"))?;
    check(!xml.contains("<!DOCTYPE"), "DTD")?;
    for (name, path) in [
        (
            "keyStonePointState",
            "/map/int[@name='keyStonePointState']/@value",
        ),
        ("keyStoneAxis", "/map/string[@name='keyStoneAxis']"),
    ] {
        let out = Command::new("/usr/bin/xmllint")
            .args(["--nonet", "--xpath", &format!("string({path})")])
            .arg(dir.join("keyStone.xml"))
            .output()?;
        let value = String::from_utf8(out.stdout)?.trim().to_owned();
        check(out.status.success() && !value.is_empty(), name)?;
        m.insert(name.into(), value);
    }
    m["keyStonePointState"].parse::<i32>()?;
    check(
        m["keyStoneAxis"] == m["persist.vendor.hwc.keystone.debug"],
        "XML / HWC mismatch",
    )?;
    println!("OK  motor record, XML, HWC, sensor");
    Ok(m)
}
fn firmware(dir: &Path, cal: &Map) -> Result<()> {
    let files = verify(
        dir,
        &[
            "layout.txt",
            "logical-partitions.txt",
            "images.sha256",
            "prefix.sha256",
            "README.md",
        ],
    )?;
    let layout = fs::read_to_string(dir.join("layout.txt"))?;
    let mut header = layout.lines();
    for key in [
        "ro.stellamore.devicetype",
        "ro.build.display.id",
        "ro.boot.slot_suffix",
    ] {
        check(header.next() == Some(cal[key].as_str()), key)?;
    }
    println!("OK  model, build, slot");
    let mut sectors = BTreeMap::from([("mmcblk0boot0", 8192u64), ("mmcblk0boot1", 8192)]);
    for line in layout.lines().filter(|l| l.starts_with("mmcblk0p")) {
        let mut fields = line.split_whitespace();
        sectors.insert(
            fields.next().unwrap(),
            fields.nth(1).ok_or("layout")?.parse()?,
        );
    }
    let mut parts = BTreeMap::from([("mmcblk0-prefix.img".to_owned(), 36u64 << 20)]);
    for line in layout.lines() {
        if let Some((left, right)) = line.split_once(" -> ") {
            let name = left.split_whitespace().last().ok_or("partition")?;
            if matches!(name, "mmcblk0" | "userdata" | "frp" | "metadata") {
                continue;
            }
            let device = right.rsplit('/').next().unwrap();
            let size = sectors
                .get(device)
                .ok_or("partition size")?
                .checked_mul(512)
                .ok_or("overflow")?;
            check(parts.insert(format!("{name}.img"), size).is_none(), name)?;
        }
    }
    let mut hashes = manifest(dir, "images.sha256")?;
    let prefix = manifest(dir, "prefix.sha256")?;
    check(
        prefix.len() == 1 && prefix.contains_key("mmcblk0-prefix.img") && hashes.len() == 30,
        "prefix",
    )?;
    hashes.extend(prefix);
    check(
        parts.len() == 31 && parts.keys().eq(hashes.keys()),
        "X8 partition list",
    )?;
    let mut total = 0u64;
    for (name, len) in parts {
        let gz = format!("{name}.gz");
        check(files.contains_key(&gz), &gz)?;
        let mut gzip = Command::new("/usr/bin/gzip")
            .arg("-dc")
            .stdin(File::open(dir.join(gz))?)
            .stdout(Stdio::piped())
            .spawn()?;
        let count = digest(gzip.stdout.take().unwrap(), &hashes[&name], &name);
        check(gzip.wait()?.success() && count? == len, &name)?;
        total = total.checked_add(len).ok_or("size overflow")?;
        println!("OK  {name}  {len}");
    }
    println!("OK  31 images, {total} bytes");
    Ok(())
}
fn run() -> Result<bool> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    check(matches!(args.len(),2|3),"Usage: x8-snapshot FIRMWARE CALIBRATION [NEW_CALIBRATION] | x8-snapshot --compare CALIBRATION NEW_CALIBRATION")?;
    let cal = calibration(Path::new(&args[1]))?;
    if args[0] != "--compare" {
        firmware(Path::new(&args[0]), &cal)?;
    } else {
        check(args.len() == 3, "missing NEW_CALIBRATION")?;
    }
    let mut changed = false;
    if args.len() == 3 {
        let other = calibration(Path::new(&args[2]))?;
        for key in cal.keys().chain(other.keys()).collect::<BTreeSet<_>>() {
            if cal.get(key) != other.get(key) {
                println!("DIFF  {key:?}");
                changed = true;
            }
        }
        if !changed {
            println!("OK  identical calibration fields");
        }
    }
    Ok(changed)
}
fn main() -> ExitCode {
    match run() {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(2),
        Err(e) => {
            eprintln!("ERROR  {e}");
            ExitCode::FAILURE
        }
    }
}
