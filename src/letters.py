# python src/letters.py   prints the outlines of "esper" (Hanken Grotesk) used by site/logo.js. Needs fonttools and brotli.
import sys, json
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen
out = {}
for w in (400, 500, 600):
    f = instantiateVariableFont(TTFont('site/fonts/hanken-grotesk-400-800-latin.woff2'), {'wght': w}); gs = f.getGlyphSet(); cm = f.getBestCmap(); k = 1000 / f['head'].unitsPerEm; x = 0; pen = SVGPathPen(gs, ntos=lambda v: f'{v:.1f}'.rstrip('0').rstrip('.'))
    for c in 'esper':
        g = gs[cm[ord(c)]]; g.draw(TransformPen(pen, (k, 0, 0, -k, x, 0))); x += g.width * k - 18
    b = BoundsPen(gs); gs[cm[ord('H')]].draw(b); out[w] = {'d': pen.getCommands(), 'w': round(x + 18), 'cap': b.bounds[3] * k, 'x': f['OS/2'].sxHeight * k}
print(json.dumps(out))
