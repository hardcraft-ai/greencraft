// SPDX-License-Identifier: Apache-2.0
//! The four sensors on the I2C bus. Their supply is switched off between measurements, so each is set up from its
//! power-on state every time. One that does not answer gives an error and leaves the others alone.

use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::I2c;

pub const TMP117: u8 = 0x48;
pub const SHT40: u8 = 0x44;
pub const VEML6040: u8 = 0x10;
pub const MMC5603: u8 = 0x30;

/// Longest power-on time of the four (the magnetic sensor's 20 ms)
pub const POWER_ON_MS: u32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error<E> {
    Bus(E),
    /// The checksum of what was read is wrong
    Checksum,
    /// The sensor answered, but did not finish measuring in time
    NotReady,
}

impl<E> From<E> for Error<E> {
    fn from(e: E) -> Self {
        Error::Bus(e)
    }
}

/// The soil's temperature in °C: one conversion, the average of 8 samples (125 ms).
pub async fn soil_temperature<B: I2c>(bus: &mut B, delay: &mut impl DelayNs) -> Result<f32, Error<B::Error>> {
    // MOD = one shot, AVG = 8
    bus.write(TMP117, &[0x01, 0x0c, 0x20]).await?;
    delay.delay_ms(125).await;
    let mut b = [0; 2];
    for _ in 0..10 {
        bus.write_read(TMP117, &[0x01], &mut b).await?;
        // Data_Ready
        if b[0] & 0x20 != 0 {
            bus.write_read(TMP117, &[0x00], &mut b).await?;
            return Ok(i16::from_be_bytes(b) as f32 * 0.0078125);
        }
        delay.delay_ms(5).await;
    }
    Err(Error::NotReady)
}

fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0xff, |crc, &b| {
        (0..8).fold(crc ^ b, |c: u8, _| if c & 0x80 != 0 { (c << 1) ^ 0x31 } else { c << 1 })
    })
}

/// The air's temperature in °C and relative humidity in %.
pub async fn air<B: I2c>(bus: &mut B, delay: &mut impl DelayNs) -> Result<(f32, f32), Error<B::Error>> {
    bus.write(SHT40, &[0xfd]).await?;
    delay.delay_ms(10).await;
    let mut b = [0; 6];
    bus.read(SHT40, &mut b).await?;
    if crc8(&b[..2]) != b[2] || crc8(&b[3..5]) != b[5] {
        return Err(Error::Checksum);
    }
    let t = u16::from_be_bytes([b[0], b[1]]) as f32 / 65535.0;
    let rh = u16::from_be_bytes([b[3], b[4]]) as f32 / 65535.0;
    Ok((-45.0 + 175.0 * t, (-6.0 + 125.0 * rh).clamp(0.0, 100.0)))
}

/// Light as the plant gets it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Light {
    /// From the green channel, whose sensitivity is the eye's. 16 496 at most: more reads as that
    pub lux: f32,
    /// Counts of the channels, red, green, blue, white
    pub rgbw: [u16; 4],
}

/// One reading of 40 ms, the shortest: the sensor's widest range, 0.25 lux a step.
pub async fn light<B: I2c>(bus: &mut B, delay: &mut impl DelayNs) -> Result<Light, Error<B::Error>> {
    // TRIG, forced mode
    bus.write(VEML6040, &[0x00, 0x06, 0x00]).await?;
    delay.delay_ms(60).await;
    let mut rgbw = [0; 4];
    for (i, v) in rgbw.iter_mut().enumerate() {
        let mut b = [0; 2];
        bus.write_read(VEML6040, &[0x08 + i as u8], &mut b).await?;
        *v = u16::from_le_bytes(b);
    }
    Ok(Light { lux: rgbw[1] as f32 * 0.25168, rgbw })
}

