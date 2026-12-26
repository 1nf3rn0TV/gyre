"""Writes LICENCES.txt: every package inside gyre.exe, with its licence text. Every release carries this file.

    python tools/licences.py [LICENCES.txt]
"""
import json, os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEXTS = ("license", "licence", "copying", "copyright", "notice", "unlicense")

meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
                                 cwd=ROOT, check=True, capture_output=True).stdout.decode("utf8"))
packages = {p["id"]: p for p in meta["packages"]}
needs = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])] for n in meta["resolve"]["nodes"]}

# only what ends up in the app: nothing that is just used to build or test it
inside, todo = set(), [p["id"] for p in meta["packages"] if p["name"] == "gyre-app"]
while todo:
    at = todo.pop()
    if at not in inside:
        inside.add(at)
        todo += needs[at]
inside = sorted((packages[i] for i in inside if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))

texts, missing = {}, []
for p in inside:
    folder = os.path.dirname(p["manifest_path"])
    found = [f for f in sorted(os.listdir(folder)) if f.lower().startswith(TEXTS) and os.path.isfile(os.path.join(folder, f))]
    if not found:
        missing.append(p["name"])
    for f in found:
        with open(os.path.join(folder, f), encoding="utf8", errors="replace") as file:
            text = "\n".join(line.rstrip() for line in file.read().strip().splitlines())
        texts.setdefault(text, []).append(f"{p['name']} {p['version']}")
if missing:
    sys.exit(f"no licence text for: {', '.join(missing)}")

line = "=" * 100
with open(f"{ROOT}/NOTICE.md", encoding="utf8") as file:
    notice = file.read().strip()
out = [f"What is inside Gyre, and under which licence.\n\nGyre itself is licensed under Apache-2.0, see LICENSE.\nIt is written in Rust, whose standard library is licensed under MIT or Apache-2.0, "
       f"Copyright (c) The Rust Project Contributors.\n\n{line}\n\n{notice}\n\n{line}\n\n# Packages\n"]
out += [f"{p['name']} {p['version']}, {p['license']}" + (f", {p['repository']}" if p["repository"] else "") for p in inside]
for text, names in sorted(texts.items(), key=lambda t: (-len(t[1]), t[1])):
    out.append(f"\n{line}\n{', '.join(dict.fromkeys(names))}\n{line}\n\n{text}")
path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "LICENCES.txt")
with open(path, "w", encoding="utf8", newline="\n") as file:
    file.write("\n".join(out) + "\n")
print(f"{len(inside)} packages, {len(texts)} texts, {os.path.getsize(path) // 1024} KB")
