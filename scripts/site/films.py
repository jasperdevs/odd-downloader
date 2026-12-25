"""The films and pictures of the website, from the pictures that src/OddDownloader.Desktop.Tests/Films.cs makes of the app:

    ODDDOWNLOADER_FILMS=<folder> dotnet test src/OddDownloader.Desktop.Tests --filter FullyQualifiedName~Films
    python scripts/site/films.py <folder> [name...]

Adds the blue behind the window, the buttons of a Mac window and the pointer. Needs Pillow, numpy and ffmpeg."""
import json
import pathlib
import re
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

root = pathlib.Path(__file__).resolve().parents[2]
out = root / "site/public/assets/site"
BLUE, FAINT = (11, 47, 184), (20, 57, 200)
UNIT = 1.6875                      # pixels for one unit of the window, in a picture that is 1800 wide
SIZE, WINDOW = (1800, 1200), (157, 60)
SIDEBAR = round(220 * UNIT)
# What a picture shows of the scene, as left, top and width: closer where all of it happens in one corner of the window.
CLOSER = {**dict.fromkeys(("quality", "sound", "part", "many", "failed"), (470, 40, 1230)), "queue": (430, 180, 1290), "list": (430, 160, 1290), "again": (330, 80, 1440)}


def logo(size, color):
    """The logo in one color, this wide."""
    svg = (root / "assets/logo.svg").read_text(encoding="utf-8")
    x, y, w, _ = map(float, re.search(r'viewBox="([^"]+)"', svg)[1].split())
    big = Image.new("L", (size * 3, size * 3))
    draw, scale = ImageDraw.Draw(big), size * 3 / w
    for i, ring in enumerate(re.search(r' d="([^"]+)"', svg)[1].split("Z")[:-1]):
        points = [tuple(map(float, p.split())) for p in re.split("[ML]", ring) if p]
        draw.polygon([((px - x) * scale, (py - y) * scale) for px, py in points], fill=0 if i else 255)
    mask = big.resize((size, size), Image.LANCZOS)
    picture = Image.new("RGBA", mask.size, (*color, 255))
    picture.putalpha(mask)
    return picture


def background(size=SIZE):
    back = Image.new("RGBA", size, (*BLUE, 255))
    mark = logo(round(size[0] * 0.94), FAINT)
    back.alpha_composite(mark, ((size[0] - mark.width) // 2, max(0, (size[1] - mark.height) // 2))) if mark.height <= size[1] else back.paste(mark, ((size[0] - mark.width) // 2, (size[1] - mark.height) // 2), mark)
    return back


def rounded(size, radius):
    mask = Image.new("L", (size[0] * 2, size[1] * 2))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] * 2 - 1, size[1] * 2 - 1), radius * 2, fill=255)
    return mask.resize(size, Image.LANCZOS)


def as_on_a_mac(picture):
    """The window with the buttons macOS gives it, and its menu on glass, through which the blue can be seen."""
    pixels = np.asarray(picture.convert("RGB")).astype(np.int16)
    menu = pixels[:, :SIDEBAR]
    base = pixels[-6, 6]
    down = np.linspace(0, 1, menu.shape[0])[:, None, None]
    glass = np.array([24, 32, 66]) * (1 - down) + np.array([25, 28, 44]) * down
    pixels[:, :SIDEBAR] = np.clip(menu - base + glass, 0, 255)
    done = Image.fromarray(pixels.astype(np.uint8)).convert("RGBA")
    lights = Image.new("RGBA", (300, 120))
    for i, color in enumerate(("#ff5f57", "#febc2e", "#28c840")):
        x = (20 + 20 * i) * UNIT * 2
        ImageDraw.Draw(lights).ellipse((x - 21, 36, x + 21, 78), fill=color)
    lights = lights.resize((150, 60), Image.LANCZOS)
    done.alpha_composite(lights, (0, 0))
    done.putalpha(rounded(done.size, 18))
    return done


def pointer(pressed=False):
    size = 60
    shape = [(0, 0), (0, 17), (3.9, 13.4), (6.4, 19.3), (9.0, 18.2), (6.6, 12.5), (12, 12.5)]
    big = Image.new("RGBA", (size * 4, size * 4))
    k = 8.4 if pressed else 9.4
    points = [(14 + x * k, 14 + y * k) for x, y in shape]
    draw = ImageDraw.Draw(big)
    draw.line(points + points[:2], fill="white", width=18, joint="curve")
    draw.polygon(points, fill="black")
    return big.resize((size, size), Image.LANCZOS)


