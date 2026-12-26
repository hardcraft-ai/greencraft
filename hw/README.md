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
| J104 | Header for a logic analyser, not fitted |

## Putting it together

1. Have the front assembled. J103, J104 and D103 are marked "do not populate": they are not for the assembly house.
2. Solder the light D103 to the back. Part used in the design: MHLA5319URGBDWT, common anode, pins red, anode, green, blue.
3. Screw the display module to the back with four M3 screws and 2.5 mm spacers and solder its own 2x4 header, or put a socket
   there and use spacers of about 11 mm. **Brass or nylon, not steel:** steel disturbs the magnetic sensor.
4. Seal the stake and its cut edges with a lacquer that stands water.

## What was checked

On the layout as committed, 27 December 2026, with KiCad 10.0.8: no electrical errors; nothing unconnected; the board
agrees with the schematic; no design rule errors, and these warnings:

- 14 places where the analog lines run nearer to the USB lines than the 1 mm wished, 0.21 mm at the nearest;
- 10 places where the printed outline of a connector crosses the board's edge, as the connectors stand over it;
- 1 footprint (U105) that differs from the copy in KiCad's library.

The strip round the antenna is free of copper on every layer, and the ground is whole under the USB lines, the
electrode's drive and the display's clock.

## What is uncertain

- The electrode: its size, the drive and the detector are calculated. Different soils will need their own calibration.
- The 1 MHz drive on an 80 mm stake may radiate. Not measured.
- Two layer changes, of a USB line and of the drive, have no ground via within 2.5 mm, and there is no row of ground vias round the edge.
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
