# GreenCraft

[GreenCraft](https://hardcraft.ai/greencraft/) is part of [Hardcraft](https://hardcraft.ai): open bench tools for embedded developers, designed with AI.

A sensor for a flower pot that tells you when the plant needs you. It stands in the soil, says what matters on its own
paper-like display, and calls for help with a bright light and a beep. No app and no Wi-Fi are needed.

![The board of revision A from the display's side: an e-paper display held by four screws, a light above it, and a stake that goes into the soil](docs/img/rev-a-display.png)

*Drawn from the design files, not a photograph. The picture on the display is an example, not a measurement.*

> **Status:** revision A, designed in December 2026 and about to be made as a small first batch, to learn from.
> **No board has been built or measured.** A first firmware is written, and has not been run on any hardware. Expect
> mistakes in both.

## What it is made to do

- **Say when to water.** The moisture of the soil, measured through the board itself: no bare metal in the soil to corrode.
- **Watch the plant's place.** Light as the plant gets it, the temperature of the soil and of the air, and the air's humidity.
- **Remind you to turn the pot.** A small magnetic sensor notices whether it has been turned.
- **Tell it on the spot.** A 1.54 inch e-paper display that keeps its picture without power, an RGB light that is seen
  across the room, and a beeper.
- **Know that you watered.** Press the button; it answers with a beep and a green flash.
- **Run on three AA cells**, ordinary or rechargeable. Rechargeable ones are charged in their own charger. USB-C is for
  programming, and powers the board too.
- **Talk only if you want it to.** The controller, an ESP32-C6, has Wi-Fi, Bluetooth and Thread. The display alone is to be enough.

These are what the board is designed for. The parts are there, and a first firmware for them is in the branch
[`wip/firmware`](https://github.com/hardcraft-ai/greencraft/tree/wip/firmware); none of it has been tried on a board.

## What exists

| Part | State |
|---|---|
| Schematic ([PDF](docs/schematic-rev-a.pdf), `hw/`) | Drawn. KiCad's electrical check finds no errors. Not reviewed by a second person. |
| Board (`hw/greencraft.kicad_pcb`) | Laid out, every connection routed. KiCad's design rule check finds no errors; its warnings are listed in [hw/README.md](hw/README.md). Not made yet. |
| Datasheet ([PDF](docs/datasheet/GreenCraft-rev-A-datasheet.pdf)) | Issue 0.2, preliminary: design values only, each marked with where it comes from (the schematic, a maker's datasheet, the board file, or planned firmware). Written in `docs/datasheet/greencraft-rev-a.html`. |
| Soil electrode | Calculated only. It has to be measured and calibrated in dry and wet soil. |
| Battery life | Calculated only, without the light and the beeper: about 3 years measuring once an hour, about 11 months every 15 minutes. |
| Display | WeAct Studio's 1.54 inch module. Its holes and pins are placed after the maker's drawing; not tried with a real one. |
| Firmware | First version in the branch [`wip/firmware`](https://github.com/hardcraft-ai/greencraft/tree/wip/firmware), in Rust. It compiles, and its logic and pictures are tested on a computer. Not run on hardware. |
| Extra pins | An I²C socket (J105) for one more sensor, and a header (J104) with the bus, the supply, the boot and reset lines, the serial port and one free pin, IO8. Neither is fitted. |

## Build one?

Wait for the first batch to be measured, unless you like finding faults. If you do: [hw/README.md](hw/README.md) says how
it is put together and what is known to be uncertain. Tell what you find in an issue.

## How it was made

The schematic, the board and the pictures were made by an AI assistant with [PCBCraft](https://hardcraft.ai/pcbcraft/)
and KiCad, with a person deciding what the thing should be.

## Principles

- **Original work only**, facts in our own words: [CONTRIBUTING.md](CONTRIBUTING.md).
- **Say what was tested.** What is not measured is marked as not measured.

## Licences

Code: Apache-2.0 ([LICENSE](LICENSE)). Documentation and pictures: CC BY 4.0 ([docs/LICENSE](docs/LICENSE)). Hardware
design files: CERN-OHL-S-2.0 ([hw/LICENSE](hw/LICENSE)). The names of makers and parts belong to their owners;
GreenCraft is not connected with them.
