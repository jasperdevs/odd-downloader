"""python scripts/site/pictures.py <looks> [name...]: the website's icons and still pictures, and the film of the command line.

<looks> is a folder with the pictures of the windows that the tests make (Looks-windows-latest and Looks-ubuntu-22.04 of
GitHub Actions). Needs Pillow, numpy, shapely and playwright with its headless Chromium."""
import base64
import pathlib
import re
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

sys.path.insert(0, str(pathlib.Path(__file__).parents[1] / "brand"))
from draw import tile                                            # noqa: E402
from films import BLUE, SIZE, UNIT, Stage, WINDOW, as_on_a_mac, background, out, root, rounded  # noqa: E402
from shapes import logo as shape                                 # noqa: E402

LOGO = re.search(r'LOGO = "([^"]+)"', (root / "site/src/components/Logo.tsx").read_text(encoding="utf-8"))[1]


def icons():
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    made = [tile(shape(), s, share=0.82 if s <= 24 else 0.78 if s <= 48 else 0.75) for s in sizes]
    made[-1].save(out / "favicon.ico", sizes=[(s, s) for s in sizes], append_images=made[:-1])
    for name, size in (("icon-192", 192), ("icon-512", 512), ("odddownloader-square", 1024)):
        tile(shape(), size).save(out / f"{name}.png", optimize=True)
    svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="{}"><path {} d="{}"/></svg>\n'
    write = lambda name, *parts: (out / name).write_text(svg.format(*parts), newline="\n")
    write("logo.svg", "16 16 480 480", 'fill-rule="evenodd" fill="#fff"', LOGO)
    write("burst.svg", "-40 -40 592 592", 'fill="#1b44d2" fill-rule="evenodd" transform="rotate(-14 256 256)"', LOGO)
    write("ring.svg", "0 20 512 472", 'fill="none" stroke="#3a63f0" stroke-width="22" stroke-linejoin="round"', LOGO.split("Z")[0] + "Z")


def social():
    """What is shown where somebody shares a link to the website."""
    from playwright.sync_api import sync_playwright
    font = base64.b64encode((root / "site/node_modules/@fontsource-variable/onest/files/onest-latin-wght-normal.woff2").read_bytes()).decode()
    name = (root / "assets/wordmark.svg").read_text().replace("#0B2FB8", "#fff")
    burst = (out / "burst.svg").read_text()
    page = f"""<style>@font-face {{ font-family: Onest; src: url(data:font/woff2;base64,{font}); font-weight: 100 900 }}
    * {{ box-sizing: border-box; margin: 0 }} body {{ width: 1280px; height: 640px; background: #08228a; color: #fff; font: 600 35px Onest }}
    main {{ position: absolute; inset: 44px; overflow: hidden; border-radius: 40px; background: #0b2fb8; display: grid; place-content: center; justify-items: center; gap: 44px }}
    main > svg {{ position: absolute; width: 520px }} .a {{ right: -190px; top: -170px }} .b {{ left: -190px; bottom: -170px }}
    .name svg {{ width: 940px; display: block }} p, .name {{ position: relative }}
    hr {{ position: absolute; left: 110px; right: 110px; bottom: 40px; height: 9px; border: 0; border-radius: 5px; background: #fff }}</style>
    <main>{burst.replace('<svg', '<svg class="a"')}{burst.replace('<svg', '<svg class="b"')}<div class="name">{name}</div><p>A free video and audio downloader for Windows, Mac, and Linux</p></main><hr>"""
    with sync_playwright() as p:
        browser = p.chromium.launch()
        tab = browser.new_page(viewport={"width": 1280, "height": 640})
        tab.set_content(page)
        tab.wait_for_timeout(300)
        tab.screenshot(path=str(out / "social.png"))
        browser.close()


def readme():
    """The pictures of the README: the banner, a button for the website, and small ones of the features."""
    from playwright.sync_api import sync_playwright
    font = base64.b64encode((root / "site/node_modules/@fontsource-variable/onest/files/onest-latin-wght-normal.woff2").read_bytes()).decode()
    name = (root / "assets/wordmark.svg").read_text().replace("#0B2FB8", "#fff")
    burst, mark = (out / "burst.svg").read_text(), (out / "logo.svg").read_text().replace("#fff", "#0b2fb8")
    style = f"""<style>@font-face {{ font-family: Onest; src: url(data:font/woff2;base64,{font}); font-weight: 100 900 }}
    * {{ box-sizing: border-box; margin: 0 }} body {{ background: transparent; font-family: Onest }}
    main {{ position: relative; width: 1920px; height: 720px; overflow: hidden; background: #0b2fb8; color: #fff; display: grid; place-content: center; justify-items: center; gap: 56px; font: 500 46px Onest }}
    main > svg {{ position: absolute; width: 780px }} .a {{ right: -190px; top: -230px }} .b {{ left: -250px; bottom: -230px }}
    .name svg {{ width: 1440px; display: block }} p, .name {{ position: relative }}
    b {{ display: inline-flex; align-items: center; gap: 11px; height: 48px; padding: 0 18px 0 14px; border-radius: 10px; background: #e3e9ff; color: #0b2fb8; font: 600 19px Onest }} b svg {{ width: 28px }}</style>"""
    banner = f"""<main>{burst.replace('<svg', '<svg class="a"')}{burst.replace('<svg', '<svg class="b"')}<div class="name">{name}</div><p>A free video and audio downloader for Windows, Mac, and Linux</p></main>"""
    folder = root / "assets/readme"
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for file, html, what in (("banner", banner, "main"), ("website", f"<b>{mark}Website</b>", "b")):
            tab = browser.new_page(viewport={"width": 1920, "height": 720}, device_scale_factor=1 if what == "main" else 2)
            tab.set_content(style + html)
            tab.wait_for_timeout(300)
            tab.locator(what).screenshot(path=str(folder / f"{file}.png"), omit_background=True)
        browser.close()
    Image.open(folder / "banner.png").convert("RGB").save(folder / "banner.webp", quality=90, method=6)
    (folder / "banner.png").unlink()
    Image.open(out / "all-three.webp").convert("RGB").resize((1600, 827), Image.LANCZOS).save(folder / "all-three.webp", quality=84, method=6)
    for still in out.glob("*-still.webp"):
        Image.open(still).convert("RGB").resize((600, 400), Image.LANCZOS).save(folder / "features" / still.name.replace("-still", ""), quality=80, method=6)


