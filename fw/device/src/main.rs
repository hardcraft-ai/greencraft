// SPDX-License-Identifier: Apache-2.0
//! GreenCraft on its ESP32-C6: wake, measure, show, call if somebody is needed, sleep.
//!
//! Deep sleep ends in a restart, so each round is one run of `main`. The button is the other thing that wakes it:
//!
//!   a press            the plant has been watered
//!   two quick presses  a code for a telephone's camera: a page with the figures and the last days
//!   held for 3 s       this soil is soaked: the 100 % point (two beeps)
//!   held for 8 s       this soil is dry: the 0 % point (three beeps)
//!
//! With a computer on the USB port it stays awake and answers craftcore's line protocol: `++help`.
#![no_std]
#![no_main]

mod board;
mod keep;

use board::{high, low, Board, Colour, PANEL};
use core::fmt::Write as _;
use core::future::Future;
use craftcore::{is_cmd, Craft, Device, Info, Input as Lines, Platform, Reply, Sink};
use craftcore_store::Store;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Event, Input, InputConfig, Pull, WakeupConfig};
use esp_hal::peripherals::USB_DEVICE;
use esp_hal::rtc_cntl::sleep::{LowPower, RtcSleepConfig};
use esp_hal::rtc_cntl::{reset_reason, Rtc, RwdtStage, SocResetReason};
use esp_hal::system::Cpu;
use esp_hal::time::{Duration, Instant};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use greencraft_core::epaper::Panel;
use greencraft_core::mind::{Mind, Reading, Wake};
use greencraft_core::screen;
use greencraft_core::settings::{Settings, KEYS};
use greencraft_core::share::Link;

esp_bootloader_esp_idf::esp_app_desc!();

const INFO: Info = Info {
    name: "greencraft",
    title: "GreenCr",
    what: "GreenCraft plant pot sensor",
    fw: "fw-rust-esp32c6",
    version: env!("CARGO_PKG_VERSION"),
};

/// The longest a round may take between two feedings: a refresh in the cold, and room
const DOG: Duration = Duration::from_secs(40);
/// After this many restarts in a row that nobody asked for it sleeps before trying again
const FALLS: u32 = 3;
const HELD_WET: u64 = 3000;
const HELD_DRY: u64 = 8000;
/// The longest pause between two presses that belong together
const TWICE: Duration = Duration::from_millis(400);

struct Pot {
    board: Board,
    button: Input<'static>,
    rtc: Rtc<'static>,
    mind: Mind,
    clock: u32,
    set: Settings,
    store: Option<keep::Drawer>,
}

#[derive(Clone, Copy)]
enum Point {
    Dry,
    Wet,
}

impl Pot {
    /// Brings the mind's time up to now.
    fn tick(&mut self) {
        let clock = self.rtc.time_since_power_up().as_secs() as u32;
        self.mind.slept(clock.saturating_sub(self.clock));
        self.clock = clock;
        // also while awake: a restart then costs nothing of what is known
        keep::save(&self.mind, self.clock);
        self.rtc.rwdt.feed();
    }

    /// One full round.
    async fn round(&mut self) -> Reading {
        self.tick();
        let r = self.board.read().await;
        self.mind.measured(&r, &self.set);
        self.show(false).await;
        self.board.supply(false);
        self.call();
        self.tick();
        r
    }

    /// Measures, and shows the code for a telephone. The next measurement brings the usual picture back.
    async fn share(&mut self) -> (Link, bool) {
        self.tick();
        let r = self.board.read().await;
        self.mind.measured(&r, &self.set);
        let link = Link::of(&self.mind, &self.set);
        let mut shown = false;
        if let Some(code) = link.code() {
            let picture = screen::draw_code(&code, matches!(PANEL, Panel::Wide));
            shown = self.board.show(&picture).await.is_ok();
            if shown {
                self.mind.pictured(picture.hash());
            }
        }
        self.board.supply(false);
        self.tick();
        (link, shown)
    }

    /// Writes the display if there is something new. The supply has to be on.
    async fn show(&mut self, anyway: bool) -> bool {
        let view = self.mind.view(&self.set);
        let picture = match PANEL {
            Panel::Square => screen::draw(self.set.name(), &view),
            Panel::Wide => screen::draw_wide(self.set.name(), &view),
        };
        if !anyway && !self.mind.stale(picture.hash()) {
            return true;
        }
        let shown = self.board.show(&picture).await.is_ok();
        if shown {
            self.mind.pictured(picture.hash());
        }
        shown
    }

