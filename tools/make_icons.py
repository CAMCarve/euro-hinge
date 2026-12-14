#!/usr/bin/env python3
"""Draws the plugin's icons (SolidCraft's icon SVG subset and palette roles) into icons/.
usage: make_icons.py [out dir]

- euro-hinge.svg: the ribbon button, a door with a hinge cup and its two screw holes cut in.
- placement-*.svg, doors-*.svg, screws-*.svg: the Placement, Doors per opening and Screw holes
  choices' pictures.
"""
import math, os, sys

# Palette roles (crates/color/inputs/palette.toml, the `source` values).
INK, P1, P2, P3 = "#34465b", "#e2e8ef", "#b8c3cf", "#8e9faf"
A1, A2, A3 = "#b9ddf8", "#328bd3", "#236ead"
SW = 2.55
K = math.tan(math.radians(30))  # isometric y per x


def f(x):
    s = f"{x:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def path(pts, close=True):
    return "M" + "L".join(f"{f(x)} {f(y)}" for x, y in pts) + ("Z" if close else "")


def ellipse_d(cx, cy, rx, ry):
    return f"M{f(cx - rx)} {f(cy)}A{f(rx)} {f(ry)} 0 1 0 {f(cx + rx)} {f(cy)}A{f(rx)} {f(ry)} 0 1 0 {f(cx - rx)} {f(cy)}Z"


def stroke(color, w):
    return f'stroke="{color}" stroke-width="{f(w)}" stroke-linejoin="round" stroke-linecap="round"'


class Icon:
    def __init__(self, title):
        self.title, self.parts, self.defs, self.n = title, [], [], 0

    def fill(self, pts, color):
        self.parts.append(f'<path d="{path(pts)}" fill="{color}"/>')

    def line(self, pts, color=INK, w=SW, close=False):
        self.parts.append(f'<path d="{path(pts, close)}" fill="none" {stroke(color, w)}/>')

    def shape(self, d, fill="none", color=None, w=SW):
        paint = f' {stroke(color, w)}' if color else ""
        self.parts.append(f'<path d="{d}" fill="{fill}"{paint}/>')

    def circle(self, cx, cy, r, fill, color=INK, w=1.8):
        self.parts.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="{fill}" {stroke(color, w)}/>')

    def clip(self, d):
        self.n += 1
        cid = f"c{self.n}"
        self.defs.append(f'<clipPath id="{cid}"><path d="{d}"/></clipPath>')
        self.parts.append(f'<g clip-path="url(#{cid})">')

    def end(self):
        self.parts.append("</g>")

    def svg(self):
        defs = f"<defs>{''.join(self.defs)}</defs>" if self.defs else ""
        body = "\n  ".join(self.parts)
        return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">\n  <title>{self.title}</title>\n  {defs}{body}\n</svg>\n'


# ---- the ribbon icon: a door lying face up, its hinge edge at the front left ----

class Iso:
    """A door lying face up: u along it (0..1, `a` px), v across it (0..1, `b` px), z up
    (face 0, back -1, `t` px). The hinge edge, v = 1, faces the front left."""

    def __init__(self, a=46.0, b=24.0, t=7.0):
        self.a, self.b, self.t = a, b, t
        C, S = math.cos(math.radians(30)), 0.5
        self.C, self.S = C, S
        self.cx = 32 - (a - b) * C / 2
        self.cy = 32 - ((a + b) * S + t) / 2

    def p(self, u, v, z=0.0):
        a, b = u * self.a, v * self.b
        return (self.cx + (a - b) * self.C, self.cy + (a + b) * self.S - z * self.t)

    def radii(self, r):
        """A circle of radius r px on the face, as the ellipse it is drawn as."""
        return r * math.sqrt(2) * self.C, r * math.sqrt(2) * self.S


def bore(ic, g, u, v, r, depth):
    """A round pocket: its far wall and floor seen through the opening, then the opening's rim."""
    cx, cy = g.p(u, v)
    rx, ry = g.radii(r)
    dz = depth * g.t
    opening = ellipse_d(cx, cy, rx, ry)
    ic.clip(opening)
    ic.shape(opening, A2)
    ic.shape(f"M{f(cx)} {f(cy - ry)}L{f(cx + rx)} {f(cy - ry)}L{f(cx + rx)} {f(cy + ry + dz)}L{f(cx)} {f(cy + ry + dz)}Z", A3)
    ic.shape(ellipse_d(cx, cy + dz, rx, ry), A1, INK, 1.4)
    ic.end()
    ic.shape(opening, "none", INK, 2.0)


