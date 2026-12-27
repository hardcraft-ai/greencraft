// SPDX-License-Identifier: Apache-2.0
//! A QR code of one size: version 6, error correction L. 41 x 41 dots, 136 bytes of content. On revision A's display
//! each dot is four wide and the white margin the standard asks for just fits round it.

pub const SIZE: usize = 41;
/// Bits of content, with what it costs to say what follows
pub const ROOM: usize = 136 * 8;
const DATA: usize = 136;
const BLOCKS: usize = 2;
const CHECK: usize = 18;

/// The content, put together piece by piece.
pub struct Bits {
    bytes: [u8; DATA],
    len: usize,
    /// More was given than there is room for
    full: bool,
}

impl Default for Bits {
    fn default() -> Self {
        Self::new()
    }
}

impl Bits {
    pub const fn new() -> Self {
        Bits { bytes: [0; DATA], len: 0, full: false }
    }

    fn put(&mut self, value: u32, bits: usize) {
        if self.len + bits > ROOM {
            self.full = true;
            return;
        }
        for i in (0..bits).rev() {
            self.bytes[self.len / 8] |= ((value >> i & 1) as u8) << (7 - self.len % 8);
            self.len += 1;
        }
    }

    /// Text as it is, up to 255 bytes: 12 bits and 8 a byte.
    pub fn text(&mut self, text: &str) {
        self.put(0b0100, 4);
        self.put(text.len() as u32, 8);
        for b in text.bytes() {
            self.put(b as u32, 8);
        }
    }

    /// Digits: 14 bits and 10 for every three.
    pub fn digits(&mut self, digits: &str) {
        self.put(0b0001, 4);
        self.put(digits.len() as u32, 10);
        for three in digits.as_bytes().chunks(3) {
            let n = three.iter().fold(0, |n, d| n * 10 + (d - b'0') as u32);
            self.put(n, [4, 7, 10][three.len() - 1]);
        }
    }

    /// How many digits still fit.
    pub fn digits_left(&self) -> usize {
        let bits = (ROOM - self.len).saturating_sub(14);
        bits / 10 * 3 + [0, 0, 0, 0, 1, 1, 1, 2, 2, 2][bits % 10]
    }

    fn done(mut self) -> Option<[u8; DATA]> {
        if self.full {
            return None;
        }
        // the end, then whole bytes, then the two filling bytes in turn
        self.len = (self.len + 4).min(ROOM).next_multiple_of(8);
        for (i, b) in self.bytes[self.len / 8..].iter_mut().enumerate() {
            *b = [0xec, 0x11][i % 2];
        }
        Some(self.bytes)
    }
}

/// Multiplies in the field of 256 that the check bytes are counted in.
fn times(a: u8, b: u8) -> u8 {
    let mut r = 0u8;
    for i in (0..8).rev() {
        r = (r << 1) ^ ((r >> 7) * 0x1d) ^ ((b >> i & 1) * a);
    }
    r
}

fn check(data: &[u8]) -> [u8; CHECK] {
    // (x - 1)(x - 2)(x - 4)..., without its first term, which is 1
    let mut by = [0u8; CHECK];
    by[CHECK - 1] = 1;
    let mut root = 1;
    for _ in 0..CHECK {
        for j in 0..CHECK {
            by[j] = times(by[j], root) ^ by.get(j + 1).copied().unwrap_or(0);
        }
        root = times(root, 2);
    }
    let mut rest = [0u8; CHECK];
    for b in data {
        let lead = b ^ rest[0];
        rest.rotate_left(1);
        rest[CHECK - 1] = 0;
        for (r, g) in rest.iter_mut().zip(by) {
            *r ^= times(g, lead);
        }
    }
    rest
}

/// A finished code, one word a line, the left dot lowest. 1 = black.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Code([u64; SIZE]);

struct Draft {
    dots: [u64; SIZE],
    /// Dots that are not content
    fixed: [u64; SIZE],
}

impl Draft {
    fn fix(&mut self, x: usize, y: usize, black: bool) {
        self.fixed[y] |= 1 << x;
        self.dots[y] = self.dots[y] & !(1 << x) | (black as u64) << x;
    }

