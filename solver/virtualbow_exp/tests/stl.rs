// Checks the STL export by reading the file back and comparing it with the mesh it was
// written from

use std::collections::HashMap;
use std::path::Path;

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::BowModel;
use virtualbow_exp::sampling::SampledLimbGeometry;
use virtualbow_exp::mesh::TriangleMesh;
use virtualbow_exp::stl::{save, write_stl};

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn shell_of(model: &BowModel) -> TriangleMesh {
    let geometry = LimbGeometry::new(model).expect("The example model is valid");
    TriangleMesh::shell(&SampledLimbGeometry::new(&geometry, TOLERANCE))
}

fn simple() -> TriangleMesh {
    shell_of(&virtualbow_exp::examples::simple_limb())
}

fn tapered() -> TriangleMesh {
    shell_of(&virtualbow_exp::examples::tapered_limb())
}

fn written(mesh: &TriangleMesh, name: &str) -> String {
    let mut bytes = Vec::new();
    write_stl(mesh, name, &mut bytes).expect("Writing to a vector can't fail");

    String::from_utf8(bytes).expect("Output is valid UTF-8")
}

// One triangle as it was read back
struct Facet {
    normal: [f64; 3],
    corners: [[f64; 3]; 3],
}

fn numbers(text: &str) -> [f64; 3] {
    let values: Vec<f64> = text.split_whitespace()
        .map(|value| value.parse().expect("A coordinate is a number"))
        .collect();

    values.try_into().expect("A vector has three components")
}

fn parse(text: &str) -> Vec<Facet> {
    let mut facets = Vec::new();
    let mut normal = [0.0; 3];
    let mut corners: Vec<[f64; 3]> = Vec::new();

    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("facet normal ") {
            normal = numbers(rest);
            corners.clear();
        }
        else if let Some(rest) = line.strip_prefix("vertex ") {
            corners.push(numbers(rest));
        }
        else if line == "endfacet" {
            let corners = std::mem::take(&mut corners);
            facets.push(Facet { normal, corners: corners.try_into().expect("A facet has three corners") });
        }
    }

    facets
}

#[test]
fn test_the_solid_is_named_and_closed() {
    // The name is the one thing the text form carries that the binary form cannot, and
    // is the reason for writing text at all
    for mesh in [simple(), tapered()] {
        let text = written(&mesh, "Limb");

        assert!(text.starts_with("solid Limb\n"), "The file does not open with the named solid");
        assert!(text.trim_end().ends_with("endsolid Limb"), "The file does not close the solid");
    }
}

#[test]
fn test_every_triangle_is_written_exactly() {
    // The text form holds the full precision of the mesh, unlike the binary form, which
    // stores single precision
    for mesh in [simple(), tapered()] {
        let facets = parse(&written(&mesh, "Limb"));
        assert_eq!(facets.len(), mesh.triangles().len());

        for (facet, corners) in facets.iter().zip(mesh.triangles()) {
            let expected = corners.map(|i| mesh.vertices()[i as usize].position);

            for (corner, position) in facet.corners.iter().zip(expected) {
                assert_eq!(*corner, *position.as_slice(), "A corner differs from the mesh");
            }
        }
    }
}

#[test]
fn test_facet_normals_follow_the_winding() {
    // A reader may trust either the stored normal or the order of the corners, so the
    // two have to say the same thing
    for mesh in [simple(), tapered()] {
        for (index, facet) in parse(&written(&mesh, "Limb")).iter().enumerate() {
            let corner = |k: usize| nalgebra::Vector3::from(facet.corners[k]);
            let from_winding = (corner(1) - corner(0)).cross(&(corner(2) - corner(0)));

            let stored = nalgebra::Vector3::from(facet.normal);
            assert!((stored.norm() - 1.0).abs() < 1e-12, "Facet {index} has a normal of length {}", stored.norm());

            let cosine = stored.dot(&from_winding)/from_winding.norm();
            assert!(cosine > 1.0 - 1e-9, "Facet {index} stores a normal that disagrees with its winding");
        }
    }
}

#[test]
fn test_the_written_solid_is_watertight() {
    // This is why the shell exists: with the layers meshed separately, an edge on an
    // interface belongs to four triangles and a slicer has no single inside to fill
    for mesh in [simple(), tapered()] {
        let facets = parse(&written(&mesh, "Limb"));

        // Corners are compared as they were written, so that this checks the file
        // rather than the mesh it came from
        let mut edges: HashMap<([u64; 3], [u64; 3]), i32> = HashMap::new();
        let key = |corner: [f64; 3]| corner.map(f64::to_bits);

        for facet in &facets {
            let [a, b, c] = facet.corners.map(key);

            for (from, to) in [(a, b), (b, c), (c, a)] {
                // Counting the two directions of an edge against each other leaves
                // nothing behind for a closed and consistently oriented surface
                let (edge, delta) = if from <= to { ((from, to), 1) } else { ((to, from), -1) };
                *edges.entry(edge).or_default() += delta;
            }
        }

        let unmatched = edges.values().filter(|&&count| count != 0).count();
        assert_eq!(unmatched, 0, "The solid has {unmatched} unmatched edges");
    }
}

#[test]
fn test_names_cannot_break_the_file() {
    // The name runs to the end of its line, so a line break inside it would cut the
    // file in two. Spaces are fine and are kept.
    let text = written(&simple(), "Bob's Bow\nsolid Intruder");

    assert!(text.starts_with("solid Bob's Bow solid Intruder\n"), "Unexpected first line: {:?}", text.lines().next());
    assert_eq!(text.lines().filter(|line| line.starts_with("solid ")).count(), 1);
}

#[test]
fn test_saving_writes_the_file() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("limb_export_test.stl");
    let mesh = simple();

    save(&mesh, "Limb", &path).expect("The file is written");

    let text = std::fs::read_to_string(&path).expect("The file exists");
    assert_eq!(parse(&text).len(), mesh.triangles().len());
}