def hinge_icon():
    ic, g = Icon("Euro Hinge"), Iso()
    ic.fill([g.p(0, 1), g.p(1, 1), g.p(1, 1, -1), g.p(0, 1, -1)], P2)
    ic.fill([g.p(1, 0), g.p(1, 1), g.p(1, 1, -1), g.p(1, 0, -1)], P3)
    ic.fill([g.p(0, 0), g.p(1, 0), g.p(1, 1), g.p(0, 1)], P1)
    # Two hinges along the hinge edge: each a cup set back from it, and two screw holes
    # a little further in, either side of the cup.
    for u in (0.24, 0.76):
        for k in (-1, 1):
            bore(ic, g, u + k * 0.17, 0.36, 1.8, 0.6)
        bore(ic, g, u, 0.68, 5.0, 0.7)
    ic.line([g.p(0, 0), g.p(1, 0), g.p(1, 0, -1), g.p(1, 1, -1), g.p(0, 1, -1), g.p(0, 1), g.p(0, 0)], close=True)
    ic.line([g.p(0, 1), g.p(1, 1), g.p(1, 0)])
    ic.line([g.p(1, 1), g.p(1, 1, -1)])
    return ic


# ---- the choices' pictures: doors from the front ----

def door(ic, x0, y0, x1, y1):
    ic.fill([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], P1)
    ic.line([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], INK, SW, close=True)


def cup(ic, x, y, inward, spread=5.4):
    """A hinge cup at (x, y) and its two screws, a little further from the edge (inward)."""
    ix, iy = inward
    sx, sy = -iy, ix  # along the edge
    for k in (-1, 1):
        ic.circle(x + 3.6 * ix + spread * k * sx, y + 3.6 * iy + spread * k * sy, 1.3, A3, INK, 1.2)
    ic.circle(x, y, 3.8, A2, INK, 1.8)


X0, X1, Y0, Y1 = 17.0, 47.0, 5.0, 59.0
E = 5.5  # the cups' centres from the hinge edge


def placement(edge):
    ic = Icon(f"Placement: {edge} edge")
    door(ic, X0, Y0, X1, Y1)
    if edge == "Left":
        pts, inward = [(X0 + E, Y0 + 10), (X0 + E, Y1 - 10)], (1, 0)
    elif edge == "Right":
        pts, inward = [(X1 - E, Y0 + 10), (X1 - E, Y1 - 10)], (-1, 0)
    elif edge == "Top":
        pts, inward = [(X0 + 7, Y0 + E), (X1 - 7, Y0 + E)], (0, 1)
    else:
        pts, inward = [(X0 + 7, Y1 - E), (X1 - 7, Y1 - E)], (0, -1)
    for x, y in pts:
        cup(ic, x, y, inward, 5.4 if inward[1] == 0 else 4.4)
    return ic


def doors(n):
    ic = Icon("One door" if n == 1 else "Two doors (a pair)")
    if n == 1:
        door(ic, X0, Y0, X1, Y1)
        for y in (Y0 + 10, Y1 - 10):
            cup(ic, X0 + E, y, (1, 0))
    else:
        door(ic, 5, Y0, 31, Y1)
        door(ic, 33, Y0, 59, Y1)
        for y in (Y0 + 10, Y1 - 10):
            cup(ic, 5 + E, y, (1, 0))
            cup(ic, 59 - E, y, (-1, 0))
    return ic


def screws(mode):
    """A screw hole in section: a flat-bottomed pocket, or a drilled hole with its point."""
    ic = Icon(f"Screw holes: {mode}")
    top, bot, l, r = 22.0, 50.0, 6.0, 58.0
    if mode == "Pocketing":
        hole = [(25, top), (25, 38), (39, 38), (39, top)]
    else:
        hole = [(28.5, top), (28.5, 37), (32, 41), (35.5, 37), (35.5, top)]
    ic.fill([(l, top)] + hole + [(r, top), (r, bot), (l, bot)], P2)
    ic.line(hole, A3, 3.0)
    ic.line([(l, top)] + hole + [(r, top), (r, bot), (l, bot)], INK, SW, close=True)
    # The bit above the hole.
    if mode == "Pocketing":
        ic.fill([(28.5, 4), (35.5, 4), (35.5, 16), (28.5, 16)], A2)
        ic.line([(28.5, 4), (28.5, 16), (35.5, 16), (35.5, 4)], INK, 2.0)
        for y in (7.5, 11.5):
            ic.line([(28.5, y + 1.5), (35.5, y - 1.5)], INK, 1.4)
    else:
        ic.fill([(29.5, 4), (34.5, 4), (34.5, 13), (32, 16.5), (29.5, 13)], A2)
        ic.line([(29.5, 4), (29.5, 13), (32, 16.5), (34.5, 13), (34.5, 4)], INK, 2.0)
        for y in (7.0, 10.5):
            ic.line([(29.5, y + 1.3), (34.5, y - 1.3)], INK, 1.4)
    return ic


ICONS = {"euro-hinge": hinge_icon()}
for e in ("Left", "Right", "Top", "Bottom"):
    ICONS[f"placement-{e.lower()}"] = placement(e)
ICONS["doors-1"], ICONS["doors-2"] = doors(1), doors(2)
for m in ("Pocketing", "Drilling"):
    ICONS[f"screws-{m.lower()}"] = screws(m)

if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "icons")
    os.makedirs(out, exist_ok=True)
    for name, ic in ICONS.items():
        with open(os.path.join(out, f"{name}.svg"), "w") as fh:
            fh.write(ic.svg())
    print(f"{len(ICONS)} icons in {os.path.normpath(out)}")
