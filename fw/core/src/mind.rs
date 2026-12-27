// SPDX-License-Identifier: Apache-2.0
//! What is remembered between measurements, and what follows from it.
//!
//! The device sleeps with everything off but a few hundred bytes of memory: that is [`Mind`]. It wakes, says how long
//! it slept ([`Mind::slept`]), measures, tells the reading ([`Mind::measured`]) and is told what to show
//! ([`Mind::view`]), whether to flash or beep ([`Mind::call`]) and when to wake next ([`Mind::next`]).
//!
//! There is no clock on the board and none is asked for: "daily" is the last 24 hours, and night is when it is dark.

use crate::settings::Settings;

pub const HOUR: u32 = 3600;
pub const DAY: u32 = 24 * HOUR;
/// Hours of soil moisture kept since the last watering
const SOIL: usize = 96;
/// After watering the soil drains and evens out: these hours say nothing of how fast the plant drinks
const SETTLING: u32 = 6;
/// Fewer hours than this give no forecast
const ENOUGH: usize = 12;
/// The button silences the call for water this long: the water needs time to reach the electrode
const PATIENCE: u32 = 6 * HOUR;
/// Between beeps
const BEEP_EVERY: u32 = 6 * HOUR;
const NEVER: u32 = u32::MAX;
/// The longer look back, for the page a telephone opens: moisture this often, over waterings too
pub const STEP: u32 = 4 * HOUR;
pub const HISTORY: usize = 72;
/// Waterings whose drying is remembered, and how many of them have to be known before a pot is said to dry fast
const DRIED: usize = 6;
const USUAL: u32 = 3;

/// One measurement. A sensor that did not answer is None.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    /// Soil input, mV
    pub soil_mv: Option<u16>,
    /// °C
    pub soil: Option<f32>,
    pub air: Option<f32>,
    /// %
    pub humidity: Option<f32>,
    pub lux: Option<f32>,
    /// mG
    pub field: Option<[i16; 3]>,
    /// The cells together, mV; None on USB with no cells in
    pub battery_mv: Option<u16>,
}

/// The line in the middle of the display: the one thing to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    WaterNow,
    NewBatteries,
    Thanks,
    NoSoilSensor,
    Calibrate,
    TooCold,
    TooHot,
    TooWet,
    WaterToday,
    WaterTomorrow,
    WaterIn(u8),
    SoilFine,
}

/// The line at the foot: what can wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    NewBatteries,
    TurnPot,
    MoreLight,
    LessLight,
    /// The soil dries much faster than it used to: the roots may have filled the pot
    DriesFast,
    /// Days ago
    Watered(u16),
    /// No watering seen yet
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sun {
    /// Less than a day measured
    Unknown,
    Low,
    Fine,
    High,
}

/// All the display shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub message: Message,
    pub note: Note,
    pub thirsty: bool,
    /// %
    pub moisture: Option<u8>,
    pub dry: u8,
    pub wet: u8,
    /// °C
    pub air: Option<i8>,
    pub humidity: Option<u8>,
    pub sun: Sun,
    /// 0 to 3 bars; None on USB
    pub battery: Option<u8>,
}

/// What to do now to be noticed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Call {
    pub flash: bool,
    pub beep: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// Read everything
    Measure,
    /// Look at the light only, and flash if it is not dark
    Beacon,
}

