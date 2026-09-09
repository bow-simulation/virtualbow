// Writes example limbs to STEP files, for manual inspection in CAD or FEM software
//
//     cargo run -p virtualbow_exp --example export_limb -- [directory]
//
// Two files are written: a limb whose layers all span its whole length, and one that
// exercises every way in which a layer can begin and end.

use std::path::Path;
use std::process::ExitCode;

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::BowModel;
use virtualbow_exp::examples::{simple_limb, tapered_limb};
use virtualbow_exp::mesh::LimbMesh;
use virtualbow_exp::step::limb::convert_to_step;

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn export(model: &BowModel, path: &Path) -> Result<(), String> {
    let geometry = LimbGeometry::new(model).map_err(|e| format!("Failed to evaluate the bow geometry: {e}"))?;
    let mesh = LimbMesh::from_geometry(&geometry, TOLERANCE).map_err(|e| format!("Failed to discretize the limb: {e}"))?;

    let step = convert_to_step(&mesh, "Limb", "VirtualBow", "2026-09-08T12:00:00")
        .map_err(|e| format!("Failed to convert the limb geometry: {e}"))?;

    step.save(path).map_err(|e| e.to_string())?;

    println!("{} ({} sections)", path.display(), mesh.sections().len());
    for layer in mesh.layers() {
        let caps = match (layer.capped_start, layer.capped_end) {
            (true, true) => "capped at both ends",
            (true, false) => "tapers out",
            (false, true) => "tapers in",
            (false, false) => "tapers in and out",
        };

        println!("    {:<10} sections {:>3}..{:<3} {}", layer.name, layer.sections.start, layer.sections.end, caps);
    }

    Ok(())
}

fn main() -> ExitCode {
    let directory = std::env::args().nth(1).unwrap_or_else(|| String::from("."));
    let directory = Path::new(&directory);

    let result = export(&simple_limb(), &directory.join("limb.step"))
        .and_then(|()| export(&tapered_limb(), &directory.join("limb_tapered.step")));

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
