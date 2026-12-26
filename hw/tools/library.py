#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Draw GreenCraft's own KiCad symbols and footprints from tables.

    python3 tools/library.py     writes greencraft.kicad_sym and greencraft.pretty/*.kicad_mod

Pins and lands are read from the makers' own documents, named with each part. The TMP117 footprint in
greencraft.pretty is not drawn here.
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FONT = "(effects (font (size 1.27 1.27)))"
HIDE = "(effects (font (size 1.27 1.27)) (hide yes))"

# name, reference letter, footprint, datasheet, description, left pins, right pins (number, name, type)
SYMBOLS = [
    ("RT9080-33", "U", "Package_TO_SOT_SMD:SOT-23-5",
     "https://www.richtek.com/assets/product_file/RT9080/DS9080-08.pdf",
     "Low-dropout regulator, 3.3 V, 600 mA, 2 uA quiescent current, input to 5.5 V, TSOT-23-5",
     [("1", "VIN", "power_in"), ("3", "EN", "input"), ("2", "GND", "power_in")],
     [("5", "VOUT", "power_out"), ("4", "NC", "no_connect")]),
    ("VEML6040", "U", "greencraft:VEML6040_OPLGA-4_2.0x1.25mm",
     "https://www.vishay.com/docs/84276/veml6040.pdf",
     "Light sensor, red, green, blue and white channels, 16 bit, I2C address 10h, 2.5 to 3.6 V",
     [("4", "VDD", "power_in"), ("1", "GND", "power_in")],
     [("2", "SDA", "bidirectional"), ("3", "SCL", "input")]),
    ("MMC5603NJ", "U", "greencraft:MMC5603NJ_WLP-4_0.82x0.82mm_P0.4mm",
     "https://www.memsic.com/Public/Uploads/uploadfile/files/20220119/MMC5603NJDatasheetRev.B.pdf",
     "Three-axis magnetic sensor, +-30 G, I2C address 30h, 1.62 to 3.6 V, WLP-4",
     [("B1", "VDD", "power_in"), ("A1", "VSA", "power_in")],
     [("B2", "SDA", "bidirectional"), ("A2", "SCL", "input")]),
    ("Soil_Electrode", "E", "greencraft:Soil_Electrode", "",
     "Capacitive soil electrode: copper areas of the board itself, drawn as zones on inner layers",
     [("1", "SENSE", "passive"), ("2", "GND", "passive")], []),
]


def f(x):
    return f"{x:.4f}".rstrip("0").rstrip(".") if abs(x) > 1e-9 else "0"


def symbol(name, ref, footprint, sheet, descr, left, right):
    rows = max(len(left), len(right))
    hw, top = 10.16, 2.54 * ((rows + 1) // 2)
    bottom = top - 2.54 * (rows + 1)
    pins = [f'\t\t\t(pin {k} line (at {f(s * (hw + 2.54))} {f(top - 2.54 * (i + 1))} {0 if s < 0 else 180}) '
            f'(length 2.54) (name "{n}" {FONT}) (number "{num}" {FONT}))'
            for s, side in ((-1, left), (1, right)) for i, (num, n, k) in enumerate(side)]
    bom = "no" if ref == "E" else "yes"
    return "\n".join([
        f'\t(symbol "{name}"', "\t\t(exclude_from_sim no)", f"\t\t(in_bom {bom})", "\t\t(on_board yes)",
        f'\t\t(property "Reference" "{ref}" (at {f(-hw)} {f(top + 1.27)} 0) (effects (font (size 1.27 1.27)) (justify left)))',
        f'\t\t(property "Value" "{name}" (at {f(-hw)} {f(bottom - 1.27)} 0) (effects (font (size 1.27 1.27)) (justify left)))',
        f'\t\t(property "Footprint" "{footprint}" (at 0 0 0) {HIDE})',
        f'\t\t(property "Datasheet" "{sheet}" (at 0 0 0) {HIDE})',
        f'\t\t(property "Description" "{descr}" (at 0 0 0) {HIDE})',
        f'\t\t(symbol "{name}_0_1"',
        f'\t\t\t(rectangle (start {f(-hw)} {f(top)}) (end {f(hw)} {f(bottom)}) '
        "(stroke (width 0.254) (type default)) (fill (type background)))", "\t\t)",
        f'\t\t(symbol "{name}_1_1"', *pins, "\t\t)", "\t\t(embedded_fonts no)", "\t)"])


def line(x1, y1, x2, y2, layer, w):
    return (f'\t(fp_line (start {f(x1)} {f(y1)}) (end {f(x2)} {f(y2)}) '
            f'(stroke (width {f(w)}) (type solid)) (layer "{layer}"))')


def rect(hx, hy, layer, w):
    c = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
    return [line(*c[i], *c[(i + 1) % 4], layer, w) for i in range(4)]


def footprint(name, descr, attr, cy, body):
    def text(kind, value, y, layer):
        return (f'\t(property "{kind}" "{value}" (at 0 {f(y)} 0) (layer "{layer}") '
                "(effects (font (size 1 1) (thickness 0.15))))")
    return "\n".join([
        f'(footprint "{name}"', "\t(version 20241229)", '\t(generator "greencraft")', '\t(layer "F.Cu")',
        f'\t(descr "{descr}")', text("Reference", "REF**", -cy - 1, "F.SilkS"), text("Value", name, cy + 1, "F.Fab"),
        f"\t(attr {attr})", *body, "\t(embedded_fonts no)", ")"]) + "\n"


def veml6040():
    """Vishay document 84276, rev. 1.7, figures 9 and 10: body 2.0 x 1.25; lands 0.35 high, 0.7 between rows,
    reaching 0.4 outside the body, and 0.5 (pin 3: 0.6) under it."""
    pads = [f'\t(pad "{n}" smd rect (at {f(x)} {f(y)}) (size {f(w)} 0.35) (layers "F.Cu" "F.Mask" "F.Paste"){" (zone_connect 2)" if n == "1" else ""})'
            for n, x, y, w in (("1", -.95, -.35, .9), ("2", -.95, .35, .9), ("3", .9, .35, 1.0), ("4", .95, -.35, .9))]
    marks = [line(-1.4, -.85, 1.0, -.85, "F.SilkS", .12), line(-1.0, .85, 1.0, .85, "F.SilkS", .12)]
    return footprint("VEML6040_OPLGA-4_2.0x1.25mm", "Vishay VEML6040, lands as the maker's layout drawing", "smd", 1.1,
                     rect(1.0, .625, "F.Fab", .1) + rect(1.65, 1.05, "F.CrtYd", .05) + marks + pads)


def mmc5603():
    """MEMSIC MMC5603NJ rev. B, pages 17 and 18: ball centres 0.4 apart, round lands 0.23. Top view: A1 upper
    left, A2 upper right, B1 lower left, B2 lower right."""
    pads = [f'\t(pad "{n}" smd circle (at {f(x)} {f(y)}) (size 0.23 0.23) (layers "F.Cu" "F.Mask" "F.Paste") '
            "(solder_mask_margin 0.05))"
            for n, x, y in (("A1", -.2, -.2), ("A2", .2, -.2), ("B1", -.2, .2), ("B2", .2, .2))]
    marks = [line(-.65, -.65, -.25, -.65, "F.SilkS", .12), line(-.65, -.65, -.65, -.25, "F.SilkS", .12)]
    return footprint("MMC5603NJ_WLP-4_0.82x0.82mm_P0.4mm", "MEMSIC MMC5603NJ, lands as the maker's drawing", "smd", 1.0,
                     rect(.41, .41, "F.Fab", .1) + rect(.9, .9, "F.CrtYd", .05) + marks + pads)


def electrode():
    """Two covered holes that join the electrode's zones on the inner layers to the circuit."""
    pads = [f'\t(pad "{n}" thru_hole circle (at {f(x)} 0) (size 0.6 0.6) (drill 0.3) (layers "*.Cu"))'
            for n, x in (("1", 0), ("2", 5))]
    court = [line(a, b, c, d, "F.CrtYd", .05) for a, b, c, d in
             ((-.6, -.6, 5.6, -.6), (5.6, -.6, 5.6, .6), (5.6, .6, -.6, .6), (-.6, .6, -.6, -.6))]
    return footprint("Soil_Electrode", "Joins the soil electrode, drawn as zones on inner layers",
                     "exclude_from_pos_files exclude_from_bom", 1.0, court + pads)

# The display module as its maker's drawing "WeAct-EpaperModule-1.54 Board Shape" gives it, seen from the display's
# side with the header on the right, pad 1 at the origin, y down.
MODULE = (-48.19, -12.49, 1.93, 20.11)
HOLES = [(-.87, -9.69), (-45.39, -9.69), (-.87, 17.31), (-45.39, 17.31)]
PANEL = (-41.79, -12.09, -4.47, 19.71)      # 37.32 x 31.8
ACTIVE = (-33.87, -9.69, -6.87, 17.31)      # 27.0 x 27.0


def box(b, layer, w):
    x1, y1, x2, y2 = b
    return [line(x1, y1, x2, y1, layer, w), line(x2, y1, x2, y2, layer, w), line(x2, y2, x1, y2, layer, w), line(x1, y2, x1, y1, layer, w)]


def epaper():
    """The module soldered flat on the board by its own 2x4 header, or plugged into a socket there; its four M3
    holes are the footprint's own, so they cannot go out of line with the pads."""
    pads = [f'\t(pad "{n}" thru_hole {"rect" if n == 1 else "circle"} (at {f(-2.54 * ((n - 1) % 2))} {f(2.54 * ((n - 1) // 2))}) '
            '(size 1.7 1.7) (drill 1) (layers "*.Cu" "*.Mask"))' for n in range(1, 9)]
    pads += [f'\t(pad "" np_thru_hole circle (at {f(x)} {f(y)}) (size 3.2 3.2) (drill 3.2) (layers "*.Cu" "*.Mask"))' for x, y in HOLES]
    model = ('\t(model "${KIPRJMOD}/models/weact_epaper_1.54.wrl" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))')
    x1, y1, x2, y2 = MODULE
    body = box(MODULE, "F.Fab", .1) + box(PANEL, "F.Fab", .1) + box((x1, y1 - .1, x2, y2 + .1), "F.CrtYd", .05)
    # the screw's head or nut on the far side of the board: 6.4 mm across
    body += [f'\t(fp_circle (center {f(x)} {f(y)}) (end {f(x + 3.3)} {f(y)}) (stroke (width .05) (type solid)) (fill no) (layer "B.CrtYd"))' for x, y in HOLES]
    return footprint("WeAct_EPaper_1.54", "WeAct Studio 1.54 inch e-paper module, 200 x 200, on its 2x4 header and four M3 holes",
                     "through_hole", 13, body + pads + [model])


def smd_logic():
    """The analyser's header in surface-mount form: no pins come through behind it, where the display lies."""
    src = (ROOT / "greencraft.pretty/Logic_2x04_P2.54mm_Vertical.kicad_mod").read_text()
    src = src.replace("Logic_2x04_P2.54mm_Vertical", "Logic_2x04_P2.54mm_SMD").replace("(attr through_hole)", "(attr smd)")
    src = src[:src.index('\t(pad "1"')].replace("(at -6.61 ", "(at -8.4 ").replace("(at 4.74 3.81 90)", "(at 6.2 3.81 90)")
    src = src.replace("(start -11.32 -3.30)", "(start -13.1 -3.30)").replace("(end 5.44 11.02)", "(end 6.9 9.4)").replace("(at 1.27 9.82 0)", "(at 1.27 10.2 0)")
    src = re.sub(r'\t\(fp_line\n(?:(?!\n\t\)).)*?F\.SilkS.*?\n\t\)\n', "", src, flags=re.S)
    marks = [line(-1.27, y, 3.81, y, "F.SilkS", .12) for y in (-1.38, 9.0)] + [line(-2.83, -.9, -1.27, -.9, "F.SilkS", .12)]
    pads = [f'\t(pad "{n}" smd rect (at {f(-1.255 if n % 2 else 3.795)} {f(2.54 * ((n - 1) // 2))}) (size 3.15 1) (layers "F.Cu" "F.Mask" "F.Paste"))' for n in range(1, 9)]
    model = ('\t(model "${KICAD10_3DMODEL_DIR}/Connector_PinHeader_2.54mm.3dshapes/PinHeader_2x04_P2.54mm_Vertical_SMD.step" '
             '(offset (xyz 1.27 -3.81 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))')
    return src + "\n".join(marks + pads + ["\t(embedded_fonts no)", model, ")"]) + "\n"


def main():
    (ROOT / "greencraft.kicad_sym").write_text("\n".join(
        ["(kicad_symbol_lib", "\t(version 20241209)", '\t(generator "greencraft")', *(symbol(*s) for s in SYMBOLS), ")"]) + "\n")
    for text in (veml6040(), mmc5603(), electrode(), epaper(), smd_logic()):
        (ROOT / "greencraft.pretty" / (text.split('"')[1] + ".kicad_mod")).write_text(text)


if __name__ == "__main__":
    main()
