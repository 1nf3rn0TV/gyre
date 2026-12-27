"""Skins people send with the form "Publish a skin". Run by .github/workflows/workshop.yml.

    python tools/workshop.py check gyre.exe out   check the skin in the issue and draw it, into the folder out
    python tools/workshop.py answer out           put it on a branch of its own and answer with the picture
    python tools/workshop.py publish              the label "accepted" was added: put it into the workshop

The text of the issue comes from a stranger. It is only ever handled as data, and never becomes part of a command.
"""
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILES = ("skin.toml", "wheel.glsl", "preview.jpg")
MARK = "<!-- gyre-workshop -->"


def event():
    return json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))


def run(*args, **kw):
    return subprocess.run(args, check=True, text=True, encoding="utf-8", capture_output=True, cwd=ROOT, **kw).stdout.strip()


def skin_of(body):
    """What was written into the field "The skin" of the form."""
    m = re.search(r"### The skin\s*\n(.*?)(?=\n### Anything to add|\n### Before you send it|\Z)", body.replace("\r\n", "\n"), re.S)
    return m.group(1).strip() if m else ""


def check(exe, out):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    text = out / "skin.txt"
    text.write_text(skin_of(event()["issue"]["body"] or ""), encoding="utf-8", newline="\n")
    r = subprocess.run([str(Path(exe).resolve()), "--pack", str(text), str(out)], text=True, encoding="utf-8", capture_output=True, timeout=300)
    answer = {"error": (r.stderr or "Gyre could not read it").strip()[:1500]}
    if r.returncode == 0:
        answer = json.loads(r.stdout.strip().splitlines()[-1])
    (out / "answer.json").write_text(json.dumps(answer, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(answer, ensure_ascii=False))


def plain(t):
    """Words of a stranger, without anything GitHub would turn into a link, a mention or a picture."""
    return re.sub(r"[^\w .,'-]", "", t)[:60].strip() or "This skin"


def say(repo, n, text):
    """One answer per skin, which changes with it."""
    old = [c["id"] for c in json.loads(run("gh", "api", f"repos/{repo}/issues/{n}/comments?per_page=100")) if c["body"].startswith(MARK) and c["user"]["login"] == "github-actions[bot]"]
    body = json.dumps({"body": f"{MARK}\n{text}"})
    where = ("PATCH", f"repos/{repo}/issues/comments/{old[0]}") if old else ("POST", f"repos/{repo}/issues/{n}/comments")
    run("gh", "api", "-X", where[0], where[1], "--input", "-", input=body)


def as_robot():
    run("git", "config", "user.name", "github-actions[bot]")
    run("git", "config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com")


def place(skin, by, number, today):
    """The folder for this skin and its meta.json, or why it cannot have that name."""
    if not re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", skin) or len(skin) > 48:
        return None, None, "The name needs a few plain letters or digits."
    at = ROOT / "workshop" / skin
    old = json.loads((at / "meta.json").read_text(encoding="utf-8")) if (at / "meta.json").exists() else None
    if old and old["by"].lower() != by.lower():
        return None, None, "There is already a skin with this name, made by someone else. Pick another name."
    meta = {"added": old["added"] if old else today, "by": by, "issue": number}
    return at, meta, None


def answer(out):
    e, out = event(), Path(out).resolve()
    repo, n, by = os.environ["GITHUB_REPOSITORY"], int(e["issue"]["number"]), e["issue"]["user"]["login"]
    a = json.loads((out / "answer.json").read_text(encoding="utf-8"))
    wrong, name = a.get("error"), plain(a.get("name", ""))
    at = meta = None
    if not wrong:
        at, meta, wrong = place(a["id"], by, n, datetime.date.today().isoformat())
    if wrong:
        quoted = "\n".join("    " + l for l in wrong.splitlines())
        say(repo, n, f"This skin cannot be published yet:\n\n{quoted}\n\nEdit the text above and it is checked again. In Gyre, **Paste skin** says the same and gives you a prompt that lets an AI fix it.")
        return
    at.mkdir(parents=True, exist_ok=True)
    for f in FILES:
        src = out / a["id"] / f
        if src.is_symlink() or not src.is_file() or src.stat().st_size > 2 << 20:
            sys.exit(f"{f} is missing or too large")
        shutil.copyfile(src, at / f)
    (at / "meta.json").write_text(json.dumps(meta) + "\n", encoding="utf-8")
    as_robot()
    branch = f"workshop/{n}"
    run("git", "checkout", "-B", branch)
    run("git", "add", "--", f"workshop/{a['id']}")
    if run("git", "status", "--porcelain", "--", "workshop"):
        run("git", "commit", "-m", f"Skin: {name}")
    run("git", "push", "--force", "origin", f"HEAD:refs/heads/{branch}")
    now = run("git", "rev-parse", "HEAD")
    say(repo, n, f"**{name}** works. This is how it looks:\n\n![{name}](https://raw.githubusercontent.com/{repo}/{now}/workshop/{a['id']}/preview.jpg)\n\nA person looks at it next. You can still change the text above, and this picture follows.")


def publish():
    e = event()
    repo, n = os.environ["GITHUB_REPOSITORY"], int(e["issue"]["number"])
    as_robot()
    run("git", "fetch", "origin", f"workshop/{n}")
    changed = [p for p in run("git", "diff", "--name-only", "HEAD...FETCH_HEAD").splitlines() if p]
    ids = {p.split("/")[1] for p in changed if p.startswith("workshop/")}
    if len(ids) != 1 or any(not p.startswith("workshop/") for p in changed):
        sys.exit(f"The branch changes something else: {changed}")
    skin = ids.pop()
    run("git", "checkout", "FETCH_HEAD", "--", f"workshop/{skin}")
    name = plain(re.search(r'(?m)^name\s*=\s*"(.*)"', (ROOT / "workshop" / skin / "skin.toml").read_text(encoding="utf-8")).group(1))
    run("git", "commit", "-m", f"Workshop: {name}")
    run("git", "push", "origin", "HEAD:refs/heads/main")
    run("git", "push", "origin", "--delete", f"workshop/{n}")
    # what a robot pushes starts nothing by itself
    run("gh", "workflow", "run", "site.yml", "--ref", "main")
    say(repo, n, f"**{name}** is in the workshop. In a few minutes everyone finds it in Gyre and on [its page](https://{repo.split('/')[0].lower()}.github.io/{repo.split('/')[1]}/workshop/#{skin}). Thank you for sharing it.\n\nTo publish a new version, send the form again with the same name.")
    run("gh", "issue", "close", str(n), "--repo", repo, "--reason", "completed")


if __name__ == "__main__":
    what, rest = (sys.argv[1:2] or [""])[0], sys.argv[2:]
    todo = {"check": check, "answer": answer, "publish": publish}.get(what)
    if not todo:
        sys.exit(__doc__)
    todo(*rest)
