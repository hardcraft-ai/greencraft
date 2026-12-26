// SPDX-License-Identifier: Apache-2.0
//! The picture: 200 x 200 dots, black or white.

use crate::font_data::{HUGE, LARGE, SMALL, TEXT};
use crate::mind::{hash, Message, Note, Sun, View};
use core::fmt::{self, Write};

pub const SIZE: i32 = 200;
const ROW: usize = SIZE as usize / 8;

pub struct Glyph {
    pub c: char,
    pub width: u8,
    pub advance: u8,
    pub start: u16,
}
/// A typeface in one size.
pub struct Face {
    pub height: u8,
    pub ascent: u8,
    pub glyphs: &'static [Glyph],
    pub bits: &'static [u8],
}
impl Face {
    fn glyph(&self, c: char) -> Option<&'static Glyph> {
        let find = |c| self.glyphs.binary_search_by_key(&c, |g: &Glyph| g.c).ok();
        find(c).or_else(|| find('?')).map(|i| &self.glyphs[i])
    }
    pub fn width(&self, text: &str) -> i32 {
        text.chars().filter_map(|c| self.glyph(c)).map(|g| g.advance as i32).sum()
    }
}

/// One bit a dot, 1 = white, eight dots a byte with the left one highest: as the display's controller takes it.
#[derive(Clone)]
pub struct Picture([u8; ROW * SIZE as usize]);

impl Default for Picture {
    fn default() -> Self {
        Self::new()
    }
}

impl Picture {
    pub const fn new() -> Self {
        Picture([0xff; ROW * SIZE as usize])
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn hash(&self) -> u32 {
        hash(&self.0)
    }
    pub fn black(&self, x: i32, y: i32) -> bool {
        self.0[y as usize * ROW + x as usize / 8] & (0x80 >> (x % 8)) == 0
    }
    fn dot(&mut self, x: i32, y: i32, black: bool) {
        if (0..SIZE).contains(&x) && (0..SIZE).contains(&y) {
            let (byte, bit) = (&mut self.0[y as usize * ROW + x as usize / 8], 0x80 >> (x % 8));
            if black {
                *byte &= !bit;
            } else {
                *byte |= bit;
            }
        }
    }
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, black: bool) {
        for y in y..y + h {
            for x in x..x + w {
                self.dot(x, y, black);
            }
        }
    }
    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, line: i32, black: bool) {
        self.fill(x, y, w, h, black);
        self.fill(x + line, y + line, w - 2 * line, h - 2 * line, !black);
    }
    /// Text with its top left corner at x, y. Returns where the next letter would go.
    fn text(&mut self, face: &Face, mut x: i32, y: i32, text: &str, black: bool) -> i32 {
        for g in text.chars().filter_map(|c| face.glyph(c)) {
            let row = (g.width as usize).div_ceil(8);
            for dy in 0..face.height as usize {
                for dx in 0..g.width as usize {
                    if face.bits[g.start as usize + dy * row + dx / 8] & (0x80 >> (dx % 8)) != 0 {
                        self.dot(x + dx as i32, y + dy as i32, black);
                    }
                }
            }
            x += g.advance as i32;
        }
        x
    }
    /// A shape along the line from a to b whose half width at t (0 at a, 1 at b) is `half(t)`.
    fn along(&mut self, a: (f32, f32), b: (f32, f32), half: impl Fn(f32) -> f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = dx * dx + dy * dy;
        for y in 28..118 {
            for x in 0..76 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = (px * dx + py * dy) / len2;
                if (0.0..=1.0).contains(&t) {
                    let h = half(t);
                    if px * px + py * py - t * t * len2 <= h * h {
                        self.dot(x, y, true);
                    }
                }
            }
        }
    }
    fn leaf(&mut self, a: (f32, f32), b: (f32, f32), half: f32) {
        self.along(a, b, |t| half * 4.0 * t * (1.0 - t));
    }
    fn plant(&mut self, thirsty: bool) {
        // pot: a rim and a body that narrows downwards
        self.fill(19, 87, 40, 8, true);
        for y in 0..19 {
            let inset = y / 4;
            self.fill(22 + inset, 97 + y, 34 - 2 * inset, 1, true);
        }
        if thirsty {
            self.along((39.0, 88.0), (39.0, 58.0), |_| 1.6);
            self.along((39.0, 58.0), (34.0, 46.0), |_| 1.6);
            self.leaf((35.0, 47.0), (10.0, 78.0), 7.0);
            self.leaf((38.0, 58.0), (66.0, 84.0), 7.0);
            self.leaf((38.0, 50.0), (57.0, 64.0), 5.0);
        } else {
            self.along((39.0, 88.0), (39.0, 50.0), |_| 1.6);
            self.leaf((39.0, 62.0), (18.0, 32.0), 9.0);
            self.leaf((39.0, 72.0), (66.0, 45.0), 9.0);
            self.leaf((39.0, 82.0), (7.0, 67.0), 7.5);
        }
    }
}

/// A line of text put together without allocating; what does not fit is dropped.
struct Line {
    buf: [u8; 48],
    len: usize,
}
impl Line {
    fn of(args: fmt::Arguments<'_>) -> Self {
        let mut l = Line { buf: [0; 48], len: 0 };
        let _ = l.write_fmt(args);
        l
    }
    fn str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            let n = c.len_utf8();
            if self.len + n > self.buf.len() {
                return Err(fmt::Error);
            }
            c.encode_utf8(&mut self.buf[self.len..]);
            self.len += n;
        }
        Ok(())
    }
}

