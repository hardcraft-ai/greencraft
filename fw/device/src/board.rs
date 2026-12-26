// SPDX-License-Identifier: Apache-2.0
//! Revision A's pins, and what is done with them. Everything waits in place: the device does one thing at a time.

use embedded_hal::digital::{ErrorType as PinError, InputPin, OutputPin};
use embedded_hal::spi::SpiBus as _;
use embedded_hal_async::{delay::DelayNs, i2c, spi};
use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, Attenuation};
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::ledc::channel::{self, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::peripherals::*;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::Blocking;
use greencraft_core::epaper::{self, Epaper, Panel};
use greencraft_core::mind::Reading;
use greencraft_core::screen::Picture;
use greencraft_core::sensors;

/// The display the firmware is built for.
pub const PANEL: Panel = if cfg!(feature = "wide-display") { Panel::Wide } else { Panel::Square };

/// Waits in place, for code that asks to be woken.
pub struct Wait;
impl DelayNs for Wait {
    async fn delay_ns(&mut self, ns: u32) {
        Delay::new().delay_nanos(ns);
    }
    async fn delay_ms(&mut self, ms: u32) {
        Delay::new().delay_millis(ms);
    }
}

struct Bus<'d>(I2c<'d, Blocking>);
impl i2c::ErrorType for Bus<'_> {
    type Error = esp_hal::i2c::master::Error;
}
impl i2c::I2c for Bus<'_> {
    async fn transaction(&mut self, at: u8, ops: &mut [i2c::Operation<'_>]) -> Result<(), Self::Error> {
        embedded_hal::i2c::I2c::transaction(&mut self.0, at, ops)
    }
}

struct Wire<'d> {
    spi: Spi<'d, Blocking>,
    cs: Output<'d>,
}
impl spi::ErrorType for Wire<'_> {
    type Error = esp_hal::spi::Error;
}
impl spi::SpiDevice for Wire<'_> {
    /// The display is only written to.
    async fn transaction(&mut self, ops: &mut [spi::Operation<'_, u8>]) -> Result<(), Self::Error> {
        self.cs.set_low();
        let mut done = Ok(());
        for op in ops {
            if let (Ok(()), spi::Operation::Write(data)) = (done, op) {
                done = self.spi.write(data).and_then(|()| self.spi.flush());
            }
        }
        self.cs.set_high();
        done
    }
}

struct Busy<'d>(Input<'d>);
impl PinError for Busy<'_> {
    type Error = core::convert::Infallible;
}
impl InputPin for Busy<'_> {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(self.0.is_high())
    }
    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(self.0.is_low())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Colour {
    Red,
    Green,
    Blue,
}

/// The parts of the chip the board uses. They are borrowed for each use and set up anew.
pub struct Board {
    pub adc: ADC1<'static>,
    pub ledc: LEDC<'static>,
    pub i2c: I2C0<'static>,
    pub spi: SPI2<'static>,
    pub adc_moist: GPIO0<'static>,
    pub adc_vbat: GPIO1<'static>,
    pub per_en_n: Output<'static>,
    pub buzz_a: Output<'static>,
    pub buzz_b: Output<'static>,
    pub sda: GPIO6<'static>,
    pub scl: GPIO7<'static>,
    pub moist_drv: GPIO14<'static>,
    pub red: Output<'static>,
    pub green: Output<'static>,
    pub blue: Output<'static>,
    pub ep_sda: GPIO18<'static>,
    pub ep_scl: GPIO19<'static>,
    pub ep_cs: GPIO16<'static>,
    pub ep_dc: GPIO21<'static>,
    pub ep_res: GPIO22<'static>,
    pub ep_busy: GPIO23<'static>,
}

pub fn low<'d>(pin: impl esp_hal::gpio::OutputPin + 'd) -> Output<'d> {
    Output::new(pin, Level::Low, OutputConfig::default())
}

pub fn high<'d>(pin: impl esp_hal::gpio::OutputPin + 'd) -> Output<'d> {
    Output::new(pin, Level::High, OutputConfig::default())
}

impl Board {
    /// The supply of the sensors and the display.
    pub fn supply(&mut self, on: bool) {
        self.per_en_n.set_level(if on { Level::Low } else { Level::High });
    }

