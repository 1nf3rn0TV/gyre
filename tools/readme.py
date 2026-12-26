"""Draws the README's moving pictures into docs/images/readme.

GitHub shows an SVG as a plain picture: no scripts and no outside fonts. So letters become outlines, all motion is CSS,
and the background is clear. Things that carry loose text come in two versions, for GitHub's dark and light pages.
The blades are traced from the formula in skins/spiral-glass/wheel.glsl, so this is the app's own wheel.

    python tools/readme.py        needs fonttools, brotli, numpy and contourpy, and `npm install` in site/
"""
import math, os, re
import contourpy
import numpy as np
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTS, ICONS = f"{ROOT}/site/node_modules/@fontsource-variable", f"{ROOT}/site/node_modules/@tabler/icons/icons/outline"
OUT = f"{ROOT}/docs/images/readme"
os.makedirs(OUT, exist_ok=True)

SPRING, GLIDE, SOFT, LAND = "cubic-bezier(.34,1.56,.64,1)", "cubic-bezier(.65,0,.35,1)", "cubic-bezier(.16,1,.3,1)", "cubic-bezier(.4,0,1,1)"
THEMES = {
    "dark": dict(ink="#f5f1f2", soft="#a9a2a6", chip="#19151a", edge="#ffffff", edge_a=".16", arms=".5", shade=("#0a0204", ".5")),
    "light": dict(ink="#17110f", soft="#635b5f", chip="#ffffff", edge="#1a0a0d", edge_a=".16", arms=".34", shade=("#5a0a14", ".16")),
}
n1 = lambda v: f"{v:.1f}".rstrip("0").rstrip(".").replace("-0", "0") if abs(v) < 0.05 else f"{v:.1f}".rstrip("0").rstrip(".")


class Face:
    """One weight of a font: outlines, widths and kerning."""

    def __init__(self, family, weight):
        self.font = instantiateVariableFont(TTFont(f"{FONTS}/{family}/files/{family}-latin-wght-normal.woff2"), {"wght": weight})
        self.id, self.em = f"{family[0]}{weight}", self.font["head"].unitsPerEm
        self.set, self.map = self.font.getGlyphSet(), self.font.getBestCmap()
        self.pairs = [s for s in self._pairs()]

    def _pairs(self):
        if "GPOS" not in self.font: return
        table = self.font["GPOS"].table
        wanted = {i for f in table.FeatureList.FeatureRecord if f.FeatureTag == "kern" for i in f.Feature.LookupListIndex}
        for i in sorted(wanted):
            for s in table.LookupList.Lookup[i].SubTable:
                s = getattr(s, "ExtSubTable", s)
                if s.LookupType == 2: yield s

    def kern(self, a, b):
        for s in self.pairs:
            if a not in s.Coverage.glyphs: continue
            if s.Format == 1:
                for r in s.PairSet[s.Coverage.glyphs.index(a)].PairValueRecord:
                    if r.SecondGlyph == b: return getattr(r.Value1, "XAdvance", 0) or 0
            else:
                r = s.Class1Record[s.ClassDef1.classDefs.get(a, 0)].Class2Record[s.ClassDef2.classDefs.get(b, 0)]
                if r.Value1: return getattr(r.Value1, "XAdvance", 0) or 0
        return 0

    def outline(self, name):
        pen = SVGPathPen(self.set, ntos=lambda v: str(round(v)))
        self.set[name].draw(pen)
        return pen.getCommands()

    def lay(self, text, spacing=0):
        """Glyph names with their places in font units, and the whole width."""
        x, out, before = 0, [], None
        for ch in text:
            name = self.map[ord(ch)]
            if before: x += self.kern(before, name) + spacing * self.em
            out.append((name, x)); x += self.set[name].width; before = name
        return out, x


HEAD, NAME, BODY, BOLD = Face("unbounded", 700), Face("unbounded", 600), Face("outfit", 400), Face("outfit", 600)


