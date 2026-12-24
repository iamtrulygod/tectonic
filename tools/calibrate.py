"""Run several seeds of the headless simulation side by side and compare them with Earth.

usage: python tools/calibrate.py [--seeds 1,2,3,4] [--exe path] [headless options, default: --level 5 --every 10 --coarse, that is without the finer finish]
Needs `cargo build --release` first. Takes about five minutes on four cores at level 5.
"""
import re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target/release" / ("headless.exe" if sys.platform == "win32" else "headless")
COLS = "t Tp Q pl v cont vol land sea T co2 lgO2 ice age ridge sub volc ero super elev depth rain wood green runoff sed sol inland flood lakes".split()
EARTH = dict(Tp=1350, Q=46, pl=15, v=40, cont=41, vol=1, land=29, T=14, co2=280, lgO2=0, ice=10, age=64,
             ridge=3.4, sub=3.4, volc=28, ero=50, elev=800, depth=3700, rain=0.8, wood=40, green=70, runoff=36, sed=17.8, sol=4, inland=18, flood=31, lakes=2)

args = sys.argv[1:]
if "--exe" in args:
    i = args.index("--exe")
    EXE = Path(args[i + 1])
    del args[i:i + 2]
seeds = [1, 2, 3, 4]
if "--seeds" in args:
    i = args.index("--seeds")
    seeds = [int(s) for s in args[i + 1].split(",")]
    del args[i:i + 2]
args = args or ["--level", "5", "--every", "10", "--coarse"]
# Other programs keep the processor when they need it.
low = {"creationflags": subprocess.BELOW_NORMAL_PRIORITY_CLASS} if sys.platform == "win32" else {}
jobs = {s: subprocess.Popen([EXE, "--seed", str(s), "--threads", "1", "--events", *args],
                            stdout=subprocess.PIPE, text=True, encoding="utf8", **low) for s in seeds}
runs = {}
# Read them all at once: a run whose output nobody reads fills its pipe and stops.
with ThreadPoolExecutor(len(jobs)) as pool:
    texts = dict(zip(jobs, pool.map(lambda p: p.communicate()[0], jobs.values())))
for s, text in texts.items():
    rows = [dict(zip(COLS, map(float, l.split()))) for l in text.splitlines() if re.match(r"^ *-?\d+ +\d+ ", l)]
    runs[s] = (rows, text)

line = lambda name, vals: print(f"{name:>8} " + " ".join(f"{v:>6}" for v in vals))
def average(rows, c):
    late = [r[c] for r in rows if r["t"] > rows[-1]["t"] - 250]
    return sum(late) / len(late)


def thin(rows):
    """One row every 250 Myr."""
    return [next(r for r in rows if r["t"] >= t) for t in range(-3750, 0, 250) if rows[-1]["t"] >= t] + rows[-1:]


print("Average of the last 250 Myr of each run")
line("", EARTH)
line("Earth", (f"{v:g}" for v in EARTH.values()))
for s, (rows, _) in runs.items():
    line(f"seed {s}", (f"{average(rows, c):.4g}" for c in EARTH))
for col, name in [("vol", "Crust volume"), ("Tp", "Mantle temperature"), ("land", "Land %"), ("flood", "Continents under the sea, %"), ("lakes", "Continents under lakes, %"), ("T", "Surface temperature"),
                  ("sed", "Sediment to the sea, Gt/yr"), ("super", "Largest continent's share"), ("v", "Plate speed")]:
    print(f"\n{name} at", *(f"{r['t']:.0f}" for r in thin(runs[seeds[0]][0])))
    for s, (rows, _) in runs.items():
        line(f"seed {s}", (f"{r[col]:g}" for r in thin(rows)))
for s, (_, text) in runs.items():
    print(f"\nseed {s}")
    for l in text.splitlines():
        if re.search(r"Supercontinent:|Climate:|^water|^yearly|^space|^mass|^felsic|^seed|^continents|^rivers|^budget|^crust budget|^flicker|^plants|^green", l):
            print("  ", l.strip())
