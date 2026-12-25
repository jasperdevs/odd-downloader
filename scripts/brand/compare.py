"""python scripts/brand/compare.py <out.png>: the candidates beside OddSnap's logo at 256, 32 and 16 pixels."""
import sys
from PIL import Image
from shapes import candidates
from draw import tile

snap = Image.open("external/odd-snap/src/OddSnap/Assets/oddsnap.ico")
def at(size):
    snap.size = (size, size); return snap.copy().convert("RGBA")
all_ = candidates()
sheet = Image.new("RGB", (270 * (len(all_) + 1), 460), (238, 238, 238))
for n, (name, shape) in enumerate([("snap", None), *all_.items()]):
    x = n * 270 + 7
    for size, dx, y, zoom in ((256, 0, 7, 1), (32, 0, 275, 1), (32, 40, 275, 3), (16, 0, 385, 1), (16, 150, 275, 6)):
        im = at(size) if shape is None else tile(shape, size)
        im = im.resize((size * zoom, size * zoom), Image.NEAREST)
        sheet.paste(im, (x + dx, y), im)
sheet.save(sys.argv[1])
