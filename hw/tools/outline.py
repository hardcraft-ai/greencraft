#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Write GreenCraft's outline, ground planes and soil electrode into the board file (run once on a new board).

The head is 50 x 62 mm; the stake below it is 20 mm wide and goes 80 mm into the soil. The electrode is copper on
the inner layers next to the faces (In1, In4), so 0.1 mm of glass and resin and the solder mask cover it.
Coordinates are millimetres from the head's upper left corner.
"""
import re
import sys
import uuid

X0, Y0 = 100, 60
OUTLINE = [(0, 0), (50, 0), (50, 62), (35, 62), (35, 130), (25, 142), (15, 130), (15, 62), (0, 62)]
GND = [(.5, 5.7), (49.5, 5.7), (49.5, 61.5), (34.5, 61.5), (34.5, 129.8), (25, 141.2), (15.5, 129.8), (15.5, 77),
       (15.5, 61.5), (.5, 61.5)]
SENSE = [(22, 79.5), (28, 79.5), (28, 82), (30, 84), (30, 126), (28, 128.5), (22, 128.5), (20, 126), (20, 84), (22, 82)]
POUR = [(.5, 5.7), (49.5, 5.7), (49.5, 61.5), (34.5, 61.5), (34.5, 77), (15.5, 77), (15.5, 61.5), (.5, 61.5)]


def pts(p):
    return "(pts " + " ".join(f"(xy {X0 + x:g} {Y0 + y:g})" for x, y in p) + ")"


def zone(text, net, layers, p, name, priority=0, clearance=.2):
    names = " ".join(f'"{x}"' for x in layers)
    number = re.search(rf'\(net (\d+) "{re.escape(net)}"\)', text)     # KiCad 9 numbers its nets, KiCad 10 only names them
    tie = f'(net {number[1]}) (net_name "{net}")' if number else f'(net "{net}")'
    return (f'\t(zone {tie} (layers {names}) (uuid "{uuid.uuid4()}") (name "{name}") (hatch edge 0.5) '
            f"(priority {priority}) (connect_pads (clearance {clearance})) (min_thickness 0.25) "
            f"(fill (thermal_gap 0.3) (thermal_bridge_width 0.4)) (polygon {pts(p)}))")


def rule(name, p, copper, pour="allowed"):
    return (f'\t(zone (layers "*.Cu") (uuid "{uuid.uuid4()}") (name "{name}") (hatch edge 0.5) '
            f"(connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks {copper}) (vias {copper}) "
            f"(pads allowed) (copperpour {pour}) (footprints {'allowed' if name == 'antenna' else 'not_allowed'})) (fill) (polygon {pts(p)}))")


def main(path):
    text = open(path).read().rstrip()
    assert "soil-sense" not in text, "already written"
    lines = [f'\t(gr_line (start {X0 + a[0]:g} {Y0 + a[1]:g}) (end {X0 + b[0]:g} {Y0 + b[1]:g}) '
             f'(stroke (width 0.1) (type default)) (layer "Edge.Cuts") (uuid "{uuid.uuid4()}"))'
             for a, b in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1])]
    lines += [zone(text, "GND", ["In1.Cu", "In4.Cu"], GND, "ground"),
              zone(text, "/SOIL", ["In1.Cu", "In4.Cu"], SENSE, "soil-sense", 5, 1.5),
              zone(text, "GND", ["F.Cu", "B.Cu"], POUR, "pour"),
              rule("soil", [(15, 82), (35, 82), (35, 142), (15, 142)], "not_allowed"),
              rule("antenna", [(0, -10), (50, -10), (50, 5.4), (0, 5.4)], "not_allowed", "not_allowed"),
              rule("shaft", [(15, 62.6), (35, 62.6), (35, 66), (15, 66)], "allowed")]
    assert text.endswith(")")
    open(path, "w").write(text[:-1] + "\n".join(lines) + "\n)\n")


if __name__ == "__main__":
    main(sys.argv[1])
