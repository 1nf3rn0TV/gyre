"""Cuts the website's fonts down to the letters it uses. The full Latin files are three times as large.

    python tools/fonts.py        needs fonttools and brotli, and `npm install` in site/
"""
import os
from fontTools import subset

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LETTERS = "".join(map(chr, range(0x20, 0x7F))) + "\u00a0\u00a9\u00b7\u00d7\u2013\u2014\u2018\u2019\u201c\u201d\u2022\u2026" + "ÀÂÇÈÉÊËÎÏÔÙÛÜÄÖßàâçèéêëîïôùûüäöñÑ"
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
