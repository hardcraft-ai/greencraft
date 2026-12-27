# Firmware

In Rust. Two parts, so that nearly all of it can be tried without a board:

| Part | What | State |
|---|---|---|
| `core/` | The sensors, the display's controller, what is remembered in sleep, when to ask for water, light, a turn or batteries, and the picture | Written. Tested on a computer against made-up pots and a made-up bus. **Not run on a board.** |
| `device/` | Revision A's pins, sleep, the soil measurement's 1 MHz drive, display, light, beeper, button, settings in flash, commands over USB | Written, and builds for the ESP32-C6. **Never run on any chip.** |

![Six pictures of the display, among them one that says water in 3 days, one that asks for water and one that asks for batteries](../docs/img/firmware-screens.png)

*Drawn by the firmware's own code on a computer. The figures are made up.*

## What it does

- **Forecast.** A straight line through the hours since the last watering says when the soil will be as dry as the plant
  stands. It takes 18 hours after a watering before there is one.
- **Asking for water.** The picture turns black, the red light flashes every 30 s and the beeper sounds every 6 hours,
  **never in the dark**. The button silences it for 6 hours; if the soil is still dry then, it asks again.
- **Watering seen by itself.** Soil 8 points wetter within three hours counts as watered, button or not.
- **Turning.** A reminder every 14 days. A lasting change of the magnetic field counts as a turn, so nothing has to be pressed.
- **A pot grown too small.** Soil that dries half again as fast as it did before the last waterings brings the line "Dries
  fast: new pot?". A hot week can do the same.
- **Light.** The light of the last 24 hours together, against what the plant needs.
- **Few refreshes.** The display is written only when its picture changes, and once a day.

Moisture is a scale of the pot's own: 0 % is the soil you called dry, 100 % the soil you called soaked. Until both are
given the display says "Not calibrated". All limits are settings (`core/src/settings.rs`); the defaults are first
guesses, not advice for any plant.

## The button

| Press | What it means | Answer |
|---|---|---|
| short | I watered it | a beep and a green flash |
| twice, quickly | show me more | two beeps, and a QR code on the display |
| 3 s | this soil is soaked: the 100 % point | two more beeps |
| 8 s | this soil is dry: the 0 % point | three more beeps |

Going past 3 s on the way to 8 s sets the dry point only.

## The code

![The display with a QR code](../docs/img/firmware-code.png)

A telephone's camera opens a page that shows the figures and draws the moisture of the last twelve days. No app, no
pairing, no Wi-Fi. All of it is in the link, after the `#`: a browser does not send that part, so nobody but the
telephone learns anything about the plant. What the digits mean is in `core/src/share.rs`, and the page is
[hardcraft.ai/pot](https://hardcraft.ai/pot/); its address is `PAGE` in the same file, if you want a page of your own.
The next measurement, within the hour, brings the usual picture back.

## Over USB

With a computer on the port the device stays awake and speaks [craftcore](https://github.com/hardcraft-ai/craftcore)'s
line protocol on a serial port: `++help` lists the commands, `++read` measures, `++code` gives the link to the plant's page, `++set` lists the settings and
`++set name Monstera` changes one. A sleeping device is not seen by the computer: press the button or reset first.

## Build and flash

Rust with the target `riscv32imac-unknown-none-elf`, and [espflash](https://github.com/esp-rs/espflash):

```sh
cd fw/device
cargo build --release
cargo run --release        # flashes the board on the USB port, and shows its serial port
```

### On the desk, before there is a board

A Seeed XIAO ESP32-C6 has the button's, the display's and the analog inputs' pins at its edge, under the numbers
revision A uses, and a display module goes straight onto it. The usual one is the 1.54" module of the board. A 2.13"
module of 250 x 122 with an SSD1680, black and white or with red, serves as well: it gets a picture of its own shape,
without red, from

```sh
cargo run --release --features wide-display
```

| Display | GPIO | XIAO |
|---|---|---|
| SDA | 18 | D10 |
| SCL | 19 | D8 |
| CS | 16 | D6 |
| D/C | 21 | D3 |
| RES | 22 | D4 |
| BUSY | 23 | D5 |
| VCC, GND | | 3V3, GND |

A button goes between D2 and GND. What is not connected is told as missing (`++read`), or, for the analog inputs, reads
as noise. **This has not been tried yet**, and a panel with red takes about 23 s to refresh.

## If something goes wrong

A watchdog runs from the start. After three restarts in a row that nobody asked for, the device sleeps an hour before
it tries again, so that a fault does not empty the cells; the button tries again at once. A sensor that does not answer
leaves its place on the display empty and the others working.

## To be found out on a real board

- that it sleeps at the current that was calculated, and that button and clock wake it
- the soil input's readings in dry and soaked soil, and whether a straight line between them will do
- the display: its waveform, which way up the picture is, and whether four seconds is what a refresh takes
- how far the magnetic field changes when a pot is turned
- whether the light and the beeper are noticed, and not a nuisance

## Try the judgement without a board

```sh
cd fw/core
cargo test                               # weeks of a pot's life in a moment
cargo run --example screens -- FOLDER    # the display's pictures, as PBM files
```

The letters are DejaVu Sans Bold, drawn into dots by `tools/fonts.py`; its licence is in `core/fonts/`.
