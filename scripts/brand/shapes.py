"""The logo of OddDownloader, drawn from numbers: blunt rays that get narrower, round inner corners and a hole, like
OddSnap's. `candidates()` are the shapes that were compared; `logo()` is the one that was chosen, G."""
import math
from shapely.geometry import Polygon, Point
from shapely.ops import unary_union

C = 256.0


def ray(angle, start, end, wide, narrow, at=(C, C)):
    """From `start` to `end` away from a point, `wide` there and `narrow` here. 0 is up, clockwise."""
    a = math.radians(angle)
    dx, dy = math.sin(a), -math.cos(a)
    px, py = -dy, dx
    x, y = at
    return Polygon([(x + dx * d + px * s * w / 2, y + dy * d + py * s * w / 2)
                    for d, w, s in ((start, wide, -1), (end, narrow, -1), (end, narrow, 1), (start, wide, 1))])


def soften(shape, inner=16, outer=11):
    """Rounds the corners that go in by one radius and those that stick out by another."""
    shape = shape.buffer(inner, quad_segs=24).buffer(-inner, quad_segs=24)
    return shape.buffer(-outer, quad_segs=24).buffer(outer, quad_segs=24)


def rounded(points, radius):
    p = Polygon(points)
    return p.buffer(-radius, quad_segs=24).buffer(radius, quad_segs=24)


def play(x, y, size, turn=0, radius=9):
    """A play triangle with its middle at x, y. turn 90 points down."""
    a = math.radians(turn)
    pts = [(-0.42, -0.55), (0.58, 0), (-0.42, 0.55)]
    return rounded([(x + size * (u * math.cos(a) - v * math.sin(a)), y + size * (u * math.sin(a) + v * math.cos(a))) for u, v in pts], radius)


def candidates():
    out = {}
    # A: an arrow whose tail is three rays, with a play triangle in it.
    head = Polygon([(52, 262), (460, 262), (460, 300), (296, 470), (216, 470), (52, 300)])
    out["A"] = soften(unary_union([head, ray(0, -60, 210, 190, 74), ray(-42, 0, 250, 150, 58), ray(42, 0, 250, 150, 58)])).difference(play(262, 318, 118))
    # B: OddSnap's burst, but its lowest ray is an arrow.
    rays = [ray(a, 20, 226, 150, 52) for a in (-52, 52)] + [ray(0, 20, 206, 150, 58)] + [ray(a, 20, 214, 120, 54) for a in (-94, 94)]
    arrow = Polygon([(128, 330), (384, 330), (296, 478), (216, 478)])
    out["B"] = soften(unary_union(rays + [Point(C, 240).buffer(120), arrow])).difference(play(264, 236, 128))
    # C: a plain arrow of blunt rays: one down the middle and two to the sides that meet in its point.
    out["C"] = soften(unary_union([ray(180, -206, 214, 96, 176), ray(-62, -10, 226, 190, 62, (C, 366)), ray(62, -10, 226, 190, 62, (C, 366))]), 20).difference(play(264, 300, 100))
    # D: arrow with a wide head, the hole points down.
    out["D"] = soften(unary_union([Polygon([(40, 214), (472, 214), (472, 262), (300, 472), (212, 472), (40, 262)]), ray(0, 0, 216, 172, 84), ray(-38, 0, 262, 130, 56), ray(38, 0, 262, 130, 56)])).difference(play(256, 296, 140, 90))
    # E: the arrow with short side rays, more air.
    out["E"] = soften(unary_union([Polygon([(150, 196), (362, 196), (362, 330), (150, 330)]), ray(0, 0, 214, 160, 76), ray(180, 0, 218, 230, 70), ray(-128, 40, 236, 150, 60), ray(128, 40, 236, 150, 60), ray(-62, 40, 210, 120, 54), ray(62, 40, 210, 120, 54)])).difference(play(264, 262, 116))
    # F: arrow, head made of two rays that go up and out, so that it is a burst from below.
    out["F"] = soften(unary_union([ray(0, -190, 210, 150, 92), ray(-58, -40, 250, 170, 62, (C, 392)), ray(58, -40, 250, 170, 62, (C, 392)), ray(-90, 0, 0.1, 1, 1), Polygon([(176, 392), (336, 392), (292, 476), (220, 476)])]), 22).difference(play(263, 338, 92))
    def arrow(mid, side, turn, reach, top, hole, y, brim=44, point=88, wide=432):
        """An arrow down with a hole that is a play triangle turned the same way; its tail is three rays."""
        half, tip = wide / 2, 474
        head = Polygon([(C - half, top), (C + half, top), (C + half, top + brim), (C + point / 2, tip), (C - point / 2, tip), (C - half, top + brim)])
        rays = [ray(0, top - 480 + 256, reach, mid[0], mid[1])] + [ray(t, 0, side[2], side[0], side[1], (C, top + 60)) for t in (-turn, turn)]
        return soften(unary_union([head, *rays])).difference(play(C, y, hole, 90, 10))
    out["G"] = arrow((190, 86), (110, 54, 236), 38, 218, 226, 164, 300)
    out["H"] = arrow((176, 92), (104, 56, 206), 44, 218, 216, 172, 296)
    out["I"] = arrow((210, 104), (120, 58, 214), 52, 218, 236, 164, 312, 40)
    out["J"] = arrow((196, 96), (120, 60, 250), 45, 214, 244, 164, 318, 34, 84, 440)
    return {k: out[k] for k in "ADGHIJ"}


def logo():
    return candidates()["G"]


def path(shape, digits=1):
    def ring(r):
        pts = list(r.simplify(0.12).coords)[:-1]
        return "M" + "L".join(f"{x:.{digits}f} {y:.{digits}f}" for x, y in pts) + "Z"
    polys = getattr(shape, "geoms", [shape])
    return "".join(ring(p.exterior) + "".join(ring(i) for i in p.interiors) for p in polys)
