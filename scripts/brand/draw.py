from PIL import Image, ImageDraw

BLUE, WHITE = "#0B2FB8", "#FFFFFF"


def mask(shape, size, box, scale=8):
    """The shape as a grey picture. `box` is the square (left, top, side) of the drawing that fills it."""
    big = size * scale
    im = Image.new("L", (big, big), 0)
    d = ImageDraw.Draw(im)
    f = big / box[2]
    for p in getattr(shape, "geoms", [shape]):
        d.polygon([((x - box[0]) * f, (y - box[1]) * f) for x, y in p.exterior.coords], fill=255)
        for i in p.interiors:
            d.polygon([((x - box[0]) * f, (y - box[1]) * f) for x, y in i.coords], fill=0)
    return im.resize((size, size), Image.LANCZOS)


def colored(color, alpha):
    out = Image.new("RGBA", alpha.size, color)
    out.putalpha(alpha)
    return out


def around(shape, share):
    """The square around the middle of a shape in which it takes up this share."""
    l, t, r, b = shape.bounds
    side = max(r - l, b - t) / share
    return ((l + r) / 2 - side / 2, (t + b) / 2 - side / 2, side)


def tile(shape, size, color=BLUE, share=0.75, radius=0.225):
    s = 8
    m = Image.new("L", (size * s, size * s), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, size * s - 1, size * s - 1), radius * size * s, fill=255)
    # In its color up to the edge, so that the half-clear pixels of the corners are not darker.
    out = Image.new("RGBA", (size, size), color)
    out.putalpha(m.resize((size, size), Image.LANCZOS))
    out.alpha_composite(colored(WHITE, mask(shape, size, around(shape, share))))
    return out