    /// The soil input with the electrode driven, and the cells' voltage, both in mV.
    pub fn analog(&mut self) -> (Option<u16>, Option<u16>) {
        let ledc = {
            let mut l = Ledc::new(self.ledc.reborrow());
            l.set_global_slow_clock(LSGlobalClkSource::APBClk);
            l
        };
        let mut timer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
        let timed = timer.configure(timer::config::Config {
            duty: timer::config::Duty::Duty5Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_mhz(1),
        });
        let mut drive = ledc.channel(channel::Number::Channel0, self.moist_drv.reborrow());
        let driven = timed.is_ok()
            && drive
                .configure(channel::config::Config { timer: &timer, duty_pct: 50, drive_mode: DriveMode::PushPull })
                .is_ok();

        let mut config = AdcConfig::new();
        let soil = config.enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(self.adc_moist.reborrow(), Attenuation::_11dB);
        let cells = config.enable_pin_with_cal::<_, AdcCalCurve<ADC1>>(self.adc_vbat.reborrow(), Attenuation::_11dB);
        // the detector's 10 nF and 1 MΩ: 10 ms, six times over
        Delay::new().delay_millis(60);
        let (Ok(mut soil), Ok(mut cells), Ok(mut adc)) = (soil, cells, Adc::new(self.adc.reborrow(), config)) else {
            return (None, None);
        };
        macro_rules! average {
            ($pin:expr) => {{
                let mut sum = 0u32;
                let mut n = 0;
                for _ in 0..64 {
                    if let Ok(v) = nb::block!(adc.read_oneshot($pin)) {
                        sum += v as u32;
                        n += 1;
                    }
                }
                (n > 0).then(|| (sum / n.max(1)) as u16)
            }};
        }
        let soil = average!(&mut soil).filter(|_| driven);
        // two equal resistors: half of it. Under a volt there are no cells in
        let cells = average!(&mut cells).map(|mv| mv * 2).filter(|&mv| mv > 1000);
        (soil, cells)
    }

    fn bus(&mut self) -> Option<Bus<'_>> {
        let config = I2cConfig::default().with_frequency(Rate::from_khz(100));
        let i2c = I2c::new(self.i2c.reborrow(), config).ok()?;
        Some(Bus(i2c.with_sda(self.sda.reborrow()).with_scl(self.scl.reborrow())))
    }

    /// Reads everything. The supply stays on.
    pub async fn read(&mut self) -> Reading {
        self.supply(true);
        // the electrode's detector takes longer than the sensors' power-on
        const { assert!(sensors::POWER_ON_MS < 60) };
        let (soil_mv, battery_mv) = self.analog();
        let mut r = Reading { soil_mv, battery_mv, ..Reading::default() };
        if let Some(mut bus) = self.bus() {
            r.soil = sensors::soil_temperature(&mut bus, &mut Wait).await.ok();
            let air = sensors::air(&mut bus, &mut Wait).await.ok();
            (r.air, r.humidity) = (air.map(|a| a.0), air.map(|a| a.1));
            r.lux = sensors::light(&mut bus, &mut Wait).await.ok().map(|l| l.lux);
            r.field = sensors::field(&mut bus, &mut Wait).await.ok();
        }
        r
    }

    /// The light alone, supply on and off again.
    pub async fn look(&mut self) -> Option<f32> {
        self.supply(true);
        Delay::new().delay_millis(5);
        let lux = match self.bus() {
            Some(mut bus) => sensors::light(&mut bus, &mut Wait).await.ok().map(|l| l.lux),
            None => None,
        };
        self.supply(false);
        lux
    }

    /// Shows a picture. The supply has to be on.
    pub async fn show(&mut self, picture: &Picture) -> Result<(), epaper::Error> {
        let config = SpiConfig::default().with_frequency(Rate::from_mhz(4));
        let spi = Spi::new(self.spi.reborrow(), config).map_err(|_| epaper::Error::Spi)?;
        let mut display = Epaper {
            panel: PANEL,
            spi: Wire {
                spi: spi.with_sck(self.ep_scl.reborrow()).with_mosi(self.ep_sda.reborrow()),
                cs: high(self.ep_cs.reborrow()),
            },
            dc: low(self.ep_dc.reborrow()),
            reset: high(self.ep_res.reborrow()),
            // no display pulls it down: that is told as busy
            busy: Busy(Input::new(self.ep_busy.reborrow(), InputConfig::default().with_pull(Pull::Up))),
        };
        display.show(picture, &mut Wait).await
    }

    pub fn flash(&mut self, colour: Colour, ms: u32) {
        let led = match colour {
            Colour::Red => &mut self.red,
            Colour::Green => &mut self.green,
            Colour::Blue => &mut self.blue,
        };
        led.set_high();
        Delay::new().delay_millis(ms);
        led.set_low();
    }

    /// The piezo between two pins that go opposite ways: twice the supply across it.
    pub fn beep(&mut self, hz: u32, ms: u32) {
        let half = 500_000 / hz.max(100);
        for _ in 0..ms * 1000 / (2 * half) {
            let _ = OutputPin::set_high(&mut self.buzz_a);
            Delay::new().delay_micros(half);
            self.buzz_a.set_low();
            self.buzz_b.set_high();
            Delay::new().delay_micros(half);
            self.buzz_b.set_low();
        }
    }

    pub fn beeps(&mut self, n: u32) {
        for i in 0..n {
            if i > 0 {
                Delay::new().delay_millis(120);
            }
            self.beep(4000, 90);
        }
    }
}
