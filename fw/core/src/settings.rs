// SPDX-License-Identifier: Apache-2.0
//! What can be set for a plant. Each setting has a name and a value written as text, which is how it is set over USB
//! and how it is stored.

use core::fmt::{self, Write};

pub const NAME_MAX: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    name: [u8; NAME_MAX],
    name_len: u8,
    /// Seconds between measurements
    pub interval: u32,
    /// Millivolts at the soil input in dry soil and in soaked soil; 0 = not calibrated. Wet soil gives less
    pub cal_dry: u16,
    pub cal_wet: u16,
    /// Water below this, %
    pub dry: u8,
    /// Too wet above this for two days, %
    pub wet: u8,
    /// Daily light, in thousands of lux hours
    pub light_min: u16,
    pub light_max: u16,
    /// Soil temperature the plant stands, °C
    pub cold: i8,
    pub hot: i8,
    /// Days between turnings of the pot; 0 = no reminder
    pub turn: u8,
    /// Change of the magnetic field that counts as a turning, milligauss
    pub turn_field: u16,
    /// 1: may beep
    pub sound: u8,
    /// Seconds between flashes when help is wanted; 0 = no light
    pub beacon: u16,
    /// Below this it is dark, and the device is silent and unlit, lux
    pub dark: u16,
    /// Millivolts of the battery at which new cells are wanted
    pub battery: u16,
}

impl Default for Settings {
    fn default() -> Self {
        let mut s = Settings {
            name: [0; NAME_MAX],
            name_len: 0,
            interval: 3600,
            cal_dry: 0,
            cal_wet: 0,
            dry: 25,
            wet: 85,
            light_min: 5,
            light_max: 200,
            cold: 12,
            hot: 32,
            turn: 14,
            turn_field: 100,
            sound: 1,
            beacon: 30,
            dark: 10,
            battery: 3450,
        };
        s.set_name("My plant");
        s
    }
}

/// Every setting's name and what it is, in the order they are listed.
pub const KEYS: [(&str, &str); 16] = [
    ("name", "the plant's name on the display"),
    ("interval", "seconds between measurements, 60 to 86400"),
    ("cal_dry", "mV in dry soil, 0 = not calibrated"),
    ("cal_wet", "mV in soaked soil, 0 = not calibrated"),
    ("dry", "% below which it asks for water"),
    ("wet", "% above which the soil is too wet"),
    ("light_min", "daily light it needs, thousands of lux hours"),
    ("light_max", "daily light it stands, thousands of lux hours"),
    ("cold", "lowest soil temperature, C"),
    ("hot", "highest soil temperature, C"),
    ("turn", "days between turnings of the pot, 0 = no reminder"),
    ("turn_field", "field change that is a turning, mG"),
    ("sound", "1 = may beep, 0 = silent"),
    ("beacon", "seconds between flashes when it wants help, 0 = no light"),
    ("dark", "lux below which it is silent and unlit"),
    ("battery", "mV below which it asks for new cells"),
];

