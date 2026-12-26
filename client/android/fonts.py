"""Make the app's fonts from the ones on the website: one file per weight, with Latin and Arabic together.

    python client/android/fonts.py <android tree>      (needs fonttools and brotli)
"""
import sys
import tempfile
from pathlib import Path

from fontTools import merge
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

fonts = Path(__file__).resolve().parents[2] / "site" / "fonts"
target = Path(sys.argv[1]) / "app/src/main/res/font"
target.mkdir(parents=True, exist_ok=True)

with tempfile.TemporaryDirectory() as tmp:
    arabic = Path(tmp) / "arabic.ttf"
    a = TTFont(fonts / "plex-arabic-500.woff2")
    a.flavor = None
    a.save(arabic)
    for weight in (400, 600):
        parts = []
        for name in ("latin", "latin-ext"):
            f = TTFont(fonts / f"hanken-grotesk-400-800-{name}.woff2")
            f.flavor = None
            f = instancer.instantiateVariableFont(f, {"wght": weight})
            part = Path(tmp) / f"{name}-{weight}.ttf"
            f.save(part)
            parts.append(str(part))
        font = merge.Merger().merge(parts + [str(arabic)])
        # Arabic letters reach further down than Latin ones
        for table, up, down in (("hhea", "ascent", "descent"), ("OS/2", "sTypoAscender", "sTypoDescender")):
            setattr(font[table], up, max(getattr(font[table], up), getattr(a[table], up)))
            setattr(font[table], down, min(getattr(font[table], down), getattr(a[table], down)))
        font["OS/2"].usWeightClass = weight
        # The Open Font License reserves the name Plex for the original, so the merged font has its own
        for n in list(font["name"].names):
            if n.nameID in (1, 4, 16):
                n.string = "Hesper Sans"
            elif n.nameID == 6:
                n.string = f"HesperSans-{weight}"
        font.save(target / f"hesper_{weight}.ttf")
        cmap = font.getBestCmap()
        print(weight, len(cmap), "characters", all(ord(c) in cmap for c in "Aé«œ٠سطح،"), font["hhea"].ascent, font["hhea"].descent)
