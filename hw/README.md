# Hardware, revision A

![The side with the parts](../docs/img/rev-a-parts.png)

A KiCad 10 project: `greencraft.kicad_pro`. The head is 50 x 62 mm, the stake 20 x 80 mm. Six copper layers in the
fab's 1.6 mm build-up JLC06161H-3313: front, ground, two signal layers, ground, back. All parts but the display and the light are on
the front. The board has `greencraft r1-x` printed on it. Licensed under CERN-OHL-S-2.0 (see `LICENSE` here).

## How it works

| Part | Job |
|---|---|
| U101 ESP32-C6-MINI-1-N4 | Controller and radio. IO2, the "watered" button, can wake it from deep sleep. |
| E101 and the copper in the stake | Soil moisture. MOIST_DRV gives a square wave of about 1 MHz through 10 kOhm to an electrode on the layers next to the faces; D102 and C116 make a voltage of what is left. Wetter soil, larger capacitance, lower voltage. |
| U107 TMP117 | Temperature near the soil |
| U105 SHT40 | Temperature and humidity of the air |
| U104 VEML6040 | Light: red, green, blue and white |
| U106 MMC5603NJ | Magnetic field, for the turning of the pot |
| J103 | The display module, WeAct Studio 1.54 inch, 200 x 200, on the back |
| D103, Q103 to Q105 | RGB light, 5 mm, on the back, fed from the battery side |
| BZ101 | Piezo beeper between two pins driven in opposite phase. It has no magnet to disturb U106. |
| Q102 | Cuts the supply of the sensors and the display while the board sleeps |
| U103 RT9080-33 | 3.3 V supply with a small current of its own |
| Q101, D101 | Takes USB when it is there and the battery when not; stops a battery put in backwards |
| J104 | 2x8 header, not fitted: measuring points and the pins left over (below) |
| J105 | Place for a 4-pin I2C socket, not fitted: 1 ground, 2 switched 3.3 V (off while the board sleeps), 3 SDA, 4 SCL |

J104, pin by pin:

| Pin | Carries | Pin | Carries |
|---|---|---|---|
| 1 | MOIST_DRV | 2 | GND |
| 3 | PER_EN_N, low when the sensors have power | 4 | GND |
| 5 | SDA | 6 | GND |
| 7 | SCL | 8 | GND |
| 9 | +3V3 | 10 | GND |
| 11 | IO8, the only pin with no other use | 12 | IO9, boot |
| 13 | EN, reset | 14 | TXD0, also the display's chip select |
| 15 | VSYS | 16 | RXD0, also the light's blue |

Test pads for the supplies, the signals and ground are on the board for a scope or a bed of nails.

## Putting it together

1. Have the front assembled. J103, J104, J105 and D103 are marked "do not populate": they are not for the assembly house.
2. Solder the light D103 to the back. Part used in the design: MHLA5319URGBDWT, common anode, pins red, anode, green, blue.
3. Screw the display module to the back with four M3 screws and 2.5 mm spacers and solder its own 2x4 header, or put a socket
   there and use spacers of about 11 mm. **Brass or nylon, not steel:** steel disturbs the magnetic sensor.
4. Seal the stake and its cut edges with a lacquer that stands water.

## What was checked

On the layout as committed, 27 December 2026, with KiCad 10.0.8: no electrical errors; nothing unconnected; the board
agrees with the schematic; no design rule errors, and these warnings:

- 1 place where the battery's measuring line runs nearer to a USB line than the 1 mm wished: 0.83 mm;
- 10 places where the printed outline of a connector crosses the board's edge, as the connectors stand over it;
- 1 printed text (SDA) that touches a test pad, so a bit of it is left out;
- 16 about footprints that differ from the copies in KiCad's library, or whose library was not at hand.

The strip round the antenna is free of copper on every layer, and the ground is whole under the USB lines, the
electrode's drive and the display's clock. Ground vias stand every 2.5 mm round the edge of the head and of the stake's
upper part, and beside every layer change of the drive and one of the two of the USB lines; the other has its nearest
one 3.3 mm away.

## What is uncertain

- The electrode: its size, the drive and the detector are calculated. Different soils will need their own calibration.
- The 1 MHz drive on an 80 mm stake may radiate. Not measured.
- The row of ground vias stops where the electrode begins, to keep holes out of the part in the soil, and has two gaps of 5 and 10 mm.
- The light sensor and the buttons are on the side away from the display.
- Whether the magnetic sensor can tell a turned pot beside the display's and the battery's metal.

## Files

- `greencraft.kicad_sym`, `greencraft.pretty/`: symbols and footprints KiCad's libraries do not have, or have in another form.
  `tools/library.py` writes most of them; the ESP32 module and the logic header are KiCad's own, changed.
- `models/`: a 3D model of the display module, written by `tools/epaper_model.py` with the picture of `tools/screen/demo.html`.
- `classes.json`: track widths and clearances with their reasons.
- `tools/outline.py`: the outline, the ground and the electrode. `tools/legend.py`: the printed texts.
- The board names 3D models in a folder `3dmodels/` that is not here, as they belong to the parts' seller. The board
  works without them; `pcbcraft models greencraft.kicad_pcb --fetch U101` and so on gets them by part number.
