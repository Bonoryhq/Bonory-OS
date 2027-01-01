"""Generate silent playback copies. Keep both master files untouched."""
from pathlib import Path
import subprocess
import imageio_ffmpeg

assets = Path('launcher/app/src/main/assets')
out = assets / 'eco'
out.mkdir(exist_ok=True)
for source, target in [('gh_genshin_yae-mikos-moonlit.1920x1080.mp4','moon.mp4'),
                       ('gh_not_yet_categorized_Video Project 8.mp4','tree.mp4')]:
    subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), '-v','error','-y','-i',
                    str(assets/'seed/packs/pack_1796652873616'/source),
                    '-an','-vf','fps=20,scale=1280:720:flags=lanczos','-c:v','libx264',
                    '-pix_fmt','yuv420p','-preset','fast','-crf','19','-movflags','+faststart',
                    str(out/target)], check=True)