fn message(m: Message) -> Line {
    match m {
        Message::WaterNow => Line::of(format_args!("Water me now")),
        Message::NewBatteries => Line::of(format_args!("New batteries")),
        Message::Thanks => Line::of(format_args!("Thank you!")),
        Message::NoSoilSensor => Line::of(format_args!("No soil reading")),
        Message::Calibrate => Line::of(format_args!("Not calibrated")),
        Message::TooCold => Line::of(format_args!("Too cold here")),
        Message::TooHot => Line::of(format_args!("Too hot here")),
        Message::TooWet => Line::of(format_args!("Soil is too wet")),
        Message::WaterToday => Line::of(format_args!("Water today")),
        Message::WaterTomorrow => Line::of(format_args!("Water tomorrow")),
        Message::WaterIn(d) => Line::of(format_args!("Water in {d} days")),
        Message::SoilFine => Line::of(format_args!("Soil is fine")),
    }
}

fn note(n: Note) -> Line {
    match n {
        Note::NewBatteries => Line::of(format_args!("New batteries, too")),
        Note::TurnPot => Line::of(format_args!("Turn the pot today")),
        Note::MoreLight => Line::of(format_args!("Would like more light")),
        Note::LessLight => Line::of(format_args!("Too much sun here")),
        Note::Watered(0) => Line::of(format_args!("Watered today")),
        Note::Watered(1) => Line::of(format_args!("Watered yesterday")),
        Note::Watered(d) => Line::of(format_args!("Watered {d} days ago")),
        Note::None => Line::of(format_args!("Press when watered")),
    }
}

/// Is it something to do? Then the foot is black.
fn wants(n: Note) -> bool {
    !matches!(n, Note::Watered(_) | Note::None)
}

pub fn draw(name: &str, v: &View) -> Picture {
    let mut p = Picture::new();

    p.fill(0, 0, SIZE, 26, true);
    let mut end = name.len();
    let room = if v.battery.is_some() { 160 } else { 186 };
    while LARGE.width(&name[..end]) > room {
        end = name[..end].char_indices().next_back().map_or(0, |(i, _)| i);
    }
    p.text(&LARGE, 7, 3, &name[..end], false);
    if let Some(bars) = v.battery {
        p.frame(170, 7, 20, 12, 2, false);
        p.fill(190, 10, 3, 6, false);
        for i in 0..bars.min(3) as i32 {
            p.fill(173 + 5 * i, 10, 4, 6, false);
        }
    }

    p.plant(v.thirsty);
    p.text(&SMALL, 82, 29, "Soil", true);
    let number = v.moisture.map_or_else(|| Line::of(format_args!("--")), |m| Line::of(format_args!("{m}")));
    let x = p.text(&HUGE, 79, 38, number.str(), true);
    p.text(&LARGE, x + 2, 61, "%", true);
    // the scale, from the driest to the wettest, with marks at the limits
    p.frame(80, 96, 112, 14, 2, true);
    if let Some(m) = v.moisture {
        p.fill(83, 99, 106 * m.min(100) as i32 / 100, 8, true);
    }
    for limit in [v.dry, v.wet] {
        p.fill(82 + 106 * limit.min(100) as i32 / 100, 92, 2, 4, true);
        p.fill(82 + 106 * limit.min(100) as i32 / 100, 110, 2, 4, true);
    }

    let urgent = matches!(v.message, Message::WaterNow | Message::NewBatteries);
    p.frame(6, 119, 188, 30, 2, true);
    if urgent {
        p.fill(6, 119, 188, 30, true);
    }
    let line = message(v.message);
    p.text(&LARGE, (SIZE - LARGE.width(line.str())) / 2, 124, line.str(), !urgent);

    if let Some(t) = v.air {
        p.text(&SMALL, 7, 155, Line::of(format_args!("{t} °C")).str(), true);
    }
    if let Some(h) = v.humidity {
        let l = Line::of(format_args!("{h} %RH"));
        p.text(&SMALL, 98 - SMALL.width(l.str()) / 2, 155, l.str(), true);
    }
    let sun = match v.sun {
        Sun::Unknown => "",
        Sun::Low => "Sun low",
        Sun::Fine => "Sun ok",
        Sun::High => "Sun high",
    };
    p.text(&SMALL, 194 - SMALL.width(sun), 155, sun, true);

    let foot = note(v.note);
    if wants(v.note) {
        p.fill(0, 176, SIZE, 24, true);
    } else {
        p.fill(6, 175, 188, 1, true);
    }
    p.text(&TEXT, (SIZE - TEXT.width(foot.str())) / 2, 179, foot.str(), !wants(v.note));
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits() {
        use Message::*;
        for m in [WaterNow, NewBatteries, Thanks, NoSoilSensor, Calibrate, TooCold, TooHot, TooWet, WaterToday, WaterTomorrow, WaterIn(14), SoilFine] {
            assert!(LARGE.width(message(m).str()) <= 180, "{m:?}");
        }
        for n in [Note::NewBatteries, Note::TurnPot, Note::MoreLight, Note::LessLight, Note::Watered(0), Note::Watered(1), Note::Watered(365), Note::None] {
            assert!(TEXT.width(note(n).str()) <= 194, "{n:?}");
        }
        // the row above the foot, at its widest
        assert!(SMALL.width("-10 °C") + SMALL.width("100 %RH") / 2 <= 98 - 7);
        assert!(SMALL.width("100 %RH") / 2 + SMALL.width("Sun high") <= 194 - 98);
        assert!(HUGE.width("100") + 2 + LARGE.width("%") <= SIZE - 79);
    }

    #[test]
    fn white_is_one() {
        let mut p = Picture::new();
        assert!(p.bytes().iter().all(|&b| b == 0xff));
        p.dot(9, 1, true);
        assert_eq!(p.bytes()[ROW + 1], 0b1011_1111);
        assert!(p.black(9, 1));
    }
}
