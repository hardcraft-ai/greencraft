// SPDX-License-Identifier: Apache-2.0
//! What outlives a sleep (the low-power memory) and what outlives the batteries (the settings, in flash).

use craftcore::Str;
use craftcore_store::Store;
use embedded_storage::nor_flash::{ErrorType, NorFlash, ReadNorFlash};
use esp_storage::FlashStorage;
use greencraft_core::mind::Mind;
use greencraft_core::settings::Settings;

type Asleep = [u8; Mind::SIZE];

/// Kept over deep sleep and restarts; zeros after the cells were out.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut MIND: Asleep = [0; Mind::SIZE];
/// The low-power clock, in seconds, when MIND was saved
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut CLOCK: u32 = 0;
/// Restarts that nobody asked for, since the last round that ran to its end
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut FALLS: u32 = 0;

// One core, and no interrupt handler touches these: plain reads and writes are enough. Volatile, since what they do
// is seen by the next start only.
pub fn wake(clock: u32) -> Mind {
    let (bytes, then) = unsafe { ((&raw const MIND).read_volatile(), (&raw const CLOCK).read_volatile()) };
    match Mind::load(&bytes) {
        Some(mut mind) => {
            mind.slept(clock.saturating_sub(then));
            mind
        }
        None => Mind::new(),
    }
}

pub fn save(mind: &Mind, clock: u32) {
    unsafe {
        (&raw mut MIND).write_volatile(mind.save());
        (&raw mut CLOCK).write_volatile(clock);
    }
}

pub fn falls() -> u32 {
    unsafe { (&raw const FALLS).read_volatile() }
}

pub fn set_falls(n: u32) {
    unsafe { (&raw mut FALLS).write_volatile(n) }
}

/// Where partitions.csv has the settings
const START: u32 = 0x9000;
const SIZE: u32 = 0x6000;

pub struct Area(pub FlashStorage<'static>);
impl ErrorType for Area {
    type Error = <FlashStorage<'static> as ErrorType>::Error;
}
impl ReadNorFlash for Area {
    const READ_SIZE: usize = <FlashStorage<'static> as ReadNorFlash>::READ_SIZE;
    fn read(&mut self, at: u32, to: &mut [u8]) -> Result<(), Self::Error> {
        ReadNorFlash::read(&mut self.0, START + at, to)
    }
    fn capacity(&self) -> usize {
        SIZE as usize
    }
}
impl NorFlash for Area {
    const WRITE_SIZE: usize = <FlashStorage<'static> as NorFlash>::WRITE_SIZE;
    const ERASE_SIZE: usize = <FlashStorage<'static> as NorFlash>::ERASE_SIZE;
    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        NorFlash::erase(&mut self.0, START + from, START + to)
    }
    fn write(&mut self, at: u32, data: &[u8]) -> Result<(), Self::Error> {
        NorFlash::write(&mut self.0, START + at, data)
    }
}

pub type Drawer = Store<Area, 512>;

pub async fn settings(store: &mut Option<Drawer>) -> Settings {
    match store {
        Some(s) => s.get_str("settings").await.ok().flatten().and_then(Settings::read).unwrap_or_default(),
        None => Settings::default(),
    }
}

pub async fn keep(store: &mut Option<Drawer>, settings: &Settings) -> bool {
    let mut text = Str::<480>::new();
    match store {
        Some(s) if settings.write(&mut text).is_ok() => s.set("settings", text.as_str().as_bytes()).await.is_ok(),
        _ => false,
    }
}
