// Writes example limbs to STEP, OBJ and STL files, for manual inspection in CAD, FEM or
// mesh software
//
//     cargo run -p virtualbow_exp --example export_limb -- [directory]
//
// Two limbs are written in each format: one whose layers all span its whole length, and
// one that exercises every way in which a layer can begin and end.

use std::path::Path;

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::BowModel;
use virtualbow_exp::examples::{simple_limb, tapered_limb};
use virtualbow_exp::sampling::SampledLimbGeometry;
use virtualbow_exp::mesh::TriangleMesh;
use virtualbow_exp::obj;
use virtualbow_exp::step::limb::convert_to_step;
use virtualbow_exp::stl;

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn export(model: &BowModel, directory: &Path, name: &str) {
    let geometry = LimbGeometry::new(model).unwrap();
    let limb = SampledLimbGeometry::new(&geometry, TOLERANCE);

    // Exact geometry, one solid per layer
    let step = convert_to_step(&limb, "Limb", "VirtualBow", "2026-09-08T12:00:00").unwrap();
    step.save(directory.join(format!("{name}.step"))).unwrap();

    // Triangulated geometry, one object per layer, with the materials in a second file
    let mesh = TriangleMesh::new(&limb);
    obj::save(&mesh, directory.join(format!("{name}.obj"))).unwrap();

    // The same limb as a single watertight solid, since the format carries neither
    // names nor colours to tell the layers apart with
    let shell = TriangleMesh::shell(&limb);
    stl::save(&shell, "Limb", directory.join(format!("{name}.stl"))).unwrap();
}

fn main() {
    let directory = std::env::args().nth(1).unwrap_or_else(|| String::from("."));
    let directory = Path::new(&directory);

    export(&simple_limb(), directory, "limb_simple");
    export(&tapered_limb(), directory, "limb_tapered");
}