/// Everything remembered over sleep. Times are seconds since the cells were put in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mind {
    now: u32,
    measured_at: u32,
    /// Hourly moisture since the last watering, tenths of %, oldest first
    soil: [u16; SOIL],
    soil_n: u16,
    soil_at: u32,
    /// Moisture every STEP, %, oldest first; 99 = not known
    past: [u8; HISTORY],
    past_n: u8,
    past_at: u32,
    /// How fast the soil dries now, tenths of % a day, and how fast it did before each of the last waterings; 0 = not
    /// known
    drying: u16,
    dried: [u16; DRIED],
    /// Tenths of %, NEVER as u16 = unknown
    moisture: u16,
    watered_at: u32,
    pressed_at: u32,
    thirsty: u8,
    weary: u8,
    /// The light of the last 24 full hours, average lux of each
    light: [u16; 24],
    light_n: u8,
    light_at: u32,
    /// Lux seconds of the hour that is running
    light_sum: u32,
    lux: u16,
    dark: u8,
    /// The field when the pot was last turned, and as last measured
    turned: [i16; 3],
    field: [i16; 3],
    turned_at: u32,
    beeped_at: u32,
    soil_t: i16,
    battery: u16,
    shown_moisture: i16,
    shown_air: i16,
    shown_humidity: i16,
    /// Of the picture on the display
    picture: u32,
    pictured_at: u32,
}

const NO16: u16 = u16::MAX;
const NOI16: i16 = i16::MIN;

impl Default for Mind {
    fn default() -> Self {
        Self::new()
    }
}

/// The nearest whole number, kept as it was while the value stays about there: a display that flickers between 34 and
/// 35 costs a refresh each time.
fn settle(shown: &mut i16, value: Option<f32>, slack: f32) {
    *shown = match value {
        None => NOI16,
        Some(v) if *shown != NOI16 && (v - *shown as f32).abs() <= slack => *shown,
        Some(v) => (v + if v < 0.0 { -0.5 } else { 0.5 }) as i16,
    };
}

impl Mind {
    pub const fn new() -> Self {
        Mind {
            now: 0,
            measured_at: NEVER,
            soil: [0; SOIL],
            soil_n: 0,
            soil_at: 0,
            past: [99; HISTORY],
            past_n: 0,
            past_at: 0,
            drying: 0,
            dried: [0; DRIED],
            moisture: NO16,
            watered_at: NEVER,
            pressed_at: NEVER,
            thirsty: 0,
            weary: 0,
            light: [0; 24],
            light_n: 0,
            light_at: 0,
            light_sum: 0,
            lux: 0,
            dark: 1,
            turned: [NOI16; 3],
            field: [NOI16; 3],
            turned_at: 0,
            beeped_at: NEVER,
            soil_t: NOI16,
            battery: NO16,
            shown_moisture: NOI16,
            shown_air: NOI16,
            shown_humidity: NOI16,
            picture: 0,
            pictured_at: NEVER,
        }
    }

    pub fn now(&self) -> u32 {
        self.now
    }

    /// Time went by, asleep or awake.
    pub fn slept(&mut self, seconds: u32) {
        self.now = self.now.saturating_add(seconds).min(NEVER - 1);
    }

    fn since(&self, then: u32) -> Option<u32> {
        (then != NEVER).then(|| self.now.saturating_sub(then))
    }

    /// The button: the plant has been watered.
    pub fn watered(&mut self) {
        self.pressed_at = self.now;
        self.water_came();
    }

    fn water_came(&mut self) {
        self.watered_at = self.now;
        self.soil_n = 0;
        self.soil_at = self.now;
        if self.drying != 0 {
            self.dried.rotate_left(1);
            self.dried[DRIED - 1] = self.drying;
            self.drying = 0;
        }
    }

    /// The calibration was changed: what was measured by the old one is of no use.
    pub fn calibrated(&mut self) {
        self.soil_n = 0;
        self.past_n = 0;
        self.drying = 0;
        self.dried = [0; DRIED];
        self.moisture = NO16;
        self.thirsty = 0;
    }

    /// The light alone, between measurements.
    pub fn saw(&mut self, lux: Option<f32>, s: &Settings) {
        // a light sensor that does not answer: better silent than beeping at night
        self.lux = lux.unwrap_or(0.0) as u16;
        self.dark = (self.lux < s.dark || lux.is_none()) as u8;
    }