impl Settings {
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len as usize]).unwrap_or("")
    }

    /// Cuts a name that is too long at a whole letter.
    pub fn set_name(&mut self, name: &str) {
        let mut n = name.len().min(NAME_MAX);
        while !name.is_char_boundary(n) {
            n -= 1;
        }
        self.name[..n].copy_from_slice(&name.as_bytes()[..n]);
        self.name_len = n as u8;
    }

    /// Sets one by its name. An error says what is wrong, and nothing has changed.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        let mut new = *self;
        new.put(key, value)?;
        new.check()?;
        *self = new;
        Ok(())
    }

    /// Reads what [`Settings::write`] wrote. Lines it does not know, from another version of the firmware, are left
    /// out; None if what is left makes no sense together.
    pub fn read(text: &str) -> Option<Self> {
        let mut s = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let _ = s.put(key, value);
        }
        s.check().is_ok().then_some(s)
    }

    /// All of them, a line each: `dry=25`.
    pub fn write(&self, to: &mut impl Write) -> fmt::Result {
        for (key, _) in KEYS {
            write!(to, "{key}=")?;
            self.get(key, to)?;
            to.write_str("\n")?;
        }
        Ok(())
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.beacon != 0 && self.beacon < 5 {
            return Err("5 seconds at least, or 0");
        }
        if self.dry >= self.wet || self.cold >= self.hot || self.light_min >= self.light_max {
            return Err("the lower limit would not be below the upper one");
        }
        Ok(())
    }

    fn put(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        fn number<T: TryFrom<i32>>(v: &str, low: i32, high: i32) -> Result<T, &'static str> {
            let n: i32 = v.trim().parse().map_err(|_| "a whole number is wanted")?;
            if n < low || n > high {
                return Err("out of range");
            }
            T::try_from(n).map_err(|_| "out of range")
        }
        let new = self;
        match key {
            "name" if !value.trim().is_empty() => new.set_name(value.trim()),
            "name" => return Err("a name is wanted"),
            "interval" => new.interval = number(value, 60, 86_400)?,
            "cal_dry" => new.cal_dry = number(value, 0, 3300)?,
            "cal_wet" => new.cal_wet = number(value, 0, 3300)?,
            "dry" => new.dry = number(value, 0, 100)?,
            "wet" => new.wet = number(value, 0, 100)?,
            "light_min" => new.light_min = number(value, 0, 2000)?,
            "light_max" => new.light_max = number(value, 0, 2000)?,
            "cold" => new.cold = number(value, -40, 60)?,
            "hot" => new.hot = number(value, -40, 60)?,
            "turn" => new.turn = number(value, 0, 250)?,
            "turn_field" => new.turn_field = number(value, 10, 2000)?,
            "sound" => new.sound = number(value, 0, 1)?,
            "beacon" => new.beacon = number(value, 0, 3600)?,
            "dark" => new.dark = number(value, 0, 10_000)?,
            "battery" => new.battery = number(value, 0, 5500)?,
            _ => return Err("no such setting"),
        }
        Ok(())
    }

    /// Writes one setting's value; false if there is none of the name.
    pub fn get(&self, key: &str, to: &mut impl Write) -> Result<bool, fmt::Error> {
        let n = match key {
            "name" => {
                to.write_str(self.name())?;
                return Ok(true);
            }
            "interval" => self.interval as i32,
            "cal_dry" => self.cal_dry.into(),
            "cal_wet" => self.cal_wet.into(),
            "dry" => self.dry.into(),
            "wet" => self.wet.into(),
            "light_min" => self.light_min.into(),
            "light_max" => self.light_max.into(),
            "cold" => self.cold.into(),
            "hot" => self.hot.into(),
            "turn" => self.turn.into(),
            "turn_field" => self.turn_field.into(),
            "sound" => self.sound.into(),
            "beacon" => self.beacon.into(),
            "dark" => self.dark.into(),
            "battery" => self.battery.into(),
            _ => return Ok(false),
        };
        write!(to, "{n}")?;
        Ok(true)
    }

    /// Soil moisture between the two calibration points, 0 to 100 %. None before both are known.
    ///
    /// The scale is this pot's own: 0 is the soil that was called dry and 100 the soil that was called soaked. A
    /// straight line between them is an assumption until the electrode has been measured in soil.
    pub fn moisture(&self, mv: u16) -> Option<f32> {
        if !self.calibrated() {
            return None;
        }
        let (dry, wet) = (self.cal_dry as f32, self.cal_wet as f32);
        Some(((dry - mv as f32) / (dry - wet) * 100.0).clamp(0.0, 100.0))
    }

    /// Two points far enough apart, the dry one higher.
    pub fn calibrated(&self) -> bool {
        self.cal_wet > 0 && self.cal_dry >= self.cal_wet + 20
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;

    #[test]
    fn every_key_reads_back_what_it_was_set_to() {
        let mut s = Settings::default();
        for (key, _) in KEYS {
            let mut v = String::new();
            assert!(s.get(key, &mut v).unwrap(), "{key}");
            assert_eq!(s.set(key, &v), Ok(()), "{key}={v}");
        }
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        let mut s = Settings::default();
        for (k, v) in [("dry", "90"), ("dry", "x"), ("dry", "101"), ("interval", "5"), ("beacon", "2"), ("name", " "), ("no", "1")] {
            assert!(s.set(k, v).is_err(), "{k}={v}");
        }
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn what_was_written_is_read_whatever_the_order_of_the_limits() {
        let mut s = Settings::default();
        // both above the default of the other
        for (k, v) in [("wet", "95"), ("dry", "90"), ("name", "Äiti = yrtti"), ("cold", "-5")] {
            s.set(k, v).unwrap();
        }
        let mut text = String::new();
        s.write(&mut text).unwrap();
        assert!(text.len() < 400, "{}", text.len());
        assert_eq!(Settings::read(&text), Some(s));
        text.push_str("later=1\ndry=nonsense\n");
        assert_eq!(Settings::read(&text), Some(s));
        assert_eq!(Settings::read("dry=99"), None);
        assert_eq!(Settings::read(""), Some(Settings::default()));
    }

    #[test]
    fn a_long_name_is_cut_at_a_letter() {
        let mut s = Settings::default();
        s.set("name", "Äiti-yrtti ikkunan ääressä").unwrap();
        assert!(s.name().len() <= NAME_MAX && "Äiti-yrtti ikkunan ääressä".starts_with(s.name()));
    }

    #[test]
    fn moisture_needs_both_points() {
        let mut s = Settings::default();
        assert_eq!(s.moisture(1000), None);
        s.set("cal_dry", "2000").unwrap();
        assert_eq!(s.moisture(1000), None);
        s.set("cal_wet", "1000").unwrap();
        assert_eq!(s.moisture(1500), Some(50.0));
        assert_eq!(s.moisture(2500), Some(0.0));
        assert_eq!(s.moisture(10), Some(100.0));
    }
}
