#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Print what a person needs to read on the board: battery polarity, buttons, the display's pins, the soil line.
Coordinates are millimetres from the head's upper left corner. Run again after a change: it replaces its own texts."""
import re
import sys
import uuid

X0, Y0 = 100, 60
FRONT = [("+", 41.2, 26.4, 0, 1.2), ("-", 41.2, 20.7, 0, 1.2), ("WATERED", 45.6, 56, 0, 0.9), ("soil", 32, 65.2, 0, 1.0)]
BACK = [("GreenCraft", 25, 12, 0, 3.0), ("USB 5 V", 11, 17, 0, 1.0), ("3 x AA", 42, 19.6, 0, 1.0), ("+", 41.2, 24.5, 0, 1.2),
        ("-", 41.2, 22.5, 0, 1.2), ("soil", 32, 65.2, 0, 1.0)]
# the header J104: odd pins below, even ones above. TX and RX are the chip's serial port when the display and the blue light are not used
for i, (odd, even) in enumerate(zip("DRV PEN SDA SCL 3V3 IO8 EN VSYS".split(), "GND GND GND GND GND IO9 TX RX".split())):
    FRONT += [(odd, 8.01 + 2.54 * i, 49.9, 0, 0.8), (even, 8.01 + 2.54 * i, 39.4, 0, 0.8)]
FRONT += [("I2C", 37.4, 55, 0, 0.8), ("RESET", 45, 34.9, 0, 0.8)]


# the test points on the back carry their net's name, not their reference
POINTS = {"TP15": "VBUS", "TP10": "PEN", "TP6": "SDA", "TP5": "SCL", "TP4": "3V3", "TP3": "EN", "TP1": "3V3S", "TP8": "BTN",
          "TP12": "IO9", "TP14": "VSYS", "TP13": "TX", "TP11": "IO8", "TP9": "BAT", "TP7": "RX", "TP2": "GND"}


def points(t):
    """Hides the points' references and gives each one's name and place."""
    out = []
    for ref, name in POINTS.items():
        for f in re.finditer(r'\n\t\(footprint (?:.|\n)*?\n\t\)', t):
            if f'"Reference" "{ref}"' not in f[0]:
                continue
            x, y = map(float, re.search(r'\n\t\t\(at ([\d.]+) ([\d.]+)', f[0]).groups())
            out.append((name, x - X0, y - Y0 - 1.3, 0, 0.8))
            prop = re.search(r'\n\t\t\(property "Reference" (?:.|\n)*?\n\t\t\)', f[0])[0]
            if "(hide yes)" not in prop:
                t = t.replace(f[0], f[0].replace(prop, prop[:-4] + "\n\t\t\t(hide yes)\n\t\t)"))
            break
    return t, out


def main(path):
    t = open(path).read()
    t = re.sub(r'\n\t\(gr_text (?:.|\n)*?\n\t\)', lambda m: "" if '"1eaf' in m[0] else m[0], t)
    t, names = points(t)
    out = []
    for layer, texts in (("F.SilkS", FRONT), ("B.SilkS", BACK + names)):
        for s, x, y, rot, size in texts:
            uid = "1eaf" + str(uuid.uuid4())[4:]
            just = " (justify mirror)" if layer[0] == "B" else " "
            align = just.rstrip()
            out.append(f'\t(gr_text "{s}"\n\t\t(at {X0 + x:g} {Y0 + y:g} {rot})\n\t\t(layer "{layer}")\n\t\t(uuid "{uid}")\n'
                       f'\t\t(effects (font (size {size:g} {size:g}) (thickness {max(.15, size * .16):g})){align})\n\t)')
    t = t.rstrip()
    open(path, "w").write(t[:-1] + "\n".join(out) + "\n)\n")


if __name__ == "__main__":
    main(sys.argv[1])