    /// Takes in a measurement made now.
    pub fn measured(&mut self, r: &Reading, s: &Settings) {
        let dt = self.since(self.measured_at).unwrap_or(0);
        self.measured_at = self.now;

        self.take_light(r.lux, dt);
        self.saw(r.lux, s);
        self.take_moisture(r.soil_mv.and_then(|mv| s.moisture(mv)), s);
        self.remember();
        if let Some(v) = self.per_hour(s) {
            self.drying = (v * 240.0 + 0.5) as u16;
        }

        if let Some(f) = r.field {
            let apart = |a: &[i16; 3], b: &[i16; 3]| -> i32 {
                a.iter().zip(b).map(|(&a, &b)| (a as i32 - b as i32).pow(2).min(1 << 28)).sum()
            };
            let far = (s.turn_field as i32).pow(2);
            if self.turned[0] == NOI16 {
                self.turned = f;
                self.turned_at = self.now;
            } else if apart(&f, &self.turned) >= far && apart(&f, &self.field) < far / 4 {
                // elsewhere twice in a row: turned, and not a hand with keys in it passing by. The cells' own
                // magnetism is in both and drops out
                self.turned = f;
                self.turned_at = self.now;
            }
            self.field = f;
        }

        self.battery = r.battery_mv.unwrap_or(NO16);
        self.weary = match r.battery_mv {
            None => 0,
            Some(mv) if mv < s.battery => 1,
            Some(mv) if mv >= s.battery.saturating_add(150) => 0,
            _ => self.weary,
        };
        self.soil_t = r.soil.map_or(NOI16, |t| (t * 10.0) as i16);
        settle(&mut self.shown_moisture, (self.moisture != NO16).then_some(self.moisture as f32 / 10.0), 0.8);
        settle(&mut self.shown_air, r.air.or(r.soil), 0.7);
        settle(&mut self.shown_humidity, r.humidity, 2.0);
    }

    fn take_light(&mut self, lux: Option<f32>, dt: u32) {
        // this reading stands for the time since the last one
        self.light_sum = self.light_sum.saturating_add((lux.unwrap_or(0.0) as u32).saturating_mul(dt));
        let gone = self.now - self.light_at;
        if gone < HOUR {
            return;
        }
        let average = (self.light_sum / gone).min(NO16 as u32) as u16;
        for _ in 0..(gone / HOUR).min(24) {
            self.light.rotate_left(1);
            self.light[23] = average;
            self.light_n = (self.light_n + 1).min(24);
        }
        self.light_sum = 0;
        self.light_at = self.now;
    }

    fn take_moisture(&mut self, moisture: Option<f32>, s: &Settings) {
        let Some(m) = moisture else {
            self.moisture = NO16;
            self.thirsty = 0;
            return;
        };
        let m = (m * 10.0) as u16;
        // wetter by 8 points than any of the last three hours: water has come, whether or not somebody pressed
        let n = self.soil_n as usize;
        if let Some(&low) = self.soil[n.saturating_sub(3)..n].iter().min() {
            if m >= low + 80 {
                self.water_came();
            }
        }
        if self.soil_n == 0 || self.now - self.soil_at >= HOUR - 60 {
            if self.soil_n as usize == SOIL {
                self.soil.rotate_left(1);
                self.soil_n -= 1;
            }
            self.soil[self.soil_n as usize] = m;
            self.soil_n += 1;
            self.soil_at = self.now;
        }
        self.moisture = m;
        let dry = s.dry as u16 * 10;
        if m < dry {
            self.thirsty = 1;
        } else if m >= dry + 50 {
            self.thirsty = 0;
        }
    }

    fn remember(&mut self) {
        // a minute early is on time: the sleep's clock is not exact
        let steps = if self.past_n == 0 { 1 } else { (self.now - self.past_at + 60) / STEP };
        for i in 0..steps.min(HISTORY as u32) {
            if self.past_n as usize == HISTORY {
                self.past.rotate_left(1);
                self.past_n -= 1;
            }
            // steps slept over are not known
            let now = i + 1 == steps.min(HISTORY as u32) && self.moisture != NO16;
            self.past[self.past_n as usize] = if now { ((self.moisture + 5) / 10).min(98) as u8 } else { 99 };
            self.past_n += 1;
        }
        if steps > 0 {
            self.past_at = self.now;
        }
    }