    fn call(&mut self) {
        let call = self.mind.call(&self.set);
        if call.flash {
            self.board.flash(Colour::Red, 40);
        }
        if call.beep {
            self.board.beeps(2);
        }
    }

    fn answer(&mut self, beeps: u32) {
        if self.set.sound != 0 {
            self.board.beeps(beeps);
        }
        self.board.flash(Colour::Green, 150);
    }

    /// The button is down, or was when the chip woke. Sees to the display, too.
    async fn pressed(&mut self) {
        // the answer comes at once, before it is known how long the press will be
        self.answer(1);
        let from = Instant::now();
        let mut said = 0;
        while self.button.is_low() {
            let held = from.elapsed().as_millis();
            let level = (held >= HELD_WET) as u32 + (held >= HELD_DRY) as u32;
            if level > said {
                said = level;
                self.answer(1 + level);
            }
            if held > 20_000 {
                break; // something leans on it
            }
            Delay::new().delay_millis(20);
        }
        if said == 0 && self.again() {
            self.answer(1);
            self.share().await;
            return;
        }
        self.tick();
        match said {
            0 => self.mind.watered(),
            1 => {
                self.calibrate(Point::Wet).await;
            }
            _ => {
                self.calibrate(Point::Dry).await;
            }
        }
        self.round().await;
    }

    /// Is the button, now up, pressed once more at once?
    fn again(&self) -> bool {
        // contacts that chatter as they open are no second press
        Delay::new().delay_millis(30);
        let from = Instant::now();
        while from.elapsed() < TWICE {
            if self.button.is_low() {
                Delay::new().delay_millis(20);
                if self.button.is_low() {
                    return true;
                }
            }
            Delay::new().delay_millis(5);
        }
        false
    }

    async fn calibrate(&mut self, point: Point) -> Option<u16> {
        let mv = self.board.analog().0?;
        match point {
            Point::Dry => self.set.cal_dry = mv,
            Point::Wet => self.set.cal_wet = mv,
        }
        self.mind.calibrated();
        keep::keep(&mut self.store, &self.set).await.then_some(mv)
    }

    fn print(&self, r: &Reading, to: &mut Reply<'_>) {
        fn one<T: core::fmt::Display>(to: &mut Reply<'_>, name: &str, v: Option<T>, unit: &str) {
            let _ = match v {
                Some(v) => writeln!(to, "{name} {v:.2} {unit}"),
                None => writeln!(to, "{name} -"),
            };
        }
        one(to, "soil_mv", r.soil_mv.map(|v| v as f32), "mV");
        one(to, "moisture", r.soil_mv.and_then(|v| self.set.moisture(v)), "%");
        one(to, "soil", r.soil, "C");
        one(to, "air", r.air, "C");
        one(to, "humidity", r.humidity, "%RH");
        one(to, "light", r.lux, "lux");
        match r.field {
            Some([x, y, z]) => {
                let _ = writeln!(to, "field {x} {y} {z} mG");
            }
            None => to.text("field -\n"),
        }
        one(to, "battery", r.battery_mv.map(|v| v as f32), "mV");
    }

    /// Off until something is due or the button is pressed.
    fn sleep(mut self, lpwr: esp_hal::peripherals::LPWR<'static>) -> ! {
        self.board.supply(false);
        // a finger still on the button would wake it at once
        let from = Instant::now();
        while self.button.is_low() && from.elapsed() < Duration::from_secs(30) {
            Delay::new().delay_millis(20);
        }
        self.tick();
        let seconds = self.mind.next(&self.set);
        keep::set_falls(0);
        self.rest(lpwr, seconds)
    }

    fn rest(mut self, lpwr: esp_hal::peripherals::LPWR<'static>, seconds: u32) -> ! {
        let mut low_power = LowPower::new(lpwr);
        low_power.set_wakeup_deadline(Instant::now() + Duration::from_secs(seconds as u64));
        // a button that something leans on, or a short to ground, does not keep it awake: the clock alone wakes it
        if self.button.is_high() {
            self.button.listen(Event::LowLevel);
            let _ = self.button.apply_wakeup_config(&WakeupConfig::default().with_low_power_path(true));
        }
        low_power.sleep_deep_with_rejection(RtcSleepConfig::deep());
        // refused: the button went down in the last moment. A new start sees to it
        esp_hal::system::software_reset()
    }
}

