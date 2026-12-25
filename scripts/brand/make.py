"""Writes every file of the logo and the name, with the tools of the Odd family. They are in https://github.com/jasperdevs/odd-suite,
and say what they need: python scripts/brand/make.py <folder of odd-suite>"""
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

root, suite = pathlib.Path(__file__).resolve().parents[2], pathlib.Path(sys.argv[1]).resolve()
NAME, low = "OddDownloader", "odddownloader"


def run(script, *words):
    subprocess.run([sys.executable, "-B", str(suite / script), *map(str, words)], check=True)


logo = root / "assets/logo.svg"
run("design/logo/logo.py", "draw", root / "scripts/brand/logo.json", logo, "--name", NAME)
run("font/wordmark.py", NAME, logo, root / "assets/wordmark.svg")
with tempfile.TemporaryDirectory() as made:
    made = pathlib.Path(made)
    run("design/logo/logo.py", "build", logo, made, "--name", NAME)
    app, desktop, site = root / "src/OddDownloader/Assets", root / "src/OddDownloader.Desktop/Assets", root / "site/public"
    for source, target in {
        f"{low}-square.png": root / f"assets/{low}.png",
        f"app/{low}.ico": app / f"{low}.ico",
        f"app/{low}_on_dark.png": app / f"{low}_on_dark.png",
        f"app/{low}_on_light.png": app / f"{low}_on_light.png",
        "app/linux/256x256/odddownloader.png": app / f"{low}_tile.png",
        f"app/{low}.icns": desktop / f"{low}.icns",
        f"app/linux/512x512/{low}.png": desktop / f"{low}.png",
        **{f"site/{name}": site / "assets/site" / name for name in ("favicon.ico", "favicon.svg", "apple-touch-icon.png", "icon-192.png", "icon-512.png", "icon-maskable-512.png")},
        **{f"site/{name}": site / "assets/site" / name for name in ("logo.svg", "burst.svg")},
        f"{low}-square.png ": site / f"assets/site/{low}-square.png",
    }.items():
        shutil.copyfile(made / source.strip(), target)

# The site draws them itself, so that they can move: the logo around 256, 256, and the name with the logo as its O.
corners = lambda d, scale, move: re.sub(r"[-\d.]+ [-\d.]+", lambda m: " ".join(f"{float(v) * scale + move:.1f}" for v in m[0].split()), d)
sys.dont_write_bytecode = True
sys.path.insert(0, str(suite / "design/logo"))
import logo as family  # noqa: E402

mark = corners(family.path_of(family.Logo(str(logo))), 0.55, 256 - 512 * 0.55)
word = (root / "assets/wordmark.svg").read_text(encoding="utf-8")
box = re.search(r'viewBox="([^"]+)"', word)[1]
burst, move, rest = re.search(r'<path class="burst"[^>]* d="([^"]+)"/><path transform="translate\(([-\d.]+) 0\)" d="([^"]+)"', word).groups()
(root / "site/src/components/shapes.ts").write_text(f"""// Made by scripts/brand/make.py. Do not change it here.
/** The logo's shape, around 256, 256. */
export const LOGO = "{mark}";
/** The name in Oddface. */
export const NAME = {{
  box: "{box}",
  burst: "{burst}",
  rest: "{rest}",
  move: {move},
}};
""", encoding="utf-8", newline="\n")
(root / "site/public/assets/site/ring.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 20 512 472"><path fill="none" stroke="#ea4f97" stroke-width="22" stroke-linejoin="round" d="{mark}"/></svg>\n', encoding="utf-8", newline="\n")
