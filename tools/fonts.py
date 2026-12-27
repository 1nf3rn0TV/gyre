"""Cuts fonts down to the letters that are needed. The full Latin files are three times as large.

    python tools/fonts.py        the website's fonts. Needs fonttools and brotli, and `npm install` in site/
    python tools/fonts.py app    the fonts inside gyre.exe, taken from Google's font repository
"""
import io, os, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LETTERS = "".join(map(chr, range(0x20, 0x7F))) + "\u00a0\u00a9\u00b7\u00d7\u2013\u2014\u2018\u2019\u201c\u201d\u2022\u2026" + "ÀÂÇÈÉÊËÎÏÔÙÛÜÄÖßàâçèéêëîïôùûüäöñÑ"


def website():
    os.makedirs(f"{ROOT}/site/fonts", exist_ok=True)
    for name, features in (("unbounded", ["kern", "liga"]), ("outfit", ["kern", "liga", "tnum"]), ("jetbrains-mono", [])):
        o = subset.Options()
        o.flavor, o.layout_features, o.name_IDs, o.notdef_outline = "woff2", features, [0, 1, 2, 5, 13, 14], True
        src = f"{ROOT}/site/node_modules/@fontsource-variable/{name}/files/{name}-latin-wght-normal.woff2"
        out = f"{ROOT}/site/fonts/{name}.woff2"
        font = subset.load_font(src, o)
        s = subset.Subsetter(o); s.populate(text=LETTERS); s.subset(font)
        subset.save_font(font, out, o)
        print(f"{name}: {os.path.getsize(src) // 1024} KB to {os.path.getsize(out) // 1024} KB")


# Latin with its extensions, Greek, Cyrillic, punctuation, currencies, arrows
WIDE = [*range(0x20, 0x250), *range(0x370, 0x530), *range(0x1E00, 0x1F00), *range(0x2010, 0x2060), *range(0x20A0, 0x20C1), *range(0x2190, 0x2200), 0x2212, 0x2215, 0x2219, 0x2248, 0x2260, 0x2264, 0x2265]
# file, where it is in the repository, the licence beside it, axes that stay at one place, may it be changed
APP = (
    ("unbounded", "ofl/unbounded/Unbounded[wght].ttf", "OFL.txt", {}, True),
    ("outfit", "ofl/outfit/Outfit[wght].ttf", "OFL.txt", {}, True),
    ("jetbrains-mono", "ofl/jetbrainsmono/JetBrainsMono[wght].ttf", "OFL.txt", {}, True),
    ("doto", "ofl/doto/Doto[ROND,wght].ttf", "OFL.txt", {"ROND": 0}, True),
    ("archivo", "ofl/archivo/Archivo[wdth,wght].ttf", "OFL.txt", {"wdth": 100}, True),
    ("dela-gothic-one", "ofl/delagothicone/DelaGothicOne-Regular.ttf", "OFL.txt", {}, True),
    # its name is reserved: only the file as its maker published it may carry it
    ("tenor-sans", "ofl/tenorsans/TenorSans-Regular.ttf", "OFL.txt", {}, False),
    ("syncopate", "apache/syncopate/Syncopate-Bold.ttf", "LICENSE.txt", {}, True),
)


def app():
    get = lambda path: urllib.request.urlopen("https://raw.githubusercontent.com/google/fonts/main/" + urllib.request.quote(path)).read()
    out = f"{ROOT}/crates/gyre-app/fonts"
    os.makedirs(out, exist_ok=True)
    with ThreadPoolExecutor(8) as many:
        files = list(many.map(get, [a[1] for a in APP]))
        texts = list(many.map(get, [os.path.dirname(a[1]) + "/" + a[2] for a in APP]))
    for (name, _, _, pinned, ours), data, text in zip(APP, files, texts):
        with open(f"{out}/{name}-LICENCE.txt", "wb") as f:
            f.write(text.replace(b"\r\n", b"\n"))
        if ours:
            font = TTFont(io.BytesIO(data))
            if pinned:
                # written and read again, or the next step trips over what is left of the old one
                still = io.BytesIO()
                instancer.instantiateVariableFont(font, pinned).save(still)
                font = TTFont(io.BytesIO(still.getvalue()))
            o = subset.Options()
            o.layout_features, o.name_IDs, o.name_languages, o.notdef_outline, o.hinting = ["kern", "liga", "tnum", "ccmp", "mark", "mkmk", "locl"], ["*"], [0x409], True, False
            s = subset.Subsetter(o); s.populate(unicodes=WIDE); s.subset(font)
            font.save(f"{out}/{name}.ttf")
        else:
            with open(f"{out}/{name}.ttf", "wb") as f:
                f.write(data)
        print(f"{name}: {len(data) // 1024} KB to {os.path.getsize(f'{out}/{name}.ttf') // 1024} KB")


app() if sys.argv[1:] == ["app"] else website()
