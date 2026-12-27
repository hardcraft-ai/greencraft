// SPDX-License-Identifier: Apache-2.0
//! A pot lives through weeks: the loop is the device's, the pot is made up.
use greencraft_core::mind::{Message, Mind, Note, Reading, Sun, View, Wake, DAY, HOUR};
use greencraft_core::settings::Settings;

struct Pot {
    mind: Mind,
    set: Settings,
    /// %, and what it loses in an hour
    soil: f32,
    thirst: f32,
    day_lux: f32,
    field: [i16; 3],
    battery: u16,
    beeps: Vec<u32>,
    flashes: Vec<u32>,
    pictures: u32,
    seed: u32,
}

impl Pot {
    fn new(thirst: f32) -> Self {
        let mut set = Settings::default();
        set.set("cal_dry", "2000").unwrap();
        set.set("cal_wet", "1000").unwrap();
        Pot { mind: Mind::new(), set, soil: 70.0, thirst, day_lux: 1500.0, field: [150, 20, -400], battery: 4500,
            beeps: vec![], flashes: vec![], pictures: 0, seed: 1 }
    }
    fn noise(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.seed >> 16) as f32 % 100.0 / 100.0 - 0.5
    }
    /// The first eight hours are night, then sixteen of day
    fn lux(&self) -> f32 {
        if self.mind.now() % DAY < 8 * HOUR { 0.0 } else { self.day_lux }
    }
    fn wake(&mut self) {
        // what is remembered goes through the sleeping memory every time
        self.mind = Mind::load(&self.mind.save()).unwrap();
        match self.mind.due(&self.set) {
            Wake::Measure => {
                let m = self.soil + self.noise();
                let r = Reading {
                    soil_mv: Some((2000.0 - 10.0 * m) as u16), soil: Some(20.0), air: Some(21.0 + self.noise()),
                    humidity: Some(45.0 + self.noise()), lux: Some(self.lux()), field: Some(self.field),
                    battery_mv: Some(self.battery),
                };
                self.mind.measured(&r, &self.set);
                let hash = greencraft_core::screen::draw(self.set.name(), &self.view()).hash();
                if self.mind.stale(hash) {
                    self.mind.pictured(hash);
                    self.pictures += 1;
                }
            }
            Wake::Beacon => self.mind.saw(Some(self.lux()), &self.set),
        }
        let call = self.mind.call(&self.set);
        if call.beep {
            self.beeps.push(self.mind.now());
        }
        if call.flash {
            self.flashes.push(self.mind.now());
        }
    }
    fn live(&mut self, seconds: u32) {
        let end = self.mind.now() + seconds;
        while self.mind.now() < end {
            self.wake();
            let s = self.mind.next(&self.set);
            assert!(s >= 1 && s <= self.set.interval);
            self.mind.slept(s);
            self.soil = (self.soil - self.thirst * s as f32 / HOUR as f32).max(0.0);
        }
    }
    fn view(&self) -> View {
        self.mind.view(&self.set)
    }
}

#[test]
fn tells_the_day_to_water_and_is_right() {
    // from 70 % at 0.25 an hour: 25 % after 180 hours
    let mut p = Pot::new(0.25);
    p.live(60 * HOUR);
    assert_eq!(p.view().message, Message::WaterIn(5));
    p.live(84 * HOUR);
    assert!(matches!(p.view().message, Message::WaterTomorrow | Message::WaterIn(2)), "{:?}", p.view());
    p.live(20 * HOUR);
    assert!(matches!(p.view().message, Message::WaterTomorrow | Message::WaterToday), "{:?}", p.view());
    assert!(p.beeps.is_empty() && p.flashes.is_empty());
    p.live(24 * HOUR);
    assert_eq!(p.view().message, Message::WaterNow);
    assert!(!p.beeps.is_empty() && !p.flashes.is_empty());
}

#[test]
fn calls_by_day_only_and_not_too_often() {
    let mut p = Pot::new(0.0);
    p.soil = 15.0;
    p.live(3 * DAY);
    assert!(p.beeps.iter().chain(&p.flashes).all(|t| t % DAY >= 8 * HOUR));
    assert!(p.beeps.windows(2).all(|w| w[1] - w[0] >= 6 * HOUR));
    assert_eq!(p.beeps.len(), 9);
    // about one flash each half a minute of the 48 light hours
    assert!((5000..=5760).contains(&p.flashes.len()), "{}", p.flashes.len());
}

#[test]
fn the_button_quiets_it_and_water_ends_it() {
    let mut p = Pot::new(0.1);
    p.soil = 15.0;
    p.live(12 * HOUR);
    assert!(p.mind.wants_help());
    p.mind.watered();
    assert_eq!(p.view().message, Message::Thanks);
    assert!(!p.mind.wants_help());
    p.soil = 75.0;
    p.live(8 * HOUR);
    assert!(!p.mind.wants_help());
    assert_eq!(p.view().note, Note::Watered(0));
    assert_eq!(p.view().message, Message::SoilFine);
}

#[test]
fn the_button_without_water_does_not_fool_it() {
    let mut p = Pot::new(0.0);
    p.soil = 15.0;
    p.live(12 * HOUR);
    p.mind.watered();
    p.live(5 * HOUR);
    assert!(!p.mind.wants_help());
    p.live(2 * HOUR);
    assert_eq!(p.view().message, Message::WaterNow);
}

#[test]
fn notices_water_nobody_told_of() {
    let mut p = Pot::new(0.2);
    p.live(4 * DAY);
    assert_eq!(p.view().note, Note::None);
    p.soil = 80.0;
    p.live(DAY + 2 * HOUR);
    assert_eq!(p.view().note, Note::Watered(1));
}

