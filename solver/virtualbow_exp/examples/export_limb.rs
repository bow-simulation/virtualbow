// Writes the example limb to a STEP file, for manual inspection in CAD or FEM software
//
//     cargo run -p virtualbow_exp --example export_limb -- limb.step

use std::process::ExitCode;
use virtualbow_exp::step::limb::{convert_to_step, LimbData};

fn main() -> ExitCode {
    let path = std::env::args().nth(1).unwrap_or_else(|| String::from("limb.step"));

    let limb = LimbData::example();
    let step = match convert_to_step(&limb, "Limb", "VirtualBow", "2026-09-05T12:00:00") {
        Ok(step) => step,
        Err(e) => {
            eprintln!("Failed to convert the limb geometry: {e}");
            return ExitCode::FAILURE;
        }
    };

    match step.save(&path) {
        Ok(()) => {
            println!("Wrote {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
