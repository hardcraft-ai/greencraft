#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Print what a person needs to read on the board: battery polarity, buttons, the display's pins, the soil line.
Coordinates are millimetres from the head's upper left corner. Run again after a change: it replaces its own texts."""
import re
import sys
import uuid

X0, Y0 = 100, 60
FRONT = [("+", 41.2, 26.4, 0, 1.2), ("-", 41.2, 20.7, 0, 1.2), ("WATERED", 43.2, 56, 0, 1.0), ("soil", 32, 65.2, 0, 1.0)]
BACK = [("GreenCraft", 25, 12, 0, 3.0), ("USB 5 V", 11, 17, 0, 1.0), ("3 x AA", 42, 28, 0, 1.0), ("+", 41.2, 24.5, 0, 1.2),
        ("-", 41.2, 22.5, 0, 1.2), ("soil", 32, 65.2, 0, 1.0)]


def main(path):
    t = open(path).read()
    t = re.sub(r'\n\t\(gr_text (?:.|\n)*?\n\t\)', lambda m: "" if '"1eaf' in m[0] else m[0], t)
    out = []
    for layer, texts in (("F.SilkS", FRONT), ("B.SilkS", BACK)):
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
