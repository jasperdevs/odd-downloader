"""python scripts/brand/make.py: writes every file of the logo. Needs Pillow and shapely."""
import io
from pathlib import Path
from PIL import Image
from draw import BLUE, around, colored, mask, tile
from shapes import logo, path

root = Path(__file__).parents[2]
app, desktop = root / "src/OddDownloader/Assets", root / "src/OddDownloader.Desktop/Assets"
for folder in (app, desktop):
    folder.mkdir(parents=True, exist_ok=True)
shape = logo()

def plain(size, color, share=0.917):
    return colored(color, mask(shape, size, around(shape, share)))

# The smallest ones have a little more of the shape, because a pixel of margin is a lot there.
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
icons = {s: tile(shape, s, share=0.82 if s <= 24 else 0.78 if s <= 48 else 0.75) for s in sizes}
icons[256].save(app / "odddownloader.ico", sizes=[(s, s) for s in sizes], append_images=[icons[s] for s in sizes[:-1]])
plain(240, "#FFFFFF").save(app / "odddownloader_on_dark.png", optimize=True)
plain(240, BLUE).save(app / "odddownloader_on_light.png", optimize=True)
plain(256, "#FFFFFF").save(app / "odddownloader_square.png", optimize=True)
tile(shape, 512).save(desktop / "odddownloader.png", optimize=True)

# A Mac wants air around the tile: 824 of 1024.
def mac(size):
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    inner = round(size * 824 / 1024)
    out.paste(tile(shape, inner), ((size - inner) // 2,) * 2)
    return out
mac(1024).save(desktop / "odddownloader.icns", append_images=[mac(s) for s in (16, 32, 64, 128, 256, 512)])

box = around(shape, 1)
view = " ".join(f"{v:.1f}" for v in (box[0], box[1], box[2], box[2]))
(root / "assets").mkdir(exist_ok=True)
(root / "assets/logo.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}"><path fill-rule="evenodd" fill="{BLUE}" d="{path(shape)}"/></svg>\n', newline="\n")

t = around(shape, 0.75)
(root / "assets/tile.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{t[0]:.1f} {t[1]:.1f} {t[2]:.1f} {t[2]:.1f}"><rect x="{t[0]:.1f}" y="{t[1]:.1f}" width="{t[2]:.1f}" height="{t[2]:.1f}" rx="{t[2] * .225:.1f}" fill="{BLUE}"/><path fill-rule="evenodd" fill="#fff" d="{path(shape)}"/></svg>\n', newline="\n")
tile(shape, 1024).save(root / "assets/odddownloader.png", optimize=True)
print("viewBox", view, "path", len(path(shape)))
