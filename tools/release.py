"""Makes a release out of a push.

    python tools/release.py new 0.3.0 "The title"     writes the version and a file for what is new
    python tools/release.py say hello "The title"     writes a message that shows up as a card in every Gyre

Then write into the file it names, commit and push. GitHub tests and builds the version, puts it out, and every Gyre
fetches it by itself. The rest is for the workflow:

    python tools/release.py plan                      which version this is, and whether it is already out
    python tools/release.py text                      the words for the page of the release
    python tools/release.py feed <folder>             update.json, SHA256SUMS and the files for WinGet
"""
import datetime, hashlib, json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO, SITE = "1nf3rn0TV/gyre", "https://gyre.rip"
NOTES, NEWS = f"{ROOT}/.github/releases", f"{ROOT}/news"

INSTALL = f"""## Install

| | |
| --- | --- |
| **[Gyre-Setup-x64.exe](https://github.com/{REPO}/releases/download/v%V/Gyre-Setup-x64.exe)** | For almost every PC. Lets you pick what to add. No admin rights needed. |
| [Gyre-Setup-arm64.exe](https://github.com/{REPO}/releases/download/v%V/Gyre-Setup-arm64.exe) | The same for Windows on ARM, such as Snapdragon laptops. |
| [Gyre-x64.msi](https://github.com/{REPO}/releases/download/v%V/Gyre-x64.msi), [Gyre-arm64.msi](https://github.com/{REPO}/releases/download/v%V/Gyre-arm64.msi) | For everyone who uses a PC, in Program Files. |
| [gyre-windows-x64.zip](https://github.com/{REPO}/releases/download/v%V/gyre-windows-x64.zip), [gyre-windows-arm64.zip](https://github.com/{REPO}/releases/download/v%V/gyre-windows-arm64.zip) | Nothing to install: unpack and start. |

From 0.1.0, install once by hand. Later versions follow your update settings.

%S

## Code signing policy

%P The [code signing policy]({SITE}/docs/signing/) names who approves a release, and the [privacy page]({SITE}/docs/privacy/) explains local processing, automatic checks and optional online services."""
UNSIGNED = (f'This release is not signed yet, so Windows may show a blue "Windows protected your PC" window. [Check your download]({SITE}/docs/signing/), then choose *More info* and *Run anyway*.',
            "Gyre will apply to SignPath Foundation. Once it is approved, releases get free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).")
SIGNED = ("You need Windows 10 version 1903 or newer.",
          "Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).")


def stop(why):
    sys.exit(f"release.py: {why}")


def read(path):
    with open(path, encoding="utf8") as f:
        return f.read()


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf8", newline="\n") as f:
        f.write(text)


def version():
    return re.search(r'^version = "(.+)"$', read(f"{ROOT}/Cargo.toml"), re.M)[1]


def number(v):
    return [int(p) for p in v.split(".")]


def note(path):
    """The lines on top of a note, and its text."""
    raw = read(path).replace("\r\n", "\n")
    m = re.match(r"---\n(.*?)\n---\n?(.*)", raw, re.S)
    head = dict((k.strip(), v.strip()) for k, v in (l.split(":", 1) for l in m[1].splitlines() if ":" in l)) if m else {}
    return head, (m[2] if m else raw).strip()


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf8").stdout.strip()


def new(v, title):
    if not re.fullmatch(r"\d+\.\d+\.\d+", v):
        stop(f"{v} is not a version such as 0.3.0")
    if number(v) <= number(version()):
        stop(f"{v} does not come after {version()}")
    text = re.sub(r'^version = ".+"$', f'version = "{v}"', read(f"{ROOT}/Cargo.toml"), count=1, flags=re.M)
    write(f"{ROOT}/Cargo.toml", text)
    subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT, check=True)
    path = f"{NOTES}/v{v}.md"
    if not os.path.exists(path):
        write(path, f"---\ntitle: {title}\ndate: {datetime.date.today()}\n---\nWrite what is new here. **Bold**, lists, links and pictures work.\n")
    print(f"Gyre {v}. Now write {os.path.relpath(path, ROOT)}, commit and push.")


def say(name, title):
    if not re.fullmatch(r"[a-z0-9-]+", name):
        stop("the name has small letters, digits and dashes, such as new-skins")
    path = f"{NEWS}/{datetime.date.today()}-{name}.md"
    write(path, f"---\ntitle: {title}\n---\nWrite your message here.\n")
    print(f"Now write {os.path.relpath(path, ROOT)}, commit and push. Everyone gets it once the website is built.")


def plan():
    """For $GITHUB_OUTPUT. A version is new when it has notes and no tag."""
    v = version()
    out = bool(git("ls-remote", "--tags", "origin", f"refs/tags/v{v}"))
    notes = f"{NOTES}/v{v}.md"
    if not out and not os.path.exists(notes):
        print(f"::notice::Gyre {v} is not out, and has no {os.path.relpath(notes, ROOT)} yet, so there is no release.", file=sys.stderr)
    print(f"version={v}\nnew={'true' if not out and os.path.exists(notes) else 'false'}")
    print(f"title=Gyre {v}" + (f": {note(notes)[0]['title']}" if os.path.exists(notes) and note(notes)[0].get("title") else ""))