class Sheet:
    """An SVG being written."""

    def __init__(self, w, h, label):
        self.w, self.h, self.label = w, h, label
        self.defs, self.css, self.body, self.glyphs = [], [], [], {}

    def add(self, *parts): self.body.extend(parts)

    def text(self, x, y, text, size, face=BOLD, fill="#fff", anchor="middle", spacing=0, extra=""):
        places, wide = face.lay(text, spacing)
        k = size / face.em
        x -= {"start": 0, "middle": wide * k / 2, "end": wide * k}[anchor]
        bits = []
        for name, at in places:
            d = face.outline(name)
            if not d: continue
            key = f"{face.id}{len(self.glyphs)}" if (face.id, name) not in self.glyphs else self.glyphs[face.id, name][0]
            self.glyphs.setdefault((face.id, name), (key, d))
            bits.append(f'<use href="#{key}"' + (f' x="{round(at)}"' if at else "") + "/>")
        return f'<g transform="translate({n1(x)} {n1(y)}) scale({k:.5f} {-k:.5f})" fill="{fill}"{extra}>{"".join(bits)}</g>'

    def icon(self, name, x, y, size, color="#fff", width=2):
        src = open(f"{ICONS}/{name}.svg", encoding="utf8").read()
        paths = "".join(re.sub(r"\s+", " ", p) for p in re.findall(r"<(?:path|circle|rect|line|polyline)[^>]*/>", src) if "M0 0h24v24H0z" not in p)
        k = size / 24
        return f'<g transform="translate({n1(x - size / 2)} {n1(y - size / 2)}) scale({k:.3f})" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round">{paths}</g>'

    def move(self, name, seconds, keys, delay=0, once=False):
        """Keys are (second, css, easing until the next key)."""
        steps = "".join(f"{n1(min(t / seconds, 1) * 1000 / 10) if t % 1 == 0 else f'{t / seconds * 100:.2f}'}%{{{css}{f';animation-timing-function:{ease}' if ease else ''}}}" for t, css, *e in keys for ease in [e[0] if e else ""])
        self.css.append(f"@keyframes {name}{{{steps}}}.{name}{{animation:{name} {seconds}s {f'{delay}s ' if delay else ''}{'both' if once else 'infinite both'}}}")

    def save(self, name):
        glyphs = "".join(f'<path id="{key}" d="{d}"/>' for key, d in self.glyphs.values())
        text = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" role="img" aria-label="{self.label}">'
                f'<style>{"".join(self.css)}</style><defs>{glyphs}{"".join(self.defs)}</defs>{"".join(self.body)}</svg>')
        with open(f"{OUT}/{name}.svg", "w", encoding="utf8", newline="\n") as f: f.write(text)
        print(f"{name}.svg  {len(text) / 1024:.0f} KB")


# ---------- the wheel ----------
TWIST, TAU = 1.15, math.tau


def smooth(points, close=True):
    """A soft line through many points."""
    pts = [tuple(p) for p in points]
    mid = lambda a, b: ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    first = mid(pts[-1], pts[0]) if close else pts[0]
    d = [f"M{first[0]:.1f} {first[1]:.1f}"]
    for a, b in zip(pts, pts[1:] + (pts[:1] if close else [])):
        m = mid(a, b)
        d.append(f"Q{a[0]:.1f} {a[1]:.1f} {m[0]:.1f} {m[1]:.1f}")
    return "".join(d) + ("Z" if close else "")


def blade(count, index, radius, heat=0.0, points=76):
    """The outline of one slice, traced where the shader's distance is zero."""
    lin = np.linspace(-1.2, 1.2, 620)
    x, y = np.meshgrid(lin, lin)
    r, wide = np.hypot(x, y), TAU / count
    a = np.arctan2(x, y) + TWIST * (r - 0.7)
    turn = np.floor(a / wide + 0.5)
    angle, r1 = a - turn * wide, 1.0 + 0.065 * heat
    da = (np.abs(angle) - 0.5 * wide) * r / np.sqrt(1 + TWIST * TWIST * r * r)
    dr = np.abs(r - 0.5 * (0.46 + r1)) - 0.5 * (r1 - 0.46)
    k = 0.055
    m = np.maximum(k - np.abs(da - dr), 0) / k
    d = np.maximum(da, dr) + m * m * k * 0.25 + 0.012
    d = np.where(np.mod(turn, count) == index, d, 0.2)
    line = max(contourpy.contour_generator(x, y, d).lines(0.0), key=len)[:-1]
    step = np.hypot(*np.diff(np.vstack([line, line[:1]]), axis=0).T)
    at = np.concatenate([[0], np.cumsum(step)])
    loop = np.vstack([line, line[:1]])
    want = np.linspace(0, at[-1], points, endpoint=False)
    return smooth(np.c_[np.interp(want, at, loop[:, 0]), -np.interp(want, at, loop[:, 1])] * radius)


def arms(radius, count=11, seed=5, far=2.5, near=0.09):
    """The current: thin arms along the shader's own spiral."""
    rng, out = np.random.default_rng(seed), []
    for i in range(count):
        t = np.linspace(0, 1, 30)
        r = near * (far / near) ** (t * rng.uniform(0.82, 1.0) + rng.uniform(0, 0.06))
        half = rng.uniform(0.05, 0.17) * np.sin(np.pi * t) ** 0.8
        mid = TAU * (i + rng.uniform(-0.3, 0.3)) / count - 2.5 * np.log(r)
        side = [np.c_[np.sin(mid + s * half) * r, -np.cos(mid + s * half) * r] * radius for s in (1, -1)]
        out.append(f'<path opacity="{rng.uniform(0.35, 1):.2f}" d="{smooth(np.vstack([side[0], side[1][::-1]]))}"/>')
    return "".join(out)


