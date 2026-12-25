"""The name in OddSnap's letters. The d, n and a are OddSnap's own (site/src/components/Logo.tsx there); D, o, w, l, e and r
are drawn here the same way: straight cuts, soft corners, and never quite even. Writes both paths into the site's Logo.tsx."""
import math
import pathlib
import re

root = pathlib.Path(__file__).resolve().parents[2]
theirs = re.search(r'const NAME = "([^"]+)"', (root / "external/odd-snap/site/src/components/Logo.tsx").read_text(encoding="utf-8"))[1]
parts = [p for p in re.split(r"(?<=Z)", theirs) if p.strip()]
R = 9


def soft(points, r=R):
    """A closed path with its corners rounded the way OddSnap's are."""
    out, n = [], len(points)
    for i, (x, y) in enumerate(points):
        (ax, ay), (bx, by) = points[i - 1], points[(i + 1) % n]
        la, lb = math.hypot(ax - x, ay - y), math.hypot(bx - x, by - y)
        ra, rb = min(r, la / 2.2), min(r, lb / 2.2)
        start, end = (x + (ax - x) / la * ra, y + (ay - y) / la * ra), (x + (bx - x) / lb * rb, y + (by - y) / lb * rb)
        out.append(f"{'L' if i else 'M'}{start[0]:.1f} {start[1]:.1f}Q{x:.1f} {y:.1f} {end[0]:.1f} {end[1]:.1f}")
    return "".join(out) + "Z"


def moved(path, dx, dy=0):
    odd = [0]
    def number(m):
        odd[0] ^= 1
        return f"{float(m[0]) + (dx if odd[0] else dy):.1f}"
    return re.sub(r"-?\d+\.?\d*", number, path)


HOLE = [(69, -139), (141, -142), (145, -78), (72, -75)]
# Each: how wide it is, and its shapes, from the left edge and the line.
letters = {
    "d": (211, [moved(parts[0], -291), moved(parts[1], -291)]),
    "n": (210, [moved(parts[5], -1014)]),
    "a": (211, [moved(parts[6], -1245), moved(parts[7], -1245)]),
    "D": (238, [soft([(2, -305), (164, -309), (236, -240), (238, -72), (170, 3), (6, -2)]), soft([(78, -228), (140, -231), (160, -206), (161, -101), (138, -76), (82, -74)], 6)]),
    "o": (214, [soft([(58, -218), (160, -216), (214, -160), (211, -52), (152, 2), (52, 3), (0, -50), (4, -164)]), soft(HOLE, 6)]),
    "w": (318, [soft([(0, -213), (74, -217), (90, -98), (118, -96), (126, -196), (194, -199), (206, -97), (232, -98), (244, -216), (318, -212), (292, -4), (188, 3), (161, -72), (134, 2), (28, -3)])]),
    "l": (80, [soft([(3, -315), (74, -321), (80, 1), (6, 3)])]),
    "e": (212, [soft([(57, -218), (156, -216), (211, -163), (212, -84), (84, -79), (86, -57), (203, -63), (198, -1), (50, 3), (0, -48), (3, -165)]), soft([(80, -160), (136, -162), (137, -130), (82, -127)], 5)]),
    "r": (166, [soft([(0, -214), (73, -217), (82, -199), (112, -219), (166, -215), (163, -139), (99, -141), (82, -122), (84, 0), (4, 3)])]),
}


def name(word="ddDownloader", start=291, gap=21):
    x, out = start, []
    for i, letter in enumerate(word):
        wide, shapes = letters[letter]
        # Two of the same letter are not quite the same, as in anything cut by hand.
        lift = (0, 0, 0, -2, 1, 0, -1, 2, 0, -1, 0, 1)[i % 12]
        out += [moved(shape, x, lift) for shape in shapes]
        x += wide + gap
    return "".join(out), x - gap


if __name__ == "__main__":
    logo = re.search(r'<path[^>]* d="([^"]+)"', (root / "assets/logo.svg").read_text(encoding="utf-8"))[1]
    path, end = name()
    print("width", round(end))
    file = root / "site/src/components/Logo.tsx"
    text = file.read_text(encoding="utf-8")
    text = re.sub(r'const LOGO = "[^"]*"', f'const LOGO = "{logo}"', text)
    text = re.sub(r'const NAME = "[^"]*"', f'const NAME = "{path}"', text)
    text = text.replace("translate(-155.5 -380.9) scale(0.896)", "translate(-148.8 -374.2) scale(0.87)")
    text = re.sub(r'viewBox="-138 -338 \d+ 436"', f'viewBox="-138 -338 {round(end) + 138} 436"', text).replace('aria-label="OddSnap"', 'aria-label="OddDownloader"')
    text = text.replace("/** A screen going off like a flash, in the color of the text around it. */", "/** An arrow down with rays, in the color of the text around it. */")
    file.write_text(text, encoding="utf-8", newline="\n")
    (root / "assets/wordmark.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-138 -338 {round(end) + 138} 436" fill="#0B2FB8"><g transform="translate(-148.8 -374.2) scale(0.87)"><path fill-rule="evenodd" d="{logo}"/></g><path fill-rule="evenodd" d="{path}"/></svg>\n', encoding="utf-8", newline="\n")