impl Device for Pot {
    async fn command(&mut self, line: &str, reply: &mut Reply<'_>) -> bool {
        self.rtc.rwdt.feed();
        if is_cmd(line, "read").is_some() {
            let r = self.round().await;
            self.print(&r, reply);
        } else if is_cmd(line, "plant").is_some() {
            let v = self.mind.view(&self.set);
            let _ = writeln!(reply, "{:?}, {:?}, sun {:?}", v.message, v.note, v.sun);
            if let Some(h) = self.mind.hours_left(&self.set) {
                let _ = writeln!(reply, "dry in {h:.0} h");
            }
            if let (Some(now), usual) = self.mind.drying() {
                let _ = write!(reply, "dries {now:.1} % a day");
                let _ = match usual {
                    Some(usual) => writeln!(reply, ", usually {usual:.1}"),
                    None => writeln!(reply),
                };
            }
            if let Some(l) = self.mind.daily_light() {
                let _ = writeln!(reply, "light of 24 h {l} lux h");
            }
        } else if let Some(a) = is_cmd(line, "set") {
            self.set_command(a, reply).await;
        } else if let Some(a) = is_cmd(line, "cal") {
            let point = match a {
                Some("dry") => Point::Dry,
                Some("wet") => Point::Wet,
                _ => {
                    reply.text("error: ++cal dry or ++cal wet\n");
                    return true;
                }
            };
            match self.calibrate(point).await {
                Some(mv) => {
                    let _ = writeln!(reply, "ok, {mv} mV");
                }
                None => reply.text("error: not measured, or not stored\n"),
            }
        } else if is_cmd(line, "watered").is_some() {
            self.tick();
            self.mind.watered();
            reply.text("ok\n");
        } else if is_cmd(line, "show").is_some() {
            self.board.supply(true);
            Delay::new().delay_millis(20);
            let shown = self.show(true).await;
            self.board.supply(false);
            reply.text(if shown { "ok\n" } else { "error: the display does not answer\n" });
        } else if is_cmd(line, "code").is_some() {
            let (link, shown) = self.share().await;
            let _ = writeln!(reply, "{link}");
            reply.text(if shown { "ok\n" } else { "error: the display does not answer\n" });
        } else if is_cmd(line, "beep").is_some() {
            self.board.beeps(2);
        } else if let Some(a) = is_cmd(line, "flash") {
            for (name, colour) in [("red", Colour::Red), ("green", Colour::Green), ("blue", Colour::Blue)] {
                if a.is_none() || a == Some(name) {
                    self.board.flash(colour, 300);
                }
            }
        } else {
            return false;
        }
        true
    }

    fn help(&self) -> &str {
        "++read (measure, and show if changed)  ++plant (what it makes of it)  ++set [name [value]]\n\
         ++cal dry|wet (the soil as it is now is 0 % | 100 %)  ++watered  ++show\n\
         ++code (the link to its page, and as a code on the display)  ++beep  ++flash [red|green|blue]\n"
    }
}

impl Pot {
    async fn set_command(&mut self, args: Option<&str>, reply: &mut Reply<'_>) {
        let Some(args) = args else {
            for (key, what) in KEYS {
                let _ = write!(reply, "{key} = ");
                let _ = self.set.get(key, reply);
                let _ = writeln!(reply, "   ({what})");
            }
            return;
        };
        let Some((key, value)) = args.split_once(' ') else {
            match self.set.get(args, reply) {
                Ok(true) => reply.text("\n"),
                _ => reply.text("error: no such setting\n"),
            }
            return;
        };
        if let Err(e) = self.set.set(key, value) {
            let _ = writeln!(reply, "error: {e}");
            return;
        }
        if key.starts_with("cal_") {
            self.mind.calibrated();
        }
        reply.text(if keep::keep(&mut self.store, &self.set).await { "ok\n" } else { "error: not stored\n" });
    }
}

struct Chip;
impl Platform for Chip {
    fn uid(&self, out: &mut [u8; 16]) -> usize {
        out[..6].copy_from_slice(esp_hal::efuse::base_mac_address().as_bytes());
        6
    }
    fn reboot(&mut self) {
        esp_hal::system::software_reset()
    }
    fn ms(&self) -> Option<u32> {
        Some(Instant::now().duration_since_epoch().as_millis() as u32)
    }
}

struct Out<'a>(&'a mut UsbSerialJtag<'static, esp_hal::Blocking>);
impl Sink for Out<'_> {
    /// Gives up on a computer that has stopped reading.
    fn out(&mut self, data: &[u8]) {
        let from = Instant::now();
        let mut left = data;
        while !left.is_empty() && from.elapsed() < Duration::from_millis(500) {
            if self.0.write_ready() {
                match self.0.write(left) {
                    Ok(n) => left = &left[n..],
                    Err(_) => return,
                }
            }
        }
        self.0.try_flush();
    }
}