def wheel_paint(s, R):
    """The colours every wheel shares. Places are measured from its middle."""
    s.defs.append(
        f'<radialGradient id="glass" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{n1(R * 1.07)}"><stop offset=".42" stop-color="#1b0509"/><stop offset=".72" stop-color="#2b070d"/><stop offset="1" stop-color="#470b14"/></radialGradient>'
        f'<radialGradient id="hot" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{n1(R * 1.07)}"><stop offset=".42" stop-color="#a30813"/><stop offset=".75" stop-color="#e01420"/><stop offset="1" stop-color="#ff3340"/></radialGradient>'
        f'<radialGradient id="flow" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{n1(R * 2.5)}"><stop offset=".03" stop-color="#ff1626" stop-opacity="0"/><stop offset=".12" stop-color="#ff1626" stop-opacity=".9"/><stop offset=".4" stop-color="#e2101f" stop-opacity=".62"/><stop offset="1" stop-color="#c00d1a" stop-opacity="0"/></radialGradient>'
        '<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb3b8"/><stop offset=".5" stop-color="#ff5a66" stop-opacity=".72"/><stop offset="1" stop-color="#ff3b49" stop-opacity=".42"/></linearGradient>'
        '<linearGradient id="rimhot" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff2f2"/><stop offset="1" stop-color="#ffb0b5"/></linearGradient>')


def rim(s, path, key, hot=False):
    """Light that gathers at the edge of the glass, on the inside only."""
    s.defs.append(f'<path id="{key}s" d="{path}"/><clipPath id="{key}"><use href="#{key}s"/></clipPath>')
    paint = "url(#rimhot)" if hot else "url(#rim)"
    lines = "".join(f'<use href="#{key}s" stroke-width="{w}" stroke-opacity="{o}"/>' for w, o in ((22, .07), (13, .11), (6.5, .2), (2.4, .8)))
    return f'<g clip-path="url(#{key})" fill="none" stroke="{paint}">{lines}</g>'


def wheel(s, count, R, key, spin="spin"):
    """All slices with the current running through them."""
    rims = [rim(s, blade(count, i, R), f"{key}{i}") for i in range(count)]
    shapes = "".join(f'<use href="#{key}{i}s"/>' for i in range(count))
    s.defs.append(f'<clipPath id="{key}">{shapes}</clipPath>')
    return f'<g fill="url(#glass)">{shapes}</g><g clip-path="url(#{key})" opacity=".5"><g class="{spin}"><use href="#arms" fill="url(#flow)"/></g></g>' + "".join(rims)


def lit(s, count, index, R, key):
    edge = rim(s, blade(count, index, R, heat=1.0), key, hot=True)
    return f'<use href="#{key}s" fill="url(#hot)"/>' + edge


def keycap(s, label, x, y, w, press, face="grey", icon=None, h=52, size=18, deep=7):
    """A key you want to press. `press` is the class that moves it down."""
    if "cap" not in s.__dict__:
        s.cap = True
        s.defs.append('<linearGradient id="kred" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f32633"/><stop offset="1" stop-color="#cf101c"/></linearGradient>'
                      '<linearGradient id="kgrey" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#34333b"/><stop offset="1" stop-color="#26252c"/></linearGradient>')
    low, line = ("#7f0811", "#ff8088") if face == "red" else ("#1b1a20", "#8d8b98")
    l, t = x - w / 2, y - h / 2
    _, wide = BOLD.lay(label)
    wide *= size / BOLD.em
    whole = wide + (30 if icon else 0)
    inside = (s.icon(icon, x - whole / 2 + 10, y, 21, width=2) if icon else "") + s.text(x + whole / 2, y + size * .35, label, size, anchor="end")
    return (f'<rect x="{n1(l)}" y="{n1(t + deep)}" width="{n1(w)}" height="{h}" rx="13" fill="{low}"/><rect x="{n1(l + .75)}" y="{n1(t + deep + .75)}" width="{n1(w - 1.5)}" height="{n1(h - 1.5)}" rx="12.3" fill="none" stroke="{line}" stroke-opacity=".3" stroke-width="1.5"/>'
            f'<g class="{press}"><rect x="{n1(l)}" y="{n1(t)}" width="{n1(w)}" height="{h}" rx="13" fill="url(#k{face if face == "red" else "grey"})"/>'
            f'<rect x="{n1(l + .75)}" y="{n1(t + .75)}" width="{n1(w - 1.5)}" height="{n1(h - 1.5)}" rx="12.3" fill="none" stroke="{line}" stroke-opacity=".42" stroke-width="1.5"/>{inside}</g>')