#[test]
fn reminds_of_turning_until_turned() {
    let mut p = Pot::new(0.0);
    p.live(14 * DAY - 2 * HOUR);
    assert_ne!(p.view().note, Note::TurnPot);
    p.live(4 * HOUR);
    assert_eq!(p.view().note, Note::TurnPot);
    // once near something magnetic is no turning
    let was = p.field;
    p.field = [900, 0, 0];
    p.live(HOUR);
    p.field = was;
    p.live(2 * HOUR);
    assert_eq!(p.view().note, Note::TurnPot);
    // a quarter turn where the level part of the field is 150 mG
    p.field = [0, 170, -400];
    p.live(3 * HOUR);
    assert_ne!(p.view().note, Note::TurnPot);
}

#[test]
fn judges_the_light_of_a_day() {
    let mut p = Pot::new(0.0);
    p.live(20 * HOUR);
    assert_eq!(p.view().sun, Sun::Unknown);
    p.live(8 * HOUR);
    assert_eq!(p.view().sun, Sun::Fine);
    let day = p.mind.daily_light().unwrap() as f32;
    assert!((day - 24_000.0).abs() < 1600.0, "{day}");
    p.day_lux = 100.0;
    p.live(2 * DAY);
    assert_eq!((p.view().sun, p.view().note), (Sun::Low, Note::MoreLight));
}

#[test]
fn the_same_light_measured_oftener_is_the_same() {
    let mut p = Pot::new(0.0);
    p.set.set("interval", "900").unwrap();
    p.live(2 * DAY);
    let day = p.mind.daily_light().unwrap() as f32;
    assert!((day - 24_000.0).abs() < 1600.0, "{day}");
}

#[test]
fn asks_for_batteries_before_they_are_empty() {
    let mut p = Pot::new(0.0);
    p.live(DAY);
    assert_eq!(p.view().battery, Some(3));
    p.battery = 3400;
    p.live(HOUR * 2);
    assert_eq!((p.view().message, p.view().battery), (Message::NewBatteries, Some(0)));
    p.soil = 10.0;
    p.live(HOUR * 2);
    assert_eq!((p.view().message, p.view().note), (Message::WaterNow, Note::NewBatteries));
}

#[test]
fn a_quiet_day_costs_few_refreshes() {
    let mut p = Pot::new(0.0);
    p.live(10 * DAY);
    assert!(p.pictures <= 25, "{}", p.pictures);
}

#[test]
fn works_with_every_sensor_silent() {
    let (mut m, s) = (Mind::new(), Settings::default());
    for _ in 0..100 {
        m.measured(&Reading::default(), &s);
        assert_eq!(m.call(&s), Default::default());
        assert_eq!(m.view(&s).message, Message::Calibrate);
        m.slept(m.next(&s));
    }
}

#[test]
fn memory_that_was_off_is_not_believed() {
    let mut b = Mind::new().save();
    assert!(Mind::load(&b).is_some());
    b[7] ^= 4;
    assert!(Mind::load(&b).is_none());
    assert!(Mind::load(&[0; Mind::SIZE]).is_none());
    assert!(Mind::load(&[0xff; Mind::SIZE]).is_none());
}

#[test]
fn a_link_tells_the_past() {
    use greencraft_core::share::{Link, PAGE};
    let mut pot = Pot::new(0.25);
    pot.live(20 * DAY);
    // the longest name, and what a link makes of letters it does not have; every one costs some of the past
    for (name, written, points) in [
        ("Monstera", "Monstera", 72),
        ("My plant", "My%20plant", 72),
        ("Äiti 50%", "%C3%84iti%2050%25", 72),
        ("ääääääääääää", "%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4%C3%A4", 16),
    ] {
        pot.set.set("name", name).unwrap();
        let link = Link::of(&pot.mind, &pot.set);
        let text = link.to_string();
        let (digits, name) = text.strip_prefix(PAGE).unwrap().split_once('.').unwrap();
        assert_eq!(name, written);
        assert!(digits.starts_with('1'));
        let past: Vec<u8> = (45..digits.len()).step_by(2).map(|i| digits[i..][..2].parse().unwrap()).collect();
        assert!(past.len() >= points, "{name}: {}", past.len());
        assert!(past.iter().all(|&m| m < 99), "{past:?}");
        // the latest is what the display shows, or nearly
        assert!((*past.last().unwrap() as i32 - digits[1..4].parse::<i32>().unwrap()).abs() <= 3);
        assert!(link.code().is_some(), "{name}: every link has to fit");
    }
}

#[test]
fn a_new_pot_has_a_link_too() {
    let pot = Pot::new(0.2);
    let link = greencraft_core::share::Link::of(&pot.mind, &pot.set);
    assert!(link.to_string().ends_with("0.My%20plant") && link.code().is_some());
}

#[test]
fn says_when_the_soil_dries_faster_than_it_used_to() {
    let mut p = Pot::new(0.25);
    p.set.set("turn", "0").unwrap();
    let week = |p: &mut Pot| {
        p.live(6 * DAY);
        p.soil = 70.0;
        p.mind.watered();
    };
    for _ in 0..4 {
        week(&mut p);
        assert_ne!(p.view().note, Note::DriesFast);
    }
    let usual = p.mind.drying().1.unwrap();
    assert!((usual - 6.0).abs() < 0.6, "{usual}");
    // a warmer week is not a small pot
    p.thirst = 0.3;
    p.live(3 * DAY);
    assert_ne!(p.view().note, Note::DriesFast);
    p.soil = 70.0;
    p.mind.watered();
    p.thirst = 0.5;
    p.live(3 * DAY);
    assert_eq!(p.view().note, Note::DriesFast);
}