class Stage:
    """Everything that stays the same behind the window."""
    def __init__(self, window):
        self.back = background()
        shadow = Image.new("L", SIZE)
        shadow.paste(rounded(window, 18), (WINDOW[0], WINDOW[1] + 22))
        dark = Image.new("RGBA", SIZE, (3, 10, 60, 255))
        dark.putalpha(shadow.filter(ImageFilter.GaussianBlur(34)).point(lambda v: int(v * 0.62)))
        self.back.alpha_composite(dark)

    def put(self, window):
        picture = self.back.copy()
        picture.alpha_composite(window, WINDOW)
        return picture


def frames(folder):
    """Each frame and how long it stays, in ms."""
    steps = json.loads((folder / "film.json").read_text())
    stage, now, result = None, (560, 520), []
    arrow, pressed = pointer(), pointer(True)

    def with_pointer(picture, at, which):
        picture = picture.copy()
        picture.alpha_composite(which, (round(WINDOW[0] + at[0] * UNIT) - 3, round(WINDOW[1] + at[1] * UNIT) - 3))
        return picture

    shown = None
    for step in steps:
        window = as_on_a_mac(Image.open(folder / step["file"]))
        stage = stage or Stage(window.size)
        scene = stage.put(window)
        if step["menu"]:
            menu = Image.open(folder / ("menu-" + step["file"])).convert("RGBA")
            scene.alpha_composite(menu, (round(WINDOW[0] + step["menu"][0] * UNIT), round(WINDOW[1] + step["menu"][1] * UNIT)))
        if step["at"]:
            if shown is None:
                shown = scene if step is steps[0] else shown
                now = (step["at"][0] + 60, step["at"][1] + 90)
            far = ((step["at"][0] - now[0]) ** 2 + (step["at"][1] - now[1]) ** 2) ** 0.5
            count = max(4, min(14, round(far / 28)))
            start = now
            if step is not steps[0]:
                for i in range(1, count + 1):
                    t = i / count
                    t = t * t * (3 - 2 * t)
                    now = (start[0] + (step["at"][0] - start[0]) * t, start[1] + (step["at"][1] - start[1]) * t)
                    result.append((with_pointer(shown, now, arrow), 40))
                result.append((with_pointer(shown, now, pressed), 110))
            now = tuple(step["at"])
        shown = scene
        result.append((with_pointer(shown, now, arrow), step["ms"]))
    return result


def film(folder, name):
    made = frames(folder)
    if name == "hero":
        call = ["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{SIZE[0]}x{SIZE[1]}", "-r", "25", "-i", "-",
                "-c:v", "libx264", "-preset", "slow", "-crf", "23", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(out / "hero.mp4")]
        with subprocess.Popen(call, stdin=subprocess.PIPE) as ffmpeg:
            for picture, ms in made:
                raw = picture.convert("RGB").tobytes()
                for _ in range(max(1, round(ms / 40))):
                    ffmpeg.stdin.write(raw)
        made[0][0].convert("RGB").save(out / "hero-first.webp", quality=82, method=6)
        made[-1][0].convert("RGB").save(out / "hero-still.webp", quality=82, method=6)
    else:
        left, top, wide = CLOSER.get(name, (0, 0, SIZE[0]))
        small = [(p.convert("RGB").resize((1200, 800), Image.LANCZOS, box=(left, top, left + wide, top + wide * 2 / 3)), ms) for p, ms in made]
        small[0][0].save(out / f"{name}.webp", save_all=True, append_images=[p for p, _ in small[1:]], duration=[ms for _, ms in small], loop=0, quality=74, method=4)
        # The queue starts again at its end, and shows more before that. The list is gone at its end.
        still = 8 if name == "queue" else next(i for i, (_, ms) in enumerate(small) if ms == 900) if name == "list" else -1
        small[still][0].save(out / f"{name}-still.webp", quality=80, method=6)
    print(name, sum(ms for _, ms in made), "ms", len(made), "frames")


if __name__ == "__main__":
    source = pathlib.Path(sys.argv[1])
    for name in sys.argv[2:] or [p.parent.name for p in sorted(source.glob("*/film.json"))]:
        film(source / name, name)