# ---------- the picture at the top: a file goes in, another comes out ----------
STORIES = [
    dict(name="Sunset", was="jpg", icon="photo", slots=["PNG", "WebP", "AVIF", "PDF", "GIF", "ICO", "TIFF", "BMP"], pick=1, past=6),
    dict(name="Surfing", was="mov", icon="movie", slots=["MP4", "WebM", "GIF", "MP3", "MKV", "WAV", "AVI", "M4A"], pick=2, past=6),
    dict(name="Demo take", was="wav", icon="music", slots=["MP3", "FLAC", "M4A", "OGG", "Opus", "AAC", "AIFF"], pick=0, past=5),
]


def chip(s, look, icon, name):
    _, wide = BOLD.lay(name)
    w = wide * 19 / BOLD.em + 74
    return w, (f'<rect x="{n1(-w / 2)}" y="-29" width="{n1(w)}" height="58" rx="15" fill="{look["chip"]}" stroke="{look["edge"]}" stroke-opacity="{look["edge_a"]}" stroke-width="1.5"/>'
               f'<rect x="{n1(-w / 2 + 9)}" y="-20" width="40" height="40" rx="10" fill="url(#kred)"/>' + s.icon(icon, -w / 2 + 29, 0, 24)
               + s.text(-w / 2 + 59, 6.6, name, 19, fill=look["ink"], anchor="start"))


