"""grain.py <render.png> <out.jpg>: a little more colour, and fine film grain so that dark skies print without bands."""
import sys
import numpy as np
from PIL import Image
a = np.asarray(Image.open(sys.argv[1]).convert('RGB')).astype('f4') / 255
y = (a @ np.array([.2126, .7152, .0722], 'f4'))[..., None]; a = y + (a - y) * 1.14
g = np.random.default_rng(1).normal(0, 1, y.shape[:2]).astype('f4'); g = (g + np.roll(g, 1, 0) + np.roll(g, 1, 1)) / 1.73
a += g[..., None] * (.005 + .009 * np.sqrt(np.clip(y, 0, 1)))
Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype('u1')).save(sys.argv[2], quality=95, subsampling=0)