/// The magnetic field in milligauss on the sensor's three axes.
pub async fn field<B: I2c>(bus: &mut B, delay: &mut impl DelayNs) -> Result<[i16; 3], Error<B::Error>> {
    // Take_meas_M with automatic set/reset, which removes the sensor's own offset
    bus.write(MMC5603, &[0x1b, 0x21]).await?;
    for _ in 0..10 {
        delay.delay_ms(5).await;
        let mut status = [0];
        bus.write_read(MMC5603, &[0x18], &mut status).await?;
        // Meas_m_done
        if status[0] & 0x40 != 0 {
            let mut b = [0; 9];
            bus.write_read(MMC5603, &[0x00], &mut b).await?;
            return Ok(core::array::from_fn(|i| {
                let raw = (b[2 * i] as i32) << 12 | (b[2 * i + 1] as i32) << 4 | (b[6 + i] as i32) >> 4;
                // 16384 counts a gauss, zero in the middle of 20 bits
                ((raw - 524_288) * 1000 / 16_384) as i16
            }));
        }
    }
    Err(Error::NotReady)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::convert::Infallible;
    use embedded_hal_async::i2c::{ErrorType, Operation};
    use std::{vec, vec::Vec};

    /// A bus that answers each read with the next of its answers, and keeps what was written
    struct Bus {
        answers: Vec<Vec<u8>>,
        written: Vec<(u8, Vec<u8>)>,
    }
    impl ErrorType for Bus {
        type Error = Infallible;
    }
    impl I2c for Bus {
        async fn transaction(&mut self, addr: u8, ops: &mut [Operation<'_>]) -> Result<(), Infallible> {
            for op in ops {
                match op {
                    Operation::Write(w) => self.written.push((addr, w.to_vec())),
                    Operation::Read(r) => r.copy_from_slice(&self.answers.remove(0)),
                }
            }
            Ok(())
        }
    }
    struct NoWait;
    impl DelayNs for NoWait {
        async fn delay_ns(&mut self, _: u32) {}
    }
    fn run<F: core::future::Future>(f: F) -> F::Output {
        let mut f = core::pin::pin!(f);
        let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
        loop {
            if let core::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
    fn bus(answers: &[&[u8]]) -> Bus {
        Bus { answers: answers.iter().map(|a| a.to_vec()).collect(), written: vec![] }
    }

    #[test]
    fn tmp117_waits_for_its_flag() {
        let mut b = bus(&[&[0x0c, 0x20], &[0x2c, 0x20], &[0x0c, 0x80]]);
        assert_eq!(run(soil_temperature(&mut b, &mut NoWait)), Ok(25.0));
        assert_eq!(b.written[0], (0x48, vec![0x01, 0x0c, 0x20]));
        let mut b = bus(&[&[0x2c, 0x20], &[0xff, 0x80]]);
        assert_eq!(run(soil_temperature(&mut b, &mut NoWait)), Ok(-1.0));
        let never: Vec<&[u8]> = vec![&[0, 0]; 10];
        assert_eq!(run(soil_temperature(&mut bus(&never), &mut NoWait)), Err(Error::NotReady));
    }

    #[test]
    fn sht40_checks_its_checksum() {
        // the example of the maker's datasheet
        assert_eq!(crc8(&[0xbe, 0xef]), 0x92);
        let good = [0x66, 0x66, crc8(&[0x66, 0x66]), 0x72, 0xb0, crc8(&[0x72, 0xb0])];
        let (t, rh) = run(air(&mut bus(&[&good]), &mut NoWait)).unwrap();
        assert!((t - 25.0).abs() < 0.01 && (rh - 50.0).abs() < 0.01, "{t} {rh}");
        let mut bad = good;
        bad[4] ^= 1;
        assert_eq!(run(air(&mut bus(&[&bad]), &mut NoWait)), Err(Error::Checksum));
    }

    #[test]
    fn veml6040_low_byte_first() {
        let mut b = bus(&[&[1, 0], &[0xa0, 0x0f], &[3, 0], &[0xff, 0xff]]);
        let l = run(light(&mut b, &mut NoWait)).unwrap();
        assert_eq!(l.rgbw, [1, 4000, 3, 65535]);
        assert!((l.lux - 1006.72).abs() < 0.01);
    }

    #[test]
    fn mmc5603_twenty_bits_about_the_middle() {
        // +1 gauss, 0, -0.5 gauss
        let raw = [524_288 + 16_384, 524_288, 524_288 - 8_192];
        let mut d = [0u8; 9];
        for (i, v) in raw.into_iter().enumerate() {
            d[2 * i] = (v >> 12) as u8;
            d[2 * i + 1] = (v >> 4) as u8;
            d[6 + i] = (v << 4) as u8;
        }
        assert_eq!(run(field(&mut bus(&[&[0], &[0x40], &d]), &mut NoWait)), Ok([1000, 0, -500]));
    }
}