def hero(theme):
    look, s = THEMES[theme], Sheet(1000, 440, "A file is dropped on the wheel and comes out in another format")
    R, cx, cy, each = 178, 500, 216, 5.0
    whole, left, right = each * len(STORIES), 160, 842
    wheel_paint(s, R)
    s.defs.append(f'<g id="arms">{arms(R)}</g>'
                  '<radialGradient id="fade"><stop offset="0" stop-color="#fff"/><stop offset=".5" stop-color="#fff" stop-opacity=".8"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>'
                  f'<mask id="far" maskUnits="userSpaceOnUse" x="-500" y="-216" width="1000" height="440"><ellipse rx="430" ry="214" fill="url(#fade)"/></mask>'
                  f'<radialGradient id="under" gradientUnits="userSpaceOnUse" cx="0" cy="6" r="{n1(R * 1.2)}"><stop offset=".78" stop-color="{look["shade"][0]}" stop-opacity="{look["shade"][1]}"/><stop offset="1" stop-color="{look["shade"][0]}" stop-opacity="0"/></radialGradient>'
                  f'<clipPath id="mid"><circle r="{n1(R * .4)}"/></clipPath>')
    s.css.append("@keyframes spin{to{transform:rotate(360deg)}}.spin{animation:spin 45s linear infinite}")
    s.add(f'<g transform="translate({cx} {cy})"><g mask="url(#far)" opacity="{look["arms"]}"><g class="spin"><use href="#arms" fill="url(#flow)"/></g></g>')

    small, full, gone = "opacity:0;transform:rotate(-64deg) scale(.62)", "opacity:1;transform:none", "opacity:0;transform:rotate(38deg) scale(.8)"
    def opens(ids):
        keys = [(0, small, "")] if 0 not in ids else []
        for i in ids:
            t = i * each
            keys += [(t, small, "linear"), (t + .72, small, SPRING), (t + 1.32, full, "linear"), (t + 4.05, full, LAND), (t + 4.45, gone, "steps(1)")]
        return keys + [(whole, small, "")]
    disc = (f'<circle r="{n1(R * .4)}" fill="#0c0306"/><g clip-path="url(#mid)" opacity=".5"><g class="spin"><use href="#arms" fill="url(#flow)"/></g></g>'
            f'<circle r="{n1(R * .4)}" fill="none" stroke="#fff" stroke-opacity=".13" stroke-width="1.6"/>')
    shade = f'<circle cy="6" r="{n1(R * 1.2)}" fill="url(#under)"/>'

    groups = {8: [i for i, x in enumerate(STORIES) if len(x["slots"]) == 8], 7: [i for i, x in enumerate(STORIES) if len(x["slots"]) == 7]}
    ring = TAU * R * .4
    for count, ids in groups.items():
        s.move(f"o{count}", whole, opens(ids))
        s.add(f'<g class="o{count}"{"" if 0 in ids else " opacity=" + chr(34) + "0" + chr(34)}>{shade}{wheel(s, count, R, f"c{count}")}{disc}')
        for i in ids:
            story, t = STORIES[i], i * each
            place = lambda k: (math.sin(TAU * k / count) * R * .73, -math.cos(TAU * k / count) * R * .73)
            hide = "" if i == 0 else ' opacity="0"'
            if len(ids) > 1:
                s.move(f"s{i}", whole, [(0, f"opacity:{int(i == 0)}", "steps(1)")] + ([(t, "opacity:1", "steps(1)")] if i else []) + [(t + each - .1, "opacity:0", "steps(1)"), (whole, f"opacity:{int(i == 0)}", "")])
                s.add(f'<g class="s{i}"{hide}>')
            # the slice the pointer crosses on its way, then the one that is picked
            s.move(f"p{i}", whole, [(0, "opacity:0", "linear"), (t + 1.34, "opacity:0", SOFT), (t + 1.5, "opacity:.85", "linear"), (t + 1.62, "opacity:.85", GLIDE), (t + 1.95, "opacity:0", "linear"), (whole, "opacity:0")])
            s.move(f"l{i}", whole, [(0, "opacity:0", "linear"), (t + 1.8, "opacity:0", SOFT), (t + 2.1, "opacity:1", "linear"), (t + 3.7, "opacity:1", GLIDE), (t + 4.1, "opacity:0", "linear"), (whole, "opacity:0")])
            s.add(f'<g class="p{i}" opacity="0">{lit(s, count, story["past"], R, f"q{i}")}</g><g class="l{i}">{lit(s, count, story["pick"], R, f"h{i}")}</g>')
            s.add(*[s.text(*(lambda p: (p[0], p[1] + 6))(place(k)), word, 17) for k, word in enumerate(story["slots"])])
            # the middle says what will happen
            s.add(s.text(0, -3, story["name"], 17))
            word = story["slots"][story["pick"]]
            s.move(f"a{i}", whole, [(0, "opacity:1", "linear"), (t + 1.8, "opacity:1", "linear"), (t + 1.92, "opacity:0", "linear"), (whole, "opacity:0")])
            s.move(f"b{i}", whole, [(0, "opacity:0", "linear"), (t + 1.9, "opacity:0", "linear"), (t + 2.02, "opacity:1", "linear"), (t + 3.16, "opacity:1", "linear"), (t + 3.24, "opacity:0", "linear"), (whole, "opacity:0")])
            s.move(f"d{i}", whole, [(0, "opacity:0;transform:scale(.7)", "linear"), (t + 3.2, "opacity:0;transform:scale(.7)", SPRING), (t + 3.55, "opacity:1;transform:none", "linear"), (t + each - .2, "opacity:1;transform:none", "steps(1)"), (whole, "opacity:0;transform:scale(.7)")])
            s.add(f'<g class="a{i}" opacity="0">{s.text(0, 20, "Convert", 15, fill="#cfc5c8")}</g><g class="b{i}">{s.text(0, 20, f"to {word}", 15, fill="#cfc5c8")}</g><g class="d{i}" opacity="0">{s.text(0, 20, "Done", 15, fill="#ff8b93")}</g>')
            # progress runs round the middle
            s.move(f"r{i}", whole, [(0, f"opacity:0;stroke-dashoffset:{ring:.0f}", "linear"), (t + 2.35, f"opacity:0;stroke-dashoffset:{ring:.0f}", "steps(1)"), (t + 2.4, f"opacity:1;stroke-dashoffset:{ring:.0f}", GLIDE), (t + 3.2, "opacity:1;stroke-dashoffset:0", "linear"), (t + 3.5, "opacity:1;stroke-dashoffset:0", GLIDE), (t + 3.9, "opacity:0;stroke-dashoffset:0", "linear"), (whole, "opacity:0;stroke-dashoffset:0")])
            s.add(f'<circle class="r{i}" opacity="0" r="{n1(R * .4)}" transform="rotate(-90)" fill="none" stroke="#ff2f3e" stroke-width="5" stroke-linecap="round" stroke-dasharray="{ring:.0f}"/>')
            if len(ids) > 1: s.add("</g>")
        s.add("</g>")
    s.add("</g>")

    # the key that opens it
    up, down = "transform:none", "transform:translateY(6px)"
    keys = [(0, up, "linear")]
    for i in range(len(STORIES)): keys += [(i * each + .52, up, SOFT), (i * each + .64, down, "linear"), (i * each + 1.2, down, SPRING), (i * each + 1.45, up, "linear")]
    s.move("press", whole, keys + [(whole, up)])
    s.add(keycap(s, "Shift", left, 330, 104, "press"))

    # the file on its way, and the new one coming out
    for i, story in enumerate(STORIES):
        t, count = i * each, len(story["slots"])
        a = TAU * story["pick"] / count
        dx, dy = cx + math.sin(a) * R * .73 - left, cy - math.cos(a) * R * .73 - cy
        w, art = chip(s, look, story["icon"], f'{story["name"]}.{story["was"]}')
        # the pointer holds the file by its corner, so the slice stays readable
        tip, held = (-w / 2 + 3, -21), .66
        off, there = "opacity:0;transform:translate(-70px,0)", f"transform:translate({dx + 8 - tip[0] * held:.0f}px,{dy + 13 - tip[1] * held:.0f}px)"
        s.move(f"f{i}", whole, [(0, off, "linear"), (t + .02, off, SOFT), (t + .5, "opacity:1;transform:none", "linear"), (t + .98, "opacity:1;transform:none", GLIDE), (t + 2.05, f"opacity:1;{there} scale({held})", "linear"), (t + 2.3, f"opacity:1;{there} scale({held})", LAND), (t + 2.52, f"opacity:0;{there} scale(.3)", "steps(1)"), (whole, off)])
        point = f'<g transform="translate({n1(tip[0])} {tip[1]}) scale(1.25)"><path d="M0 0 5.4 19.4 9.7 12.6 17.6 11.3Z" fill="#fff" stroke="#16090c" stroke-width="1.8" stroke-linejoin="round"/></g>'
        s.add(f'<g transform="translate({left} {cy})"><g class="f{i}"{"" if i == 0 else " opacity=" + chr(34) + "0" + chr(34)}>{art}{point}</g></g>')
        w, art = chip(s, look, "photo" if story["slots"][story["pick"]] == "GIF" else story["icon"], f'{story["name"]}.{story["slots"][story["pick"]].lower()}')
        frm = f"transform:translate({left + dx - right:.0f}px,{dy:.0f}px) scale(.3)"
        s.move(f"g{i}", whole, [(0, f"opacity:0;{frm}", "linear"), (t + 3.12, f"opacity:0;{frm}", SOFT), (t + 3.85, "opacity:1;transform:none", "linear"), (t + 4.55, "opacity:1;transform:none", LAND), (t + 4.92, "opacity:0;transform:translate(60px,0)", "steps(1)"), (whole, f"opacity:0;{frm}")])
        s.move(f"t{i}", whole, [(0, "transform:scale(0)", "linear"), (t + 3.6, "transform:scale(0)", SPRING), (t + 3.95, "transform:none", "linear"), (t + 4.93, "transform:none", "steps(1)"), (whole, "transform:scale(0)")])
        tick = f'<g transform="translate({n1(w / 2 - 5)} -26)"><g class="t{i}"><circle r="13" fill="#d8121f" stroke="{look["chip"]}" stroke-width="2.5"/>{s.icon("check", 0, 0, 16, width=3)}</g></g>'
        s.add(f'<g transform="translate({right} {cy})"><g class="g{i}"{"" if i == 0 else " opacity=" + chr(34) + "0" + chr(34)}>{art}{tick}</g></g>')
    s.save(f"wheel-{theme}")