def text(signed=False):
    v = version()
    head, body = note(f"{NOTES}/v{v}.md")
    # the other languages of a note are folded away on GitHub
    body, *more = re.split(r"\n<!-- (\w\w) -->\n", body)
    for code, words in zip(more[::2], more[1::2]):
        body += f"\n\n<details><summary>{ {'fr': 'En français'}.get(code, code) }</summary>\n\n{words.strip()}\n\n</details>"
    if "Write what is new here." in body:
        stop(f"v{v}.md still has the words it came with")
    if p := head.get("picture"):
        body = f"![]({p if p.startswith('https://') else f'{SITE}/news/{p}'})\n\n{body}"
    if b := head.get("button"):
        label, to = (s.strip() for s in b.split("|", 1))
        body += f"\n\n**[{label}]({to})**"
    hint, policy = SIGNED if signed else UNSIGNED
    print(body + "\n\n" + INSTALL.replace("%V", v).replace("%S", hint).replace("%P", policy))


def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def feed(folder):
    v = version()
    base = f"https://github.com/{REPO}/releases/download/v{v}"
    entry = lambda name: {"url": f"{base}/{name}", "sha256": sha(os.path.join(folder, name))}
    notes = []
    for f in sorted((f for f in os.listdir(NOTES) if re.fullmatch(r"v\d+\.\d+\.\d+\.md", f)), key=lambda f: number(f[1:-3]), reverse=True)[:12]:
        head, _ = note(f"{NOTES}/{f}")
        day = head.get("date") or git("log", "-1", "--format=%cs", f[:-3]) or str(datetime.date.today())
        notes.append({"id": f[1:-3], "date": day, "text": read(f"{NOTES}/{f}")})
    out = {"version": v, "date": str(datetime.date.today()), "notes": notes,
           "files": {a: {"exe": entry(f"Gyre-Setup-{a}.exe"), "msi": entry(f"Gyre-{a}.msi")} for a in ("x64", "arm64")}}
    write(os.path.join(folder, "update.json"), json.dumps(out, ensure_ascii=False, indent=1) + "\n")
    names = sorted(f for f in os.listdir(folder) if f != "SHA256SUMS" and os.path.isfile(os.path.join(folder, f)))
    write(os.path.join(folder, "SHA256SUMS"), "".join(f"{sha(os.path.join(folder, f))}  {f}\n" for f in names))
    winget(v, out["files"], os.path.join(folder, "winget"))
    print(read(os.path.join(folder, "SHA256SUMS")))


def winget(v, files, folder):
    """The three files that the list of WinGet wants: https://github.com/microsoft/winget-pkgs"""
    top = f"PackageIdentifier: Yume.Gyre\nPackageVersion: {v}\n"
    end = lambda kind: f"ManifestType: {kind}\nManifestVersion: 1.10.0\n"
    schema = lambda kind: f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.1.10.0.schema.json\n\n"
    each = "".join(f"""- Architecture: {a}
  InstallerUrl: {f['exe']['url']}
  InstallerSha256: {f['exe']['sha256'].upper()}
""" for a, f in files.items())
    write(f"{folder}/Yume.Gyre.yaml", schema("version") + top + "DefaultLocale: en-US\n" + end("version"))
    write(f"{folder}/Yume.Gyre.installer.yaml", schema("installer") + top + f"""MinimumOSVersion: 10.0.18362.0
InstallerType: exe
Scope: user
InstallModes: [interactive, silent]
InstallerSwitches:
  Silent: /S
  SilentWithProgress: /S
  InstallLocation: /DIR="<INSTALLPATH>"
UpgradeBehavior: install
ReleaseDate: {datetime.date.today()}
Installers:
{each}""" + end("installer"))
    write(f"{folder}/Yume.Gyre.locale.en-US.yaml", schema("defaultLocale") + top + f"""PackageLocale: en-US
Publisher: Yume
PublisherUrl: https://github.com/1nf3rn0TV
PackageName: Gyre
PackageUrl: {SITE}/
License: Apache-2.0
LicenseUrl: https://github.com/{REPO}/blob/main/LICENSE
ShortDescription: Drag a file, press Shift, and a wheel converts it.
Tags: [convert, ffmpeg, images, open-source, pdf, video]
ReleaseNotesUrl: https://github.com/{REPO}/releases/tag/v{v}
""" + end("defaultLocale"))


COMMANDS = {"new": (new, 2), "say": (say, 2), "plan": (plan, 0), "text": (text, 0), "feed": (feed, 1)}
if __name__ == "__main__":
    name, args = (sys.argv[1:2] or [""])[0], sys.argv[2:]
    if name == "text" and args == ["--signed"]:
        text(True)
    elif name in COMMANDS and len(args) == COMMANDS[name][1]:
        COMMANDS[name][0](*args)
    else:
        stop(__doc__)
