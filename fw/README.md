# Firmware

In Rust. Two parts, so that nearly all of it can be tried without a board:

| Part | What | State |
|---|---|---|
| `core/` | The sensors, the display's controller, what is remembered in sleep, when to ask for water, light, a turn or batteries, and the picture | Written. Tested on a computer against made-up pots and a made-up bus. **Not run on a board.** |
| the device | Pins, sleep, the soil measurement's 1 MHz drive, light, beeper, button, settings over USB | Not started |

![Six pictures of the display, among them one that says water in 3 days, one that asks for water and one that asks for batteries](../docs/img/firmware-screens.png)

*Drawn by the firmware's own code on a computer. The figures are made up.*

## What it does

- **Forecast.** A straight line through the hours since the last watering says when the soil will be as dry as the plant
  stands. It takes 18 hours after a watering before there is one.
- **Asking for water.** The picture turns black, the red light flashes every 30 s and the beeper sounds every 6 hours,
  **never in the dark**. The button silences it for 6 hours; if the soil is still dry then, it asks again.
- **Watering seen by itself.** Soil 8 points wetter within three hours counts as watered, button or not.
- **Turning.** A reminder every 14 days. A lasting change of the magnetic field counts as a turn, so nothing has to be pressed.
- **Light.** The light of the last 24 hours together, against what the plant needs.
- **Few refreshes.** The display is written only when its picture changes, and once a day.

Moisture is a scale of the pot's own: 0 % is the soil you called dry, 100 % the soil you called soaked. Until both are
given the display says "Not calibrated". All limits are settings (`core/src/settings.rs`); the defaults are first
guesses, not advice for any plant.

## Try it

```sh
cd fw/core
cargo test                               # weeks of a pot's life in a moment
cargo run --example screens -- FOLDER    # the display's pictures, as PBM files
```

The letters are DejaVu Sans Bold, drawn into dots by `tools/fonts.py`; its licence is in `core/fonts/`.