    /// Moisture every [`STEP`], oldest first, 99 = not known, and the seconds since the last of them.
    pub fn past(&self) -> (&[u8], u32) {
        (&self.past[..self.past_n as usize], self.now.saturating_sub(self.past_at))
    }

    /// °C
    pub fn soil_temperature(&self) -> Option<i16> {
        (self.soil_t != NOI16).then_some(self.soil_t / 10)
    }

    /// mV
    pub fn battery(&self) -> Option<u16> {
        (self.battery != NO16).then_some(self.battery)
    }

    /// Seconds
    pub fn since_watered(&self) -> Option<u32> {
        self.since(self.watered_at)
    }

    /// Seconds
    pub fn since_turned(&self) -> Option<u32> {
        (self.turned[0] != NOI16).then(|| self.now.saturating_sub(self.turned_at))
    }

    /// % the soil loses in an hour, from the straight line that fits the hours since watering best. None: too few
    /// hours, or the soil is not drying.
    fn per_hour(&self, s: &Settings) -> Option<f32> {
        let mut kept = &self.soil[..self.soil_n as usize];
        let since = self.since(self.watered_at).unwrap_or(NEVER) / HOUR;
        // the hours right after watering are the first of those kept, if they have not dropped out yet
        if (since as usize) < SOIL {
            kept = kept.get(SETTLING as usize..)?;
        }
        if kept.len() < ENOUGH {
            return None;
        }
        // hours at the measuring interval, if that is longer than an hour
        let step = (s.interval as f32 / HOUR as f32).max(1.0);
        let n = kept.len() as f32;
        let mean_x = (n - 1.0) / 2.0;
        let mean_y = kept.iter().map(|&v| v as f32).sum::<f32>() / n;
        let (mut xy, mut xx) = (0.0, 0.0);
        for (i, &v) in kept.iter().enumerate() {
            let x = i as f32 - mean_x;
            xy += x * (v as f32 - mean_y);
            xx += x * x;
        }
        let per_hour = xy / xx / step / 10.0;
        (per_hour <= -0.02).then_some(-per_hour)
    }

    /// Hours until the soil is as dry as the plant stands, if it goes on drying as it does.
    pub fn hours_left(&self, s: &Settings) -> Option<f32> {
        if self.moisture == NO16 {
            return None;
        }
        Some(((self.moisture as f32 / 10.0 - s.dry as f32) / self.per_hour(s)?).max(0.0))
    }

    /// How fast the soil dries since the last watering, and how fast it usually did before; % a day.
    pub fn drying(&self) -> (Option<f32>, Option<f32>) {
        let known = self.dried.iter().filter(|&&v| v != 0);
        let n = known.clone().count() as u32;
        let usual = known.map(|&v| v as u32).sum::<u32>() as f32 / 10.0 / n.max(1) as f32;
        ((self.drying != 0).then_some(self.drying as f32 / 10.0), (n >= USUAL).then_some(usual))
    }

    /// Light of the last 24 hours, lux hours; None before that many have passed.
    pub fn daily_light(&self) -> Option<u32> {
        (self.light_n == 24).then(|| self.light.iter().map(|&v| v as u32).sum())
    }

    /// Does somebody have to come?
    pub fn wants_help(&self) -> bool {
        let answered = self.since(self.pressed_at).is_some_and(|t| t < PATIENCE);
        (self.thirsty != 0 && !answered) || self.weary != 0
    }

