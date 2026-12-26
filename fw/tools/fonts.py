#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Draws the letters the display uses, once, into fw/core/src/font_data.rs: python3 fonts.py FOLDER_OF_DEJAVU_TTF

DejaVu Sans Condensed would be narrower, DejaVu Sans Bold is what most machines have. Needs Pillow. The firmware does
not run this: its output is in the repository.
"""
import pathlib
import sys
from PIL import Image, ImageDraw, ImageFont

TEXT = "".join(map(chr, range(32, 127))) + "°ÅÄÖåäö"
FACES = [("SMALL", 13, TEXT), ("TEXT", 15, TEXT), ("LARGE", 17, TEXT), ("HUGE", 44, "0123456789-")]


def main():
    ttf = str(pathlib.Path(sys.argv[1]) / "DejaVuSans-Bold.ttf")
    out = ["// SPDX-License-Identifier: Apache-2.0 AND Bitstream-Vera",
           "// Made by fw/tools/fonts.py from DejaVu Sans Bold (fonts/LICENSE_DEJAVU). Do not edit.",
           "use crate::screen::{Face, Glyph};", ""]
    for name, size, chars in FACES:
        font = ImageFont.truetype(ttf, size)
        ascent, descent = font.getmetrics()
        height = ascent + descent
        bits, glyphs = [], []
        for c in sorted(chars):
            left, _, right, _ = font.getbbox(c, anchor="ls")
            width, shift = max(right - min(left, 0), 1), -min(left, 0)
            im = Image.new("1", (width, height), 0)
            draw = ImageDraw.Draw(im)
            draw.fontmode = "1"
            draw.text((shift, ascent), c, font=font, fill=1, anchor="ls")
            start = len(bits)
            px = im.load()
            for y in range(height):
                for x in range(0, width, 8):
                    bits.append(sum(0x80 >> i for i in range(8) if x + i < width and px[x + i, y]))
            glyphs.append((c, width, round(font.getlength(c)), start))
        out.append(f"static {name}_BITS: [u8; {len(bits)}] = [")
        for i in range(0, len(bits), 24):
            out.append("    " + " ".join(f"{b}," for b in bits[i:i + 24]))
        out.append("];")
        out.append(f"static {name}_GLYPHS: [Glyph; {len(glyphs)}] = [")
        for c, w, adv, start in glyphs:
            q = {"'": "\\'", "\\": "\\\\"}.get(c, c)
            out.append(f"    Glyph {{ c: '{q}', width: {w}, advance: {adv}, start: {start} }},")
        out.append("];")
        out.append(f"/// DejaVu Sans Bold, {size} pixels")
        out.append(f"pub static {name}: Face = Face {{ height: {height}, ascent: {ascent}, glyphs: &{name}_GLYPHS, bits: &{name}_BITS }};")
        out.append("")
    (pathlib.Path(__file__).parent.parent / "core/src/font_data.rs").write_text("\n".join(out))


main()
