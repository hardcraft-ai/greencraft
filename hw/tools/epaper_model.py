#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Write models/weact_epaper_1.54.wrl: the display module from its maker's drawing, with the picture of
tools/screen/demo.pbm on it. Frame as in library.py: seen from the display's side, pad 1 at the origin; z grows
away from the board the module is on. The module stands 2.54 mm off the board, on its header's plastic."""
import math
from pathlib import Path

from library import ACTIVE, HOLES, MODULE, PANEL, ROOT

GAP, PCB, GLASS = 2.54, 1.6, 1.0
COLOURS = {"pcb": ".04 .04 .045", "plastic": ".03 .03 .03", "glass": ".80 .81 .79", "paper": ".90 .90 .87", "ink": ".05 .05 .06",
           "brass": ".80 .62 .28", "tin": ".75 .75 .75", "tail": ".70 .45 .12"}
out = ["#VRML V2.0 utf8", "# GreenCraft, Apache-2.0: WeAct 1.54 inch e-paper module, plain shapes from the maker's drawing"]


def shape(colour, points, faces):
    p = ",".join(f"{x / 2.54:.4f} {-y / 2.54:.4f} {z / 2.54:.4f}" for x, y, z in points)
    i = ",".join(",".join(map(str, fc)) + ",-1" for fc in faces)
    out.append(f"Shape {{ appearance Appearance {{ material Material {{ diffuseColor {COLOURS[colour]} specularColor .1 .1 .1 shininess .2 }} }} "
               f"geometry IndexedFaceSet {{ solid TRUE coord Coordinate {{ point [{p}] }} coordIndex [{i}] }} }}")


def prism(colour, ring, z1, z2):
    """A convex outline between two heights; every face is wound so that it looks outward."""
    n = len(ring)
    if sum(ring[i][0] * ring[(i + 1) % n][1] - ring[(i + 1) % n][0] * ring[i][1] for i in range(n)) > 0:
        ring = ring[::-1]       # y is turned over in the file, so counter-clockwise there is clockwise here
    shape(colour, [(x, y, z) for z in (z1, z2) for x, y in ring],
          [list(range(n))[::-1], list(range(n, 2 * n))] + [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)])


def rect(x1, y1, x2, y2):
    return [(x1, y1), (x2, y1), (x2, y2), (x1, y2)]


def disc(x, y, d, n=24):
    return [(x + d / 2 * math.cos(2 * math.pi * i / n), y + d / 2 * math.sin(2 * math.pi * i / n)) for i in range(n)]


def main():
    x1, y1, x2, y2 = MODULE
    top = GAP + PCB
    # the notch where the panel's tail goes round the edge, away from the header
    n = x1 + 3.4
    for ring in ([(n, y1), (x2 - 1.5, y1), (x2, y1 + 1.5), (x2, y2 - 1.5), (x2 - 1.5, y2), (n, y2)],
                 [(x1, y1 + 5.4), (x1, y1 + 1.5), (x1 + 1.5, y1), (n, y1), (n, y1 + 8.8)],
                 [(x1, y2 - 5.4), (x1, y2 - 1.5), (x1 + 1.5, y2), (n, y2), (n, y2 - 8.8)]):
        prism("pcb", ring, GAP, top)
    prism("glass", rect(*PANEL), top, top + GLASS)
    prism("tail", rect(PANEL[0] - 3.2, 3.81 - 6.25, PANEL[0], 3.81 + 6.25), top - .1, top + .1)
    ax, ay, bx, by = ACTIVE
    z = top + GLASS + .02
    prism("paper", rect(ax - .6, ay - .6, bx + .6, by + .6), top + GLASS, z)
    rows = [r for r in (ROOT / "tools/screen/demo.pbm").read_text().split("\n")[3:] if r]
    points, faces, step = [], [], (bx - ax) / 200
    for y, row in enumerate(rows):
        x = 0
        while x < 200:
            e = x
            while e < 200 and row[e] == row[x]:
                e += 1
            if row[x] == "1":
                n = len(points)
                points += [(ax + a * step, ay + b * step, z + .02) for a, b in ((x, y + 1), (e, y + 1), (e, y), (x, y))]
                faces.append([n, n + 1, n + 2, n + 3])
            x = e
    shape("ink", points, faces)
    prism("plastic", rect(-3.81, -1.27, 1.27, 8.89), 0, GAP)
    for n in range(8):
        px, py = -2.54 * (n % 2), 2.54 * (n // 2)
        prism("tin", rect(px - .32, py - .32, px + .32, py + .32), -3.0, top + 1)
    for x, y in HOLES:
        prism("brass", disc(x, y, 5.0, 6), 0, GAP)
        prism("brass", disc(x, y, 5.5), top, top + 1.8)
        prism("plastic", rect(x - 1.6, y - .35, x + 1.6, y + .35), top + 1.8, top + 1.82)
    (ROOT / "models").mkdir(exist_ok=True)
    (ROOT / "models/weact_epaper_1.54.wrl").write_text("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