    pub fn view(&self, s: &Settings) -> View {
        let answered = self.since(self.pressed_at).is_some_and(|t| t < PATIENCE);
        let thirsty = self.thirsty != 0 && !answered;
        let soaked = self.moisture != NO16
            && self.moisture > s.wet as u16 * 10
            && self.since(self.watered_at).is_none_or(|t| t > 2 * DAY);
        let below = |t: i8| self.soil_t != NOI16 && self.soil_t < t as i16 * 10;
        let above = |t: i8| self.soil_t != NOI16 && self.soil_t > t as i16 * 10;
        let message = if thirsty {
            Message::WaterNow
        } else if self.weary != 0 {
            Message::NewBatteries
        } else if self.since(self.pressed_at).is_some_and(|t| t < HOUR) {
            Message::Thanks
        } else if !s.calibrated() {
            Message::Calibrate
        } else if self.moisture == NO16 {
            Message::NoSoilSensor
        } else if below(s.cold) {
            Message::TooCold
        } else if above(s.hot) {
            Message::TooHot
        } else if soaked {
            Message::TooWet
        } else {
            match self.hours_left(s) {
                Some(h) if h < 12.0 => Message::WaterToday,
                Some(h) if h < 36.0 => Message::WaterTomorrow,
                Some(h) if h < 14.5 * 24.0 => Message::WaterIn((h / 24.0 + 0.5) as u8),
                _ => Message::SoilFine,
            }
        };
        let sun = match self.daily_light() {
            None => Sun::Unknown,
            Some(l) if l < s.light_min as u32 * 1000 => Sun::Low,
            Some(l) if l > s.light_max as u32 * 1000 => Sun::High,
            Some(_) => Sun::Fine,
        };
        let turn_due = s.turn > 0 && self.turned[0] != NOI16 && self.now - self.turned_at >= s.turn as u32 * DAY;
        let note = if self.weary != 0 && message != Message::NewBatteries {
            Note::NewBatteries
        } else if turn_due {
            Note::TurnPot
        } else if matches!(self.drying(), (Some(now), Some(usual)) if now > 1.5 * usual) {
            Note::DriesFast
        } else if sun == Sun::Low {
            Note::MoreLight
        } else if sun == Sun::High {
            Note::LessLight
        } else {
            self.since(self.watered_at).map_or(Note::None, |t| Note::Watered((t / DAY) as u16))
        };
        let small = |v: i16| (v != NOI16).then_some(v);
        View {
            message,
            note,
            thirsty,
            moisture: small(self.shown_moisture).map(|v| v as u8),
            dry: s.dry,
            wet: s.wet,
            air: small(self.shown_air).map(|v| v.clamp(-99, 99) as i8),
            humidity: small(self.shown_humidity).map(|v| v as u8),
            sun,
            battery: (self.battery != NO16).then(|| match self.battery.saturating_sub(s.battery) {
                450.. => 3,
                250.. => 2,
                100.. => 1,
                _ => 0,
            }),
        }
    }

    /// Flash or beep now? Nothing in the dark. A beep is remembered as given.
    pub fn call(&mut self, s: &Settings) -> Call {
        if !self.wants_help() {
            // the next time it wants something it says so at once
            self.beeped_at = NEVER;
            return Call::default();
        }
        if self.dark != 0 {
            return Call::default();
        }
        let beep = s.sound != 0 && self.since(self.beeped_at).is_none_or(|t| t >= BEEP_EVERY);
        if beep {
            self.beeped_at = self.now;
        }
        Call { flash: s.beacon > 0, beep }
    }

    /// Is a measurement due? The device asks when it wakes.
    pub fn due(&self, s: &Settings) -> Wake {
        match self.since(self.measured_at) {
            Some(t) if t < s.interval => Wake::Beacon,
            _ => Wake::Measure,
        }
    }

    /// Seconds to sleep.
    pub fn next(&self, s: &Settings) -> u32 {
        let measure = s.interval.saturating_sub(self.since(self.measured_at).unwrap_or(NEVER));
        if self.wants_help() && s.beacon > 0 {
            // in the dark only a look now and then whether somebody has put the light on
            measure.min(if self.dark != 0 { 600 } else { s.beacon as u32 }).max(1)
        } else {
            measure.max(1)
        }
    }