def title(theme):
    """The name, with light passing over it, and one line on what it does."""
    look, s = THEMES[theme], Sheet(1000, 196, "Gyre. Drop a file on the wheel.")
    word, size, base = "Gyre", 112, 100
    places, wide = HEAD.lay(word, -.03)
    k = size / HEAD.em
    x = 500 - wide * k / 2
    for i, (name, at) in enumerate(places):
        s.css.append(f".g{i}{{animation:fall .9s {i * .09:.2f}s {SOFT} both}}")
        s.add(f'<g class="g{i}">{s.text(x + at * k, base, word[i], size, HEAD, look["ink"], "start")}</g>')
    s.css.append("@keyframes fall{from{opacity:0;transform:translateY(-46px)}}")
    shape = "".join(f'<path transform="translate({x + at * k:.1f} {base}) scale({k:.5f} {-k:.5f})" d="{HEAD.outline(name)}"/>' for name, at in places)
    s.defs.append(f'<clipPath id="word">{shape}</clipPath><linearGradient id="ray"><stop offset="0" stop-color="#ff1626" stop-opacity="0"/><stop offset=".5" stop-color="#ff1626"/><stop offset="1" stop-color="#ff1626" stop-opacity="0"/></linearGradient>')
    s.move("ray", 7, [(0, "transform:translateX(0)", "linear"), (1.4, "transform:translateX(0)", GLIDE), (3.6, f"transform:translateX({wide * k + 520:.0f}px)", "linear"), (7, f"transform:translateX({wide * k + 520:.0f}px)")])
    s.add(f'<g clip-path="url(#word)"><g class="ray"><rect x="{x - 260:.0f}" y="0" width="240" height="140" fill="url(#ray)" transform="skewX(-14)"/></g></g>')
    line, size, y = "Drop a file on the wheel.", 31, 158
    places, wide = BODY.lay(line)
    k = size / BODY.em
    x = 500 - wide * k / 2
    s.add(f'<g class="say">{s.text(x, y, line, size, BODY, look["ink"], "start")}</g>')
    s.css.append(f"@keyframes rise{{from{{opacity:0;transform:translateY(22px)}}}}.say{{animation:rise .9s .45s {SOFT} both}}")
    # two strokes under the last word, as if by hand
    a, b = x + places[line.index("wheel")][1] * k - 4, x + wide * k + 2
    at = lambda u, v: f"{a + (b - a) * u:.1f} {y + 7 + v * 15:.1f}"
    s.css.append("@keyframes draw{from{stroke-dashoffset:1}to{stroke-dashoffset:0}}.one,.two{stroke-dasharray:1}.one{animation:draw .5s 1.25s ease-out both}.two{animation:draw .45s 1.7s ease-out both}")
    s.add(f'<g fill="none" stroke="#f01a28" stroke-linecap="round"><path class="one" pathLength="1" stroke-width="3.2" d="M{at(.015, .46)}C{at(.2, .24)} {at(.42, .52)} {at(.62, .33)}S{at(.88, .2)} {at(.99, .26)}"/>'
          f'<path class="two" pathLength="1" stroke-width="2.5" d="M{at(.985, .5)}C{at(.8, .8)} {at(.58, .58)} {at(.4, .78)}S{at(.14, .76)} {at(.03, .96)}"/></g>')
    s.save(f"name-{theme}")


