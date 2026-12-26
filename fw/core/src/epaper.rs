// SPDX-License-Identifier: Apache-2.0
//! The display's controller, an SSD1681 behind four-wire SPI, as far as one picture at a time needs it: wake, load,
//! refresh in full, sleep. The waveform is the one the panel's maker stored in the controller. The supply may be
//! switched off afterwards; the picture stays.
//!
//! The wide 2.13" module with an SSD1680 is told nearly the same things, and serves on the desk.

use crate::screen::{Picture, WIDE};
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

/// Which display is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// 1.54", 200 x 200, black and white, SSD1681: revision A's
    Square,
    /// 2.13", 122 x 250, SSD1680, black and white or with red, which stays unused. Its lines run across the picture
    Wide,
}

/// A full refresh takes about 4 s at room temperature and longer in the cold; with red in the panel 23 s
const REFRESH_MS: u32 = 30_000;

pub struct Epaper<S, D, R, B> {
    pub panel: Panel,
    pub spi: S,
    pub dc: D,
    pub reset: R,
    pub busy: B,
}

impl<S: SpiDevice, D: OutputPin, R: OutputPin, B: InputPin> Epaper<S, D, R, B> {
    async fn send(&mut self, command: u8, data: &[u8]) -> Result<(), Error> {
        self.dc.set_low().map_err(|_| Error::Pin)?;
        self.spi.write(&[command]).await.map_err(|_| Error::Spi)?;
        if data.is_empty() {
            return Ok(());
        }
        self.data(data).await
    }

    async fn data(&mut self, data: &[u8]) -> Result<(), Error> {
        self.dc.set_high().map_err(|_| Error::Pin)?;
        self.spi.write(data).await.map_err(|_| Error::Spi)
    }

    async fn home(&mut self) -> Result<(), Error> {
        self.send(0x4e, &[0]).await?;
        self.send(0x4f, &[0, 0]).await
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
        let (last_line, last_byte) = match self.panel {
            Panel::Square => (199, 24),
            Panel::Wide => (249, 15),
        };
        self.send(0x01, &[last_line, 0, 0]).await?;
        self.send(0x11, &[0x03]).await?; // x and y count up
        self.send(0x44, &[0, last_byte]).await?;
        self.send(0x45, &[0, 0, last_line, 0]).await?;
        if self.panel == Panel::Wide {
            self.send(0x21, &[0x00, 0x80]).await?; // the controller has more columns than the glass
        }
        self.send(0x3c, &[0x05]).await?; // the border goes white with the picture
        self.send(0x18, &[0x80]).await?; // its own thermometer picks the waveform
        self.home().await?;
        match self.panel {
            Panel::Square => self.send(0x24, picture.bytes()).await?,
            Panel::Wide => {
                self.send(0x24, &[]).await?;
                for line in 0..WIDE.0 {
                    self.data(&across(picture, line)).await?;
                }
                self.home().await?;
                self.send(0x26, &[]).await?; // no red anywhere
                for _ in 0..WIDE.0 {
                    self.data(&[0; 16]).await?;
                }
            }
        }
        self.send(0x22, &[0xf7]).await?; // all of a refresh: clock and drive on, waveform, show, off
        self.send(0x20, &[]).await?;
        delay.delay_ms(10).await;
        self.ready(delay, REFRESH_MS).await?;
        self.send(0x10, &[0x01]).await // deep sleep
    }
}

/// A line of the wide display: a column of the picture, from the bottom up, 1 = white.
fn across(picture: &Picture, x: i32) -> [u8; 16] {
    let mut line = [0xff; 16];
    for i in 0..WIDE.1 {
        if picture.black(x, WIDE.1 - 1 - i) {
            line[i as usize / 8] &= !(0x80 >> (i % 8));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::{Message, Note, Sun, View};

    #[test]
    fn a_wide_line_runs_from_the_bottom_up() {
        let view = View {
            message: Message::SoilFine, note: Note::None, thirsty: false, moisture: None, dry: 25, wet: 85,
            air: None, humidity: None, sun: Sun::Unknown, battery: None,
        };
        // at the left edge there is only the black band along the top, 26 dots of the 122
        let line = across(&crate::screen::draw_wide("", &view), 0);
        let black: std::vec::Vec<i32> = (0..128).filter(|i| line[*i as usize / 8] & (0x80 >> (i % 8)) == 0).collect();
        assert_eq!(black, (96..122).collect::<std::vec::Vec<_>>());
    }
}