    /// Is this picture worth a refresh? Yes when it differs from the one on the display, and once a day, as the
    /// makers of e-paper ask. Call [`Mind::pictured`] when it has been shown.
    pub fn stale(&self, picture: u32) -> bool {
        self.picture != picture || self.since(self.pictured_at).is_none_or(|t| t >= DAY)
    }

    pub fn pictured(&mut self, picture: u32) {
        self.picture = picture;
        self.pictured_at = self.now;
    }

    /// Goes through every field in the same order, writing or reading.
    fn each(&mut self, io: &mut impl Io) {
        let m = self;
        for v in [
            &mut m.now, &mut m.measured_at, &mut m.soil_at, &mut m.watered_at, &mut m.pressed_at, &mut m.light_at,
            &mut m.light_sum, &mut m.turned_at, &mut m.beeped_at, &mut m.picture, &mut m.pictured_at, &mut m.past_at,
        ] {
            let mut b = v.to_le_bytes();
            io.go(&mut b);
            *v = u32::from_le_bytes(b);
        }
        let words = [&mut m.soil_n, &mut m.moisture, &mut m.lux, &mut m.battery, &mut m.drying];
        for v in words.into_iter().chain(&mut m.soil).chain(&mut m.light).chain(&mut m.dried) {
            let mut b = v.to_le_bytes();
            io.go(&mut b);
            *v = u16::from_le_bytes(b);
        }
        let signed = [&mut m.soil_t, &mut m.shown_moisture, &mut m.shown_air, &mut m.shown_humidity];
        for v in signed.into_iter().chain(&mut m.turned).chain(&mut m.field) {
            let mut b = v.to_le_bytes();
            io.go(&mut b);
            *v = i16::from_le_bytes(b);
        }
        for v in [&mut m.thirsty, &mut m.weary, &mut m.light_n, &mut m.dark, &mut m.past_n] {
            io.go(core::slice::from_mut(v));
        }
        io.go(&mut m.past);
    }

    /// Bytes [`Mind::save`] takes.
    pub const SIZE: usize = 12 * 4 + (5 + SOIL + 24 + DRIED) * 2 + (4 + 6) * 2 + 5 + HISTORY + 4;

    /// As bytes with a checksum, for the memory that stays on in sleep.
    pub fn save(&self) -> [u8; Self::SIZE] {
        let mut out = [0; Self::SIZE];
        let mut w = Writer(&mut out, 0);
        let mut copy = *self;
        copy.each(&mut w);
        let end = w.1;
        let sum = hash(&out[..end]);
        out[end..end + 4].copy_from_slice(&sum.to_le_bytes());
        out
    }

    /// None when the bytes are not what [`Mind::save`] gave: the cells were out, or the firmware is another.
    pub fn load(from: &[u8; Self::SIZE]) -> Option<Self> {
        let (data, sum) = from.split_at(Self::SIZE - 4);
        if hash(data).to_le_bytes() != sum {
            return None;
        }
        let mut m = Mind::new();
        m.each(&mut Reader(data));
        (m.soil_n as usize <= SOIL && m.light_n <= 24 && m.past_n as usize <= HISTORY).then_some(m)
    }
}

trait Io {
    fn go(&mut self, bytes: &mut [u8]);
}
struct Writer<'a>(&'a mut [u8], usize);
impl Io for Writer<'_> {
    fn go(&mut self, b: &mut [u8]) {
        self.0[self.1..self.1 + b.len()].copy_from_slice(b);
        self.1 += b.len();
    }
}
struct Reader<'a>(&'a [u8]);
impl Io for Reader<'_> {
    fn go(&mut self, b: &mut [u8]) {
        let (now, rest) = self.0.split_at(b.len());
        b.copy_from_slice(now);
        self.0 = rest;
    }
}

/// FNV-1a, begun from this layout's own number, so that zeros are no valid memory.
pub fn hash(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5 ^ 2, |h, &b| (h ^ b as u32).wrapping_mul(16_777_619))
}
