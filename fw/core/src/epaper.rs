// SPDX-License-Identifier: Apache-2.0
//! The display's controller, an SSD1681 behind four-wire SPI, as far as one picture at a time needs it: wake, load,
//! refresh in full, sleep. The waveform is the one the panel's maker stored in the controller. The supply may be
//! switched off afterwards; the picture stays.

use crate::screen::Picture;
use embedded_hal::digital::{InputPin, OutputPin};
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::spi::SpiDevice;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Spi,
    Pin,
    /// BUSY stayed high: no display, or its supply is off
    Busy,
}

/// A full refresh takes about 4 s at room temperature and longer in the cold
const REFRESH_MS: u32 = 20_000;

pub struct Epaper<S, D, R, B> {
    pub spi: S,
    pub dc: D,
    pub reset: R,
    pub busy: B,
}

impl<S: SpiDevice, D: OutputPin, R: OutputPin, B: InputPin> Epaper<S, D, R, B> {
    async fn send(&mut self, command: u8, data: &[u8]) -> Result<(), Error> {
        self.dc.set_low().map_err(|_| Error::Pin)?;
        self.spi.write(&[command]).await.map_err(|_| Error::Spi)?;
        if !data.is_empty() {
            self.dc.set_high().map_err(|_| Error::Pin)?;
            self.spi.write(data).await.map_err(|_| Error::Spi)?;
        }
        Ok(())
    }

    async fn ready(&mut self, delay: &mut impl DelayNs, limit_ms: u32) -> Result<(), Error> {
        for _ in 0..limit_ms / 10 {
            if self.busy.is_low().map_err(|_| Error::Pin)? {
                return Ok(());
            }
            delay.delay_ms(10).await;
        }
        Err(Error::Busy)
    }

    /// Shows a picture. The supply must have been on for 10 ms.
    pub async fn show(&mut self, picture: &Picture, delay: &mut impl DelayNs) -> Result<(), Error> {
        self.reset.set_low().map_err(|_| Error::Pin)?;
        delay.delay_ms(1).await;
        self.reset.set_high().map_err(|_| Error::Pin)?;
        delay.delay_ms(1).await;
        self.ready(delay, 500).await?;
        self.send(0x12, &[]).await?; // software reset
        self.ready(delay, 500).await?;
        self.send(0x01, &[199, 0, 0]).await?; // 200 lines
        self.send(0x11, &[0x03]).await?; // x and y count up
        self.send(0x44, &[0, 24]).await?; // 25 bytes a line
        self.send(0x45, &[0, 0, 199, 0]).await?;
        self.send(0x3c, &[0x05]).await?; // the border goes white with the picture
        self.send(0x18, &[0x80]).await?; // its own thermometer picks the waveform
        self.send(0x4e, &[0]).await?;
        self.send(0x4f, &[0, 0]).await?;
        self.send(0x24, picture.bytes()).await?;
        self.send(0x22, &[0xf7]).await?; // all of a refresh: clock and drive on, waveform, show, off
        self.send(0x20, &[]).await?;
        delay.delay_ms(10).await;
        self.ready(delay, REFRESH_MS).await?;
        self.send(0x10, &[0x01]).await // deep sleep
    }
}
