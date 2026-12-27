// SPDX-License-Identifier: Apache-2.0
//! GreenCraft's firmware apart from the chip: it reads the sensors, judges how the plant does, and draws the display.
//!
//! Nothing here knows the ESP32-C6. The sensors and the display are reached through `embedded-hal-async`, time is a
//! count of seconds the caller gives, and everything runs on a computer too: `cargo test` lets a pot dry out for weeks
//! in a moment, and `cargo run --example screens` draws what the display would show.
//!
//! - [`sensors`]: the four chips on the I2C bus
//! - [`settings`]: what can be set for a plant, as words and numbers
//! - [`mind`]: what is remembered between measurements, and what follows from it: the message, the light, the sound
//! - [`screen`]: the 200 x 200 picture, and one of 250 x 122
//! - [`share`]: what the pot knows, as a link; [`qr`]: the code a telephone's camera reads it from
//! - [`epaper`]: the SSD1681 that shows it, or an SSD1680 on the desk
#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

pub mod epaper;
#[rustfmt::skip]
mod font_data;
pub mod mind;
pub mod qr;
pub mod screen;
pub mod sensors;
pub mod settings;
pub mod share;
