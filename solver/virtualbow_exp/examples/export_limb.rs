// Writes example limbs to STEP files, for manual inspection in CAD or FEM software
//
//     cargo run -p virtualbow_exp --example export_limb -- [directory]
//
// Two files are written: a limb whose layers all span its whole length, and one that
// exercises every way in which a layer can begin and end.

use std::path::Path;

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::BowModel;
use virtualbow_exp::examples::{simple_limb, tapered_limb};
use virtualbow_exp::loft::LimbLoft;
use virtualbow_exp::step::limb::convert_to_step;

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn export_step(model: &BowModel, path: &Path) {
    let geometry = LimbGeometry::new(model).unwrap();
    let loft = LimbLoft::from_geometry(&geometry, TOLERANCE);
    let step = convert_to_step(&loft, "Limb", "VirtualBow", "2026-09-08T12:00:00").unwrap();
    step.save(path).unwrap();
}

fn main() {
    let directory = std::env::args().nth(1).unwrap_or_else(|| String::from("."));
    let directory = Path::new(&directory);

    export_step(&simple_limb(), &directory.join("limb_simple.step"));
    export_step(&tapered_limb(), &directory.join("limb_tapered.step"));
}