def menu():
    """The keys under the name. One after another they go down, like a hand running over them."""
    for i, (key, label, icon, face) in enumerate([("download", "Download", "download", "red"), ("website", "Website", "world", "grey"), ("docs", "Docs", "book-2", "grey"), ("skins", "Skins", "palette", "grey"), ("credits", "Credits", "heart", "grey")]):
        w = BOLD.lay(label)[1] * 19 / BOLD.em + 30 + 46
        s = Sheet(round(w + 8), 66, label)
        t = 2.2 + i * .15
        s.move("press", 8, [(0, "transform:none", "linear"), (t, "transform:none", SOFT), (t + .16, "transform:translateY(6px)", "linear"), (t + .2, "transform:translateY(6px)", SPRING), (t + .6, "transform:none", "linear"), (8, "transform:none")])
        s.add(keycap(s, label, s.w / 2, 29, w, "press", face, icon, size=19))
        s.save(f"key-{key}")


def three():
    """Shift, Ctrl and Alt: press one and its wheel opens."""
    kinds = [("shift", "Shift", ["photo", "file-type-pdf", "gif", "movie", "music", "file-type-png"]),
             ("ctrl", "Ctrl", ["arrows-minimize", "rotate-clockwise", "flip-vertical", "text-recognition", "shield-check", "volume-off"]),
             ("alt", "Alt", ["copy", "folder-share", "clipboard", "file-zip", "terminal-2", "folder"])]
    for n, (key, label, icons) in enumerate(kinds):
        s, R, T = Sheet(320, 316, f"{label} opens a wheel"), 104, 7.5
        wheel_paint(s, R)
        s.defs.append(f'<g id="arms">{arms(R, 9, far=1.2)}</g><clipPath id="mid"><circle r="{n1(R * .4)}"/></clipPath>')
        s.css.append("@keyframes spin{to{transform:rotate(360deg)}}.spin{animation:spin 45s linear infinite}")
        d, small = n * .35, "opacity:0;transform:rotate(-70deg) scale(.5)"
        s.move("open", T, [(0, small, "linear"), (d + .3, small, SPRING), (d + .95, "opacity:1;transform:none", "linear"), (T - .9 + d * .5, "opacity:1;transform:none", LAND), (T - .55 + d * .5, "opacity:0;transform:rotate(40deg) scale(.7)", "steps(1)"), (T, small)])
        s.move("press", T, [(0, "transform:none", "linear"), (d + .12, "transform:none", SOFT), (d + .28, "transform:translateY(6px)", "linear"), (d + .7, "transform:translateY(6px)", SPRING), (d + .95, "transform:none", "linear"), (T, "transform:none")])
        s.add(f'<g transform="translate(160 118)"><g class="open">{wheel(s, 6, R, "c")}')
        for j in range(3):
            slot, t = [1, 2, 4][j], d + 1.35 + j * 1.45
            s.move(f"l{j}", T, [(0, "opacity:0", "linear"), (t, "opacity:0", SOFT), (t + .25, "opacity:1", "linear"), (t + 1.4, "opacity:1", GLIDE), (t + 1.75, "opacity:0", "linear"), (T, "opacity:0")])
            s.add(f'<g class="l{j}"{"" if j == 0 else " opacity=" + chr(34) + "0" + chr(34)}>{lit(s, 6, slot, R, f"h{j}")}</g>')
        s.add(f'<circle r="{n1(R * .4)}" fill="#0c0306"/><g clip-path="url(#mid)" opacity=".7"><g class="spin"><use href="#arms" fill="url(#flow)"/></g></g><circle r="{n1(R * .4)}" fill="none" stroke="#fff" stroke-opacity=".13" stroke-width="1.4"/>')
        s.add(*[s.icon(icon, math.sin(TAU * k / 6) * R * .73, -math.cos(TAU * k / 6) * R * .73, 27, width=1.9) for k, icon in enumerate(icons)], "</g></g>")
        s.add(keycap(s, label, 160, 272, 104, "press"))
        s.save(f"three-{key}")


