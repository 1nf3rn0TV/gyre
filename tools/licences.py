"""Writes LICENCES.txt: every package inside gyre.exe, with its licence text. Every release carries this file.

    python tools/licences.py [LICENCES.txt]

A few packages are published without their licence. Those texts were taken from their repositories and lie in
tools/licences, named after the package.
"""
import json, os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEXTS = ("license", "licence", "copying", "copyright", "notice", "unlicense")

inside = {}
for target in ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"):
    meta = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
                                     cwd=ROOT, check=True, capture_output=True).stdout.decode("utf8"))
    packages = {p["id"]: p for p in meta["packages"]}
    needs = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])] for n in meta["resolve"]["nodes"]}
    # only what ends up in the app: nothing that is just used to build or test it
    seen, todo = set(), [p["id"] for p in meta["packages"] if p["name"] == "gyre-app"]
    while todo:
        at = todo.pop()
        if at not in seen:
            seen.add(at)
            todo += needs[at]
    inside |= {i: packages[i] for i in seen if packages[i]["source"]}
inside = sorted(inside.values(), key=lambda p: (p["name"], p["version"]))


def licences(folder):
    """The licence files of a package, also when they have a folder of their own."""
    here = [os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.lower().startswith(TEXTS)]
    files = [f for f in here if os.path.isfile(f)]
    for d in here:
        if os.path.isdir(d):
            files += [os.path.join(d, f) for f in sorted(os.listdir(d)) if os.path.isfile(os.path.join(d, f))]
    return files


OURS = os.path.join(ROOT, "tools", "licences")

texts, missing = {}, []
for p in inside:
    found = licences(os.path.dirname(p["manifest_path"]))
    if not found:
        # what we keep ourselves, or the text that came with another version of it
        name = "encoding-index" if p["name"].startswith(("encoding-index", "encoding_index")) else p["name"]
        # These crates share LICENSE-MIT in the root of the AccessKit repository.
        if name in ("accesskit_consumer", "accesskit_windows") and p["repository"] == "https://github.com/AccessKit/accesskit" and "MIT" in p["license"]:
            name = "accesskit"
        ours = os.path.join(OURS, f"{name}.txt")
        others = [licences(os.path.dirname(o["manifest_path"])) for o in inside if o["name"] == p["name"]]
        found = [ours] if os.path.exists(ours) else next((o for o in others if o), [])
    if not found:
        missing.append(p["name"])
    for f in found:
        with open(f, encoding="utf8", errors="replace") as file:
            text = "\n".join(line.rstrip() for line in file.read().strip().splitlines())
        texts.setdefault(text, []).append(f"{p['name']} {p['version']}")
# the fonts lie in the app too
FONTS = os.path.join(ROOT, "crates", "gyre-app", "fonts")
fonts = sorted(f[:-4] for f in os.listdir(FONTS) if f.endswith(".ttf"))
for n in fonts:
    with open(os.path.join(FONTS, f"{n}-LICENCE.txt"), encoding="utf8") as file:
        text = "\n".join(line.rstrip() for line in file.read().strip().splitlines())
    texts.setdefault(text, []).append(f"the font {n.replace('-', ' ').title()}")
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