def all_three(looks):
    """The app on the three systems, side by side."""
    size = (2400, 1240)
    picture = background((2400, 1600)).crop((0, 180, 2400, 1420))
    windows = Image.open(next(looks.rglob("windows-dark-List.png"))).convert("RGBA")
    linux = Image.open(next(looks.rglob("linux-dark-Downloads.png"))).convert("RGBA")
    mac = Image.open(root / "pictures/films/hero/18.png").convert("RGB")

    def put(window, width, at, radius):
        window = window.convert("RGBA").resize((width, round(window.height * width / window.width)), Image.LANCZOS)
        window.putalpha(rounded(window.size, radius))
        shadow = Image.new("L", size)
        shadow.paste(rounded(window.size, radius), (at[0], at[1] + 20))
        dark = Image.new("RGBA", size, (3, 10, 60, 255))
        dark.putalpha(shadow.filter(ImageFilter.GaussianBlur(30)).point(lambda v: int(v * 0.6)))
        picture.alpha_composite(dark)
        layer = Image.new("RGBA", size)
        layer.paste(window, at)
        picture.alpha_composite(layer)

    # The buttons that Linux gives the window, which are not in the pictures of the tests.
    draw = ImageDraw.Draw(linux)
    for i, middle in enumerate((linux.width - 130, linux.width - 82, linux.width - 34)):
        draw.ellipse((middle - 17, 17, middle + 17, 51), fill="#46464b")
        if i == 0: draw.line((middle - 7, 40, middle + 7, 40), fill="white", width=2)
        elif i == 1: draw.rectangle((middle - 6, 28, middle + 6, 40), outline="white", width=2)
        else: draw.line((middle - 6, 28, middle + 6, 40), fill="white", width=2), draw.line((middle - 6, 40, middle + 6, 28), fill="white", width=2)
    put(windows, 1120, (70, 70), 14)
    put(linux, 1120, (1210, 70), 24)
    put(as_on_a_mac(mac), 1240, (580, 290), 22)
    picture.convert("RGB").save(out / "all-three.webp", quality=84, method=6)


def commands():
    """The command line, with what it really writes."""
    width, height = round(880 * UNIT), round(640 * UNIT)
    font, bold = (ImageFont.truetype(f"JetBrainsMonoNLNerdFontMono-{w}.ttf", 27) for w in ("Regular", "Bold"))
    white, quiet, blue = "#f1f3f5", "#a2abb5", "#8ea6ff"
    stage = Stage((width, height))
    frames, lines = [], []

    def show(ms, typing=None, cursor=True):
        im = Image.new("RGB", (width, height), "#14171a")
        d = ImageDraw.Draw(im)
        y = 104
        for parts in lines + ([[("$ ", blue), (typing, white)]] if typing is not None else []):
            x = 48
            for text, color in parts:
                d.text((x, y), text, font=bold if text == "$ " else font, fill=color)
                x += d.textlength(text, font=font)
            y += 46
        if typing is not None and cursor:
            d.rectangle((x + 2, y - 44, x + 16, y - 12), fill=white)
        for i, color in enumerate(("#ff5f57", "#febc2e", "#28c840")):
            d.ellipse((34 + i * 34, 28, 56 + i * 34, 50), fill=color)
        window = im.convert("RGBA")
        window.putalpha(rounded(im.size, 18))
        frames.append((stage.put(window).convert("RGB").resize((1200, 800), Image.LANCZOS), ms))

    def type_it(text):
        for n in range(0, len(text) + 1, 3):
            show(60, text[:n])
        show(450, text)
        lines.append([("$ ", blue), (text, white)])

    type_it("odd-downloader info https://videos.example/elephants-dream")
    for text in ("Elephants Dream", "  Blender Studio · Example · 10:54", *(f"  {size:<15}H.264  {about}" for size, about in (("1080p", "151 MB"), ("720p", "78 MB"), ("480p", "41 MB")))):
        lines.append([(text, white if not text.startswith(" ") else quiet)])
    lines.append([])
    show(900, "")
    type_it("odd-downloader https://videos.example/elephants-dream --audio mp3")
    for percent, left in ((9, 3), (24, 2), (41, 2), (58, 1), (76, 1), (93, 0)):
        lines.append([(f"{percent:3} %  4.6 MB/s  0:0{left} left  Elephants Dream", quiet)])
        show(170)
        lines.pop()
    lines.append([("/Users/alex/Downloads/Elephants Dream.mp3", white)])
    show(2200, "")
    first, rest = frames[0][0], frames[1:]
    first.save(out / "commands.webp", save_all=True, append_images=[p for p, _ in rest], duration=[ms for _, ms in frames], loop=0, quality=74, method=4)
    frames[-1][0].save(out / "commands-still.webp", quality=80, method=6)
    print("commands", sum(ms for _, ms in frames), "ms")


if __name__ == "__main__":
    asked = sys.argv[2:] or ["icons", "social", "all_three", "commands", "readme"]
    for name in asked:
        all_three(pathlib.Path(sys.argv[1])) if name == "all_three" else globals()[name]()
