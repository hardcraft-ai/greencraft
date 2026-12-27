// SPDX-License-Identifier: Apache-2.0
//! What the pot knows, as a link in a QR code: a telephone's camera opens a page that draws it. All of it is after the
//! link's `#`, the part a browser keeps to itself: nothing about the plant is sent anywhere.
//!
//! Digits of fixed width, then a full stop and the plant's name, written as links write it: `%20` for a space. Nines
//! all through a field: not known.
//!
//! | Digits | What |
//! |---|---|
//! | 1 | the form of what follows: 1 |
//! | 3, 3, 3 | moisture, and the limits below and above which it is too dry or too wet, % |
//! | 3, 3 | air and soil temperature, °C, 40 added |
//! | 3 | humidity, % |
//! | 7 | light of the last 24 hours, lux hours |
//! | 4 | battery, mV |
//! | 4, 4 | hours since watering, and until the soil is dry |
//! | 3 | days since the pot was turned |
//! | 1 | the light: 0 unknown, 1 low, 2 fine, 3 high |
//! | 2 | the message, in the order of [`Message`] |
//! | 1 | hours since the last of the moistures below |
//! | 2 each | moisture every [`STEP`] seconds, oldest first, 98 at the most. A long name leaves room for fewer |

use crate::mind::{Message, Mind, Sun, DAY, HISTORY, HOUR};
use crate::qr::{Bits, Code};
use crate::settings::{Settings, NAME_MAX};
use core::fmt::{self, Write};

pub use crate::mind::STEP;

pub const PAGE: &str = "https://hardcraft.ai/pot/#";
const DIGITS: usize = 45 + 2 * HISTORY;

struct Text<const N: usize>([u8; N], usize);
impl<const N: usize> Text<N> {
    fn str(&self) -> &str {
        core::str::from_utf8(&self.0[..self.1]).unwrap_or("")
    }
}
impl<const N: usize> Write for Text<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.1 + s.len();
        self.0.get_mut(self.1..end).ok_or(fmt::Error)?.copy_from_slice(s.as_bytes());
        self.1 = end;
        Ok(())
    }
}

pub struct Link {
    digits: Text<DIGITS>,
    name: Text<{ 3 * NAME_MAX + 1 }>,
}

fn number(m: Message) -> u32 {
    match m {
        Message::WaterNow => 0,
        Message::NewBatteries => 1,
        Message::Thanks => 2,
        Message::NoSoilSensor => 3,
        Message::Calibrate => 4,
        Message::TooCold => 5,
        Message::TooHot => 6,
        Message::TooWet => 7,
        Message::WaterToday => 8,
        Message::WaterTomorrow => 9,
        Message::WaterIn(_) => 10,
        Message::SoilFine => 11,
    }
}

impl Link {
    pub fn of(mind: &Mind, s: &Settings) -> Self {
        let mut l = Link { digits: Text([0; DIGITS], 0), name: Text([0; 3 * NAME_MAX + 1], 0) };
        // never too long: the room was counted from the widths
        let _ = l.write(mind, s);
        l
    }

    fn write(&mut self, mind: &Mind, s: &Settings) -> fmt::Result {
        self.name.write_char('.')?;
        for b in s.name().bytes() {
            match b {
                b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'-' | b'_' => self.name.write_char(b as char)?,
                _ => write!(self.name, "%{b:02X}")?,
            }
        }
        let mut other = Bits::new();
        other.text(PAGE);
        other.text(self.name.str());
        let room = other.digits_left().saturating_sub(DIGITS - 2 * HISTORY) / 2;

        let mut put = |width: usize, value: Option<u32>| {
            let none = 10u32.pow(width as u32) - 1;
            write!(self.digits, "{:0width$}", value.map_or(none, |v| v.min(none - 1)))
        };
        let v = mind.view(s);
        let warm = |t: i32| (t + 40).max(0) as u32;
        put(1, Some(1))?;
        put(3, v.moisture.map(u32::from))?;
        put(3, Some(s.dry as u32))?;
        put(3, Some(s.wet as u32))?;
        put(3, v.air.map(|t| warm(t as i32)))?;
        put(3, mind.soil_temperature().map(|t| warm(t as i32)))?;
        put(3, v.humidity.map(u32::from))?;
        put(7, mind.daily_light())?;
        put(4, mind.battery().map(u32::from))?;
        put(4, mind.since_watered().map(|t| t / HOUR))?;
        put(4, mind.hours_left(s).map(|h| h as u32))?;
        put(3, mind.since_turned().map(|t| t / DAY))?;
        put(1, Some(match v.sun {
            Sun::Unknown => 0,
            Sun::Low => 1,
            Sun::Fine => 2,
            Sun::High => 3,
        }))?;
        put(2, Some(number(v.message)))?;
        let (past, age) = mind.past();
        put(1, Some(age / HOUR))?;
        for &m in &past[past.len().saturating_sub(room)..] {
            put(2, Some(m as u32).filter(|&m| m < 99))?;
        }
        Ok(())
    }

    pub fn code(&self) -> Option<Code> {
        let mut bits = Bits::new();
        bits.text(PAGE);
        bits.digits(self.digits.str());
        bits.text(self.name.str());
        Code::of(bits)
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{PAGE}{}{}", self.digits.str(), self.name.str())
    }
}
