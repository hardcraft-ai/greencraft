// SPDX-License-Identifier: Apache-2.0
//! Draws the display in a few situations, as PBM pictures: cargo run --example screens -- FOLDER
use greencraft_core::mind::{Message, Mind, Note, Reading, Sun, View, HOUR};
use greencraft_core::screen::{draw, draw_code, draw_wide, Picture};
use greencraft_core::settings::Settings;
use greencraft_core::share::Link;
use std::io::Write;

fn main() -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder to write to"));
    let fine = View {
        message: Message::WaterIn(3), note: Note::Watered(4), thirsty: false, moisture: Some(48), dry: 25, wet: 85,
        air: Some(21), humidity: Some(45), sun: Sun::Fine, battery: Some(3),
    };
    let screens = [
        ("fine", "Monstera", fine),
        ("turn", "Monstera", View { message: Message::WaterTomorrow, note: Note::TurnPot, moisture: Some(31), battery: Some(2), ..fine }),
        ("water", "Monstera", View { message: Message::WaterNow, thirsty: true, note: Note::Watered(9), moisture: Some(19), ..fine }),
        ("light", "Peikonlehti", View { message: Message::SoilFine, note: Note::MoreLight, moisture: Some(100), humidity: Some(100), air: Some(-10), sun: Sun::Low, battery: None, ..fine }),
        ("dries", "Monstera", View { note: Note::DriesFast, ..fine }),
        ("batteries", "A name far too long for it", View { message: Message::NewBatteries, battery: Some(0), ..fine }),
        ("new", "My plant", View { message: Message::Calibrate, note: Note::None, moisture: None, sun: Sun::Unknown, ..fine }),
    ];
    for (file, name, view) in screens {
        save(&folder, file, &draw(name, &view))?;
        save(&folder, &format!("{file}-wide"), &draw_wide(name, &view))?;
    }

    // twelve made-up days of a pot, watered once, as the code a telephone reads
    let mut set = Settings::default();
    set.set_name("Äiti's Monstera");
    (set.cal_dry, set.cal_wet) = (2000, 1000);
    let mut mind = Mind::new();
    for hour in 0..12 * 24 {
        mind.slept(HOUR);
        let since = (hour + 60) % 200;
        let soil = 72.0 - 0.24 * since as f32;
        if since == 0 {
            mind.watered();
        }
        let r = Reading {
            soil_mv: Some((2000.0 - 10.0 * soil) as u16), soil: Some(20.0), air: Some(21.0), humidity: Some(45.0),
            lux: Some(if hour % 24 < 8 { 0.0 } else { 1400.0 }), field: Some([150, 20, -400]), battery_mv: Some(4200),
        };
        mind.measured(&r, &set);
    }
    let link = Link::of(&mind, &set);
    println!("{link}");
    let code = link.code().expect("room for it");
    save(&folder, "code", &draw_code(&code, false))?;
    save(&folder, "code-wide", &draw_code(&code, true))
}

fn save(folder: &std::path::Path, file: &str, p: &Picture) -> std::io::Result<()> {
    let mut f = std::fs::File::create(folder.join(file).with_extension("pbm"))?;
    writeln!(f, "P4\n{} {}", p.width(), p.height())?;
    f.write_all(&p.bytes().iter().map(|b| !b).collect::<Vec<_>>())
}
