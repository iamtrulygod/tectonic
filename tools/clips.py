"""Record one-second clips of the app's replay, spread over the planet's history, and measure flicker.

usage: python tools/clips.py OUT_DIR [--planet file.planet] [--exe path] [--level 6] [--seed 1] [--layer Natural] [--frames 20] [--finish 1]
A clip covers 40 million years, what the app replays in a second. For each clip this writes a sheet of
all frames and an animated GIF. Flicker is the share of the map that turns from land to sea or lake, or the
other way, and is back two frames later. Rivers do not count: they are expected to move. Needs `cargo build --release` first.
"""
import argparse, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
read = argparse.ArgumentParser()
read.add_argument("out", type=Path)
read.add_argument("--exe", default=str(ROOT / "target/release" / ("tectonic.exe" if sys.platform == "win32" else "tectonic")))
read.add_argument("--planet", help="a saved planet, which spares computing a new one")
for key, usual in dict(level="6", seed="1", layer="Natural", frames="20", finish="1").items():
    read.add_argument("--" + key, default=usual)
opt = vars(read.parse_args())
out = opt["out"]
print(f"{opt['exe']}, " + (opt["planet"] or f"level {opt['level']}, seed {opt['seed']}"), flush=True)
starts = [-3600, -3100, -2600, -2100, -1600, -1100, -600, -40]
n = int(opt["frames"])
times = [[s + 40 * k / (n - 1) for k in range(n)] for s in starts]
out.mkdir(parents=True, exist_ok=True)
name = lambda c, k: f"c{c}_{k:02}.png"

if not all((out / name(c, k)).exists() for c in range(len(starts)) for k in range(n)):
    jobs = []
    for c, ts in enumerate(times):
        for k, t in enumerate(ts):
            jobs += ["--next"] if jobs else []
            jobs += ["--shot", name(c, k), "--at", f"{t:.2f}"]
            if len(jobs) == 4:
                jobs += ["--layer", opt["layer"], "--proj", "mollweide", "--lat", "0", "--lon", "0", "--zoom", "1", "--lines", "off"]
    which = ["--open", str(Path(opt["planet"]).resolve())] if opt["planet"] else ["--level", opt["level"], "--seed", opt["seed"], *([] if opt["finish"] == "1" else ["--coarse"])]
    subprocess.run([opt["exe"], "--to", "0", "--size", "1200x760", *which, *jobs],
                   cwd=out, check=True, stdout=subprocess.DEVNULL)


def view(path):
    """The map alone, without the panels, which keep their share of a window of this size."""
    im = Image.open(path).convert("RGB")
    w, h = im.size
    return im.crop((int(w * 0.18), int(h * 0.225), int(w * 0.713), int(h * 0.652))).resize((640, 330), 3)


yy, xx = np.mgrid[-1:1:330j, -1:1:640j]
MAP = xx**2 + yy**2 < 0.94  # the oval of the map, less its rim


def wet(im):
    """Where the map shows water: more blue than red, and not ice."""
    a = np.asarray(im).astype(int)
    return (a[..., 2] > a[..., 0] + 12) & (a[..., 0] < 150)


def patches(m):
    """Without lines and dots under three pixels across, about 180 km."""
    grid = np.lib.stride_tricks.sliding_window_view
    whole = grid(np.pad(m, 1), (3, 3)).all((2, 3))
    return grid(np.pad(whole, 1), (3, 3)).any((2, 3))


for c, ts in enumerate(times):
    ims = [view(out / name(c, k)) for k in range(n)]
    sheet = Image.new("RGB", (640 * 3, 330 * 7))
    for k, im in enumerate(ims[:21]):
        sheet.paste(im, (k % 3 * 640, k // 3 * 330))
    sheet.save(out / f"sheet{c}.png")
    ims[0].save(out / f"clip{c}.gif", save_all=True, append_images=ims[1:], duration=1000 // n, loop=0)
    a = [wet(im) for im in ims]
    turn = [patches(a[k] != a[k - 1])[MAP].mean() * 100 for k in range(1, n)]
    back = [patches((a[k - 1] != a[k]) & (a[k + 1] == a[k - 1]))[MAP].mean() * 100 for k in range(1, n - 1)]
    print(f"{ts[0]:6.0f} Myr: each frame changes {np.mean(turn):.2f}% of the map (most {max(turn):.2f}%), {np.mean(back):.3f}% flickers (most {max(back):.3f}%)", flush=True)
