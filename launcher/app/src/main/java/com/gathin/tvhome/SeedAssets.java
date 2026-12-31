package com.gathin.tvhome;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.AssetManager;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;

/**
 * Unpacks bundled user config, and static wallpapers from APK assets/seed/
 * on first launch so the APK is self-contained on any TV.
 */
final class SeedAssets {

    private static volatile boolean checked;

    static void ensureSeeded(Context context) {
        if (checked) return;
        checked = true;
        File filesDir = context.getExternalFilesDir(null);
        if (filesDir == null) filesDir = context.getFilesDir();
        if (!filesDir.exists()) filesDir.mkdirs();

        AssetManager am = context.getAssets();
        File cfg = new File(filesDir, "config.json");
        if (!cfg.exists() || cfg.length() == 0) {
            copyAssetFile(am, "seed/config.json", cfg);
        }

        File wallpapersDir = new File(filesDir, "wallpapers");
        String[] existingWall = wallpapersDir.list();
        if (!wallpapersDir.exists() || existingWall == null || existingWall.length == 0) {
            copyAssetDir(am, "seed/wallpapers", wallpapersDir);
        }

    }

    private static void copyAssetDir(AssetManager am, String assetPath, File dstDir) {
        try {
            String[] items = am.list(assetPath);
            if (items == null || items.length == 0) return;
            if (!dstDir.exists()) dstDir.mkdirs();
            for (String name : items) {
                copyAssetFile(am, assetPath + "/" + name, new File(dstDir, name));
            }
        } catch (Throwable ignored) {}
    }

    private static void copyAssetFile(AssetManager am, String assetPath, File dst) {
        try (InputStream in = am.open(assetPath);
             OutputStream out = new FileOutputStream(dst)) {
            byte[] buf = new byte[32768];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        } catch (Throwable ignored) {
            dst.delete();
        }
    }
}