    /// A square of rings round x, y.
    fn rings(&mut self, x: i32, y: i32, reach: i32, black: impl Fn(i32) -> bool) {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (px, py) = (x + dx, y + dy);
                if (0..SIZE as i32).contains(&px) && (0..SIZE as i32).contains(&py) {
                    self.fix(px as usize, py as usize, black(dx.abs().max(dy.abs())));
                }
            }
        }
    }

    /// Which mask was used, twice, with check bits of its own.
    fn format(&mut self, mask: u32) {
        let word = 0b01 << 3 | mask; // 01 = level L
        let mut rest = word;
        for _ in 0..10 {
            rest = (rest << 1) ^ ((rest >> 9) * 0x537);
        }
        let bits = (word << 10 | rest) ^ 0x5412;
        let bit = |i: usize| bits >> i & 1 != 0;
        for i in 0..15 {
            // round the upper left corner, past the dotted line
            let (x, y) = match i {
                0..=5 => (8, i),
                6 => (8, 7),
                7 => (8, 8),
                8 => (7, 8),
                _ => (14 - i, 8),
            };
            self.fix(x, y, bit(i));
            // half by each of the other two corners
            let (x, y) = if i < 8 { (SIZE - 1 - i, 8) } else { (8, SIZE - 15 + i) };
            self.fix(x, y, bit(i));
        }
        self.fix(8, SIZE - 8, true);
    }

    fn masked(&self, mask: u32) -> [u64; SIZE] {
        let mut dots = self.dots;
        for (y, line) in dots.iter_mut().enumerate() {
            for x in 0..SIZE {
                let turn = match mask {
                    0 => (x + y) % 2,
                    1 => y % 2,
                    2 => x % 3,
                    3 => (x + y) % 3,
                    4 => (x / 3 + y / 2) % 2,
                    5 => x * y % 2 + x * y % 3,
                    6 => (x * y % 2 + x * y % 3) % 2,
                    _ => ((x + y) % 2 + x * y % 3) % 2,
                } == 0;
                if turn && self.fixed[y] >> x & 1 == 0 {
                    *line ^= 1 << x;
                }
            }
        }
        dots
    }
}

/// How hard a pattern is to read: long runs, plain squares, places that look like a corner, much more of one colour.
fn trouble(dots: &[u64; SIZE]) -> u32 {
    let at = |x: usize, y: usize| dots[y] >> x & 1;
    let mut sum = 0;
    for across in [true, false] {
        for a in 0..SIZE {
            let (mut run, mut last, mut seen) = (0, 2, 0u32);
            for b in 0..SIZE {
                let dot = if across { at(b, a) } else { at(a, b) };
                run = if dot == last { run + 1 } else { 1 };
                last = dot;
                sum += match run {
                    5 => 3,
                    6.. => 1,
                    _ => 0,
                };
                seen = (seen << 1 | dot as u32) & 0x7ff;
                if b >= 10 && (seen == 0b10111010000 || seen == 0b00001011101) {
                    sum += 40;
                }
            }
        }
    }
    for y in 1..SIZE {
        for x in 1..SIZE {
            let four = at(x, y) + at(x - 1, y) + at(x, y - 1) + at(x - 1, y - 1);
            sum += if four % 4 == 0 { 3 } else { 0 };
        }
    }
    let black = dots.iter().map(|l| l.count_ones()).sum::<u32>() as i32;
    let off = (black * 20 - 10 * (SIZE * SIZE) as i32).unsigned_abs();
    sum + off / (SIZE * SIZE) as u32 * 10
}

impl Code {
    /// None when the content is too long.
    pub fn of(content: Bits) -> Option<Self> {
        let data = content.done()?;
        let mut d = Draft { dots: [0; SIZE], fixed: [0; SIZE] };
        for i in 0..SIZE {
            d.fix(6, i, i % 2 == 0);
            d.fix(i, 6, i % 2 == 0);
        }
        let far = SIZE as i32 - 4;
        for (x, y) in [(3, 3), (far, 3), (3, far)] {
            d.rings(x, y, 4, |r| r != 2 && r != 4);
        }
        d.rings(34, 34, 2, |r| r != 1);
        d.format(0);

        // the two halves and their check bytes, in turn
        let size = DATA / BLOCKS;
        let checks = [check(&data[..size]), check(&data[size..])];
        let byte = |i: usize| match i.checked_sub(DATA) {
            None => data[i % BLOCKS * size + i / BLOCKS],
            Some(i) => checks[i % BLOCKS][i / BLOCKS],
        };
        // in columns two wide from the right, up and down in turn, past the dotted line
        let mut n = 0;
        for column in 0..SIZE / 2 {
            let right = SIZE - 1 - 2 * column;
            let right = if right <= 6 { right - 1 } else { right };
            for step in 0..SIZE {
                let y = if column % 2 == 0 { SIZE - 1 - step } else { step };
                for x in [right, right - 1] {
                    if d.fixed[y] >> x & 1 == 0 {
                        // the last seven dots have nothing to say
                        if n < (DATA + BLOCKS * CHECK) * 8 {
                            d.dots[y] |= ((byte(n / 8) >> (7 - n % 8) & 1) as u64) << x;
                        }
                        n += 1;
                    }
                }
            }
        }
        let best = (0..8).min_by_key(|&mask| {
            d.format(mask);
            trouble(&d.masked(mask))
        })?;
        d.format(best);
        Some(Code(d.masked(best)))
    }

    pub fn black(&self, x: usize, y: usize) -> bool {
        self.0[y] >> x & 1 != 0
    }
}
