"""Print the licences of all libraries in a build, which ask to be passed on with the program.

usage: python tools/notices.py x86_64-pc-windows-msvc > NOTICES.txt
"""
import json, re, subprocess, sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", sys.argv[1]],
                                 check=True, stdout=subprocess.PIPE).stdout)
used = {n["id"] for n in meta["resolve"]["nodes"]} - set(meta["workspace_members"])
libs = sorted((p for p in meta["packages"] if p["id"] in used), key=lambda p: (p["name"], p["version"]))
texts = {}  # The same text is printed once, with all libraries it belongs to.
print("Tectonic contains these libraries:\n")
for p in libs:
    print(f"{p['name']} {p['version']}: {p['license'] or 'see below'}, {p['repository'] or 'https://crates.io/crates/' + p['name']}")
    home = Path(p["manifest_path"]).parent
    for f in sorted([*home.glob("*"), *home.glob("fonts/*.txt"), *home.glob("LICENSES/*")]):
        if f.is_file() and (f.parent != home or re.match(r"(?i)(licen[sc]e|copying|copyright|notice|unlicense)", f.name)):
            texts.setdefault(f.read_text("utf-8", "replace").replace("\r\n", "\n").strip(), []).append(f"{p['name']} {p['version']}, {f.name}")
for text, of in texts.items():
    print("\n" + "=" * 100 + "\n" + "\n".join(of) + "\n" + "-" * 100 + "\n" + text)