/// Is there a computer on the port? One sends a start of frame every millisecond; a charger or no cable sends none.
fn computer() -> bool {
    let frame = || USB_DEVICE::regs().fram_num().read().sof_frame_index().bits();
    let first = frame();
    Delay::new().delay_millis(3);
    frame() != first
}

/// Runs a future whose every wait is a wait in place.
fn run<F: Future>(f: F) -> F::Output {
    let mut f = core::pin::pin!(f);
    let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
    loop {
        if let core::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

#[esp_hal::main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::_80MHz));
    let mut rtc = Rtc::new(p.RTC_TIMER);
    rtc.rwdt.set_timeout(RwdtStage::Stage0, DOG);
    rtc.rwdt.enable();

    let board = Board {
        adc: p.ADC1,
        ledc: p.LEDC,
        i2c: p.I2C0,
        spi: p.SPI2,
        adc_moist: p.GPIO0,
        adc_vbat: p.GPIO1,
        per_en_n: high(p.GPIO3),
        buzz_a: low(p.GPIO4),
        buzz_b: low(p.GPIO5),
        sda: p.GPIO6,
        scl: p.GPIO7,
        moist_drv: p.GPIO14,
        red: low(p.GPIO15),
        green: low(p.GPIO20),
        blue: low(p.GPIO17),
        ep_sda: p.GPIO18,
        ep_scl: p.GPIO19,
        ep_cs: p.GPIO16,
        ep_dc: p.GPIO21,
        ep_res: p.GPIO22,
        ep_busy: p.GPIO23,
    };
    // the board has a 100 kΩ pull-up of its own; the chip's is for a bare module on the desk
    let button = Input::new(p.GPIO2, InputConfig::default().with_pull(Pull::Up));
    let clock = rtc.time_since_power_up().as_secs() as u32;
    let mut store = Store::new(keep::Area(esp_storage::FlashStorage::new(p.FLASH))).ok();
    let set = run(keep::settings(&mut store));
    let mut pot = Pot { mind: keep::wake(clock), board, button, rtc, clock, set, store };

    let why = reset_reason(Cpu::ProCpu);
    let fell = !matches!(
        why,
        Some(
            SocResetReason::ChipPowerOn
                | SocResetReason::CoreDeepSleep
                | SocResetReason::CoreSw
                | SocResetReason::CoreUsbUart
                | SocResetReason::CoreUsbJtag
        )
    );
    // a panic restarts as CoreSw, and has counted itself
    let falls = keep::falls() + fell as u32;
    keep::set_falls(falls);
    let woken = why == Some(SocResetReason::CoreDeepSleep);
    let button = pot.button.is_low() || (woken && pot.button.caused_wakeup());
    if falls >= FALLS && !button {
        // something is wrong every time: not at the cost of the cells. The button tries again at once
        keep::set_falls(FALLS - 1);
        pot.rest(p.LPWR, 3600);
    }

    if woken && !button && pot.mind.due(&pot.set) == Wake::Beacon {
        let lux = run(pot.board.look());
        pot.mind.saw(lux, &pot.set);
        pot.call();
        pot.sleep(p.LPWR);
    }

    // a computer needs up to a second to notice the port; it is measured meanwhile
    let mut usb = UsbSerialJtag::new(p.USB_DEVICE, p.GPIO13, p.GPIO12, Default::default()).unwrap();
    if button {
        run(pot.pressed());
    } else {
        run(pot.round());
    }

    if !woken || button {
        let from = Instant::now();
        while !computer() && from.elapsed() < Duration::from_secs(2) {}
    }
    if computer() {
        let mut craft = Craft::new(INFO, Chip, pot);
        let mut lines = Lines::<512>::new(true);
        let mut gone = 0;
        // a second without a computer ends it
        while gone < 300 {
            let mut bytes = [0; 64];
            let n = usb.read_buffered(&mut bytes).unwrap_or(0);
            for &c in &bytes[..n] {
                run(craft.feed(&mut lines, c, &mut Out(&mut usb)));
            }
            gone = if n > 0 || computer() { 0 } else { gone + 1 };
            let pot = &mut craft.device;
            pot.tick();
            if pot.button.is_low() {
                run(pot.pressed());
            } else if pot.mind.due(&pot.set) == Wake::Measure {
                run(pot.round());
            }
        }
        pot = craft.device;
    }
    pot.sleep(p.LPWR)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    keep::set_falls(keep::falls() + 1);
    esp_hal::system::software_reset()
}