def rule():
    """The line between two parts of the page: a small wheel turns and sends light out along it."""
    s, R = Sheet(1000, 56, ""), 19
    grey = lambda key, a, b: f'<linearGradient id="{key}"><stop offset="0" stop-color="#8b8389" stop-opacity="{a}"/><stop offset="1" stop-color="#8b8389" stop-opacity="{b}"/></linearGradient>'
    s.defs.append(grey("la", 0, .6) + grey("lb", .6, 0)
                  + '<linearGradient id="r"><stop offset="0" stop-color="#ff1626" stop-opacity="0"/><stop offset=".6" stop-color="#ff1626"/><stop offset="1" stop-color="#ff1626" stop-opacity="0"/></linearGradient>'
                  '<clipPath id="a"><rect x="530" y="0" width="440" height="56"/></clipPath><clipPath id="b"><rect x="30" y="0" width="440" height="56"/></clipPath>')
    s.move("turn", 7, [(0, "transform:none", GLIDE), (1.5, "transform:rotate(180deg)", "linear"), (7, "transform:rotate(180deg)")])
    s.move("away", 7, [(0, "transform:none", "linear"), (.7, "transform:none", "cubic-bezier(.3,.2,.6,1)"), (3.4, "transform:translateX(620px)", "linear"), (7, "transform:translateX(620px)")])
    ray = '<rect class="away" x="370" y="27" width="150" height="2" fill="url(#r)"/>'
    s.add('<rect x="60" y="27.25" width="402" height="1.5" fill="url(#la)"/><rect x="538" y="27.25" width="402" height="1.5" fill="url(#lb)"/>',
          f'<g clip-path="url(#a)">{ray}</g><g clip-path="url(#b)"><g transform="matrix(-1 0 0 1 1000 0)">{ray}</g></g>',
          f'<g transform="translate(500 28)"><g class="turn"><path fill="#e01522" d="{"".join(blade(6, i, R, points=40) for i in range(6))}"/></g></g>')
    s.save("line")


def credits(theme):
    """Everyone whose work is in here, rolling by like the end of a film. The names come from docs/credits.md."""
    look, s = THEMES[theme], Sheet(1000, 400, "Credits. Everyone is also listed below, with links.")
    text = open(f"{ROOT}/docs/credits.md", encoding="utf8").read()
    rows, y, step = [], 40, 39
    clean = lambda c: re.sub(r"[`*]", "", re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", c)).strip()
    for part in text.split("\n## ")[1:]:
        head, *lines = part.split("\n")
        table = [[clean(c) for c in l.strip("| ").split("|")] for l in lines if l.startswith("|")]
        rows.append(s.text(500, y, head, 25, NAME, "#ec1e2c", spacing=-.02)); y += 47
        for row in table[2:]:
            # what someone did on the left, who on the right
            left, name = (row[2], f"{row[0]} by {row[1]}") if table[0][1] == "By" and len(row) > 2 else (row[1], row[0])
            rows += [s.text(486, y, left, 20, BODY, look["soft"], "end"), s.text(514, y, name, 20, BOLD, look["ink"], "start")]
            y += step
        y += 44
    rows.append(s.text(500, y + 6, "Thank you.", 34, HEAD, look["ink"], spacing=-.03)); y += 110
    s.defs.append(f'<linearGradient id="v" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".2" stop-color="#fff"/><stop offset=".8" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="1000" height="400"><rect width="1000" height="400" fill="url(#v)"/></mask><g id="roll">{"".join(rows)}</g>')
    s.css.append(f"@keyframes roll{{to{{transform:translateY(-{y}px)}}}}.roll{{animation:roll {y / 34:.0f}s linear infinite}}")
    s.add(f'<g mask="url(#m)"><g transform="translate(0 40)"><g class="roll"><use href="#roll"/><use href="#roll" y="{y}"/></g></g></g>')
    s.save(f"credits-{theme}")


def page_credits():
    """Puts the tables of docs/credits.md into the README, so there is one list to keep up."""
    text = open(f"{ROOT}/docs/credits.md", encoding="utf8").read()
    parts = text.split("\n## ")[1:]
    out = "\n\n".join("<h4>" + p.split("\n", 1)[0] + "</h4>\n\n" + p.split("\n", 1)[1].strip() for p in parts)
    readme = open(f"{ROOT}/README.md", encoding="utf8").read()
    new = re.sub(r"(<!-- credits:.*?-->).*?(<!-- /credits -->)", lambda m: f"{m[1]}\n\n{out}\n\n{m[2]}", readme, flags=re.S)
    with open(f"{ROOT}/README.md", "w", encoding="utf8", newline="\n") as f: f.write(new)


for theme in THEMES:
    hero(theme); title(theme); credits(theme)
menu(); three(); rule()
page_credits()
