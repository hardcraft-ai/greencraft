// SPDX-License-Identifier: Apache-2.0
//! Draws the display in a few situations, as PBM pictures: cargo run --example screens -- FOLDER
use greencraft_core::mind::{Message, Note, Sun, View};
use greencraft_core::screen::{draw, draw_wide};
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
        ("batteries", "A name far too long for it", View { message: Message::NewBatteries, battery: Some(0), ..fine }),
        ("new", "My plant", View { message: Message::Calibrate, note: Note::None, moisture: None, sun: Sun::Unknown, ..fine }),
    ];
    for (file, name, view) in screens {
        for (file, p) in [(file.to_string(), draw(name, &view)), (format!("{file}-wide"), draw_wide(name, &view))] {
            let mut f = std::fs::File::create(folder.join(file).with_extension("pbm"))?;
            writeln!(f, "P4\n{} {}", p.width(), p.height())?;
            f.write_all(&p.bytes().iter().map(|b| !b).collect::<Vec<_>>())?;
        }
    }
    Ok(())
}
