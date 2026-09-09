// Checks the discretization of the limb geometry into a LimbMesh

use nalgebra::vector;
use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer};
use virtualbow_exp::mesh::{LimbMesh, MeshLayer, MeshSection, Point, LEFT, RIGHT};
use virtualbow_exp::step::limb::convert_to_step;

const TOLERANCE: f64 = 1e-5;

fn example_model() -> BowModel {
    virtualbow_exp::examples::simple_limb()
}

fn mesh_of(model: &BowModel) -> LimbMesh {
    let geometry = LimbGeometry::new(model).expect("The model is valid");
    LimbMesh::from_geometry(&geometry, TOLERANCE).expect("The geometry meshes")
}

#[test]
fn test_structure() {
    let mesh = mesh_of(&example_model());

    // Three layers produce four boundaries, and every section has to agree
    assert_eq!(mesh.layers().len(), 3);
    assert_eq!(mesh.n_boundaries(), 4);
    assert!(mesh.sections().iter().all(|section| section.bounds.len() == 4));

    // The positions run from zero to one and are strictly increasing
    assert_eq!(mesh.sections().first().unwrap().n, 0.0);
    assert_eq!(mesh.sections().last().unwrap().n, 1.0);
    assert!(mesh.sections().windows(2).all(|w| w[0].n < w[1].n));

    // Arc length follows from the normalized position and the profile length
    assert_eq!(mesh.arc_length(0), 0.0);
    assert_eq!(mesh.arc_length(mesh.sections().len() - 1), mesh.length());
    assert!((mesh.length() - 0.8).abs() < 1e-12, "Profile length is {}", mesh.length());
}

#[test]
fn test_layer_properties_are_carried_over() {
    let mesh = mesh_of(&example_model());

    let names: Vec<&str> = mesh.layers().iter().map(|l| l.name.as_str()).collect();
    let materials: Vec<&str> = mesh.layers().iter().map(|l| l.material.as_str()).collect();

    assert_eq!(names, ["Back", "Core", "Belly"]);
    assert_eq!(materials, ["Glass Fibre", "Maple", "Bamboo"]);

    // Glass Fibre is #1f6fd0 in the model
    let colour = mesh.layers()[0].colour;
    assert!((colour[0] - 0x1f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[1] - 0x6f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[2] - 0xd0 as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
}

#[test]
fn test_breakpoints_are_hit_exactly() {
    // The transition between the two profile segments is at 0.3 of the total length
    let mesh = mesh_of(&example_model());
    let positions: Vec<f64> = mesh.sections().iter().map(|s| s.n).collect();

    let transition: f64 = 0.3/0.8;
    assert!(
        positions.iter().any(|&n| (n - transition).abs() < 1e-12),
        "The profile segment transition at {transition} is not among the sections"
    );
}

#[test]
fn test_refinement_follows_the_curvature() {
    // The straight first segment needs far fewer sections than the curved second one,
    // even though it covers a comparable part of the limb
    let mesh = mesh_of(&example_model());
    let transition: f64 = 0.3/0.8;

    let straight = mesh.sections().iter().filter(|s| s.n < transition).count();
    let curved = mesh.sections().iter().filter(|s| s.n > transition).count();

    assert!(curved > 4*straight, "{straight} sections on the straight part, {curved} on the curved part");
}

#[test]
fn test_exactly_straight_limb_still_has_enough_sections() {
    // The stock example is a straight profile with a linear width and height, which is
    // reproduced exactly by its two end sections. The interpolation along the limb
    // still needs a minimum number of points to work with.
    let mesh = mesh_of(&BowModel::example());

    assert!(mesh.sections().len() >= 4, "Only {} sections", mesh.sections().len());
    assert_eq!(mesh.sections().first().unwrap().n, 0.0);
    assert_eq!(mesh.sections().last().unwrap().n, 1.0);

    // And it still converts
    assert!(convert_to_step(&mesh, "Limb", "VirtualBow", "2026-09-08T12:00:00").is_ok());
}

#[test]
fn test_layer_extents_are_found_exactly() {
    // The control points of a layer height distribution are carried into the sections
    // unchanged, so a layer extent lands on a section with no rounding at all
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let mesh = mesh_of(&model);
    let core = &mesh.layers()[1];

    assert_eq!(mesh.sections()[core.sections.end - 1].n, 0.6);
    assert!(mesh.sections()[core.sections.end].n > 0.6);
}

#[test]
fn test_nearly_coincident_breakpoints_are_merged() {
    // The profile segment transition is computed as a ratio of arc lengths, so a layer
    // that is meant to begin there can miss it by a unit in the last place. Keeping both
    // would place two sections almost on top of each other.
    let transition: f64 = 0.3/0.8;
    let nudged = f64::from_bits(transition.to_bits() + 1);
    assert_ne!(nudged, transition, "The nudged position must differ");

    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [nudged, 0.008], [1.0, 0.006]]));

    let mesh = mesh_of(&model);

    let near: Vec<f64> = mesh.sections().iter().map(|s| s.n).filter(|n| (n - transition).abs() < 1e-9).collect();
    assert_eq!(near.len(), 1, "Expected one section near the transition, got {near:?}");

    // And no two sections end up pathologically close anywhere
    for pair in mesh.sections().windows(2) {
        assert!(pair[1].n - pair[0].n > 1e-9, "Sections at {} and {} are nearly coincident", pair[0].n, pair[1].n);
    }
}

#[test]
fn test_tolerance_controls_the_resolution() {
    let model = example_model();
    let coarse = mesh_of(&model).sections().len();

    let geometry = LimbGeometry::new(&model).unwrap();
    let fine = LimbMesh::from_geometry(&geometry, TOLERANCE/100.0).unwrap().sections().len();

    assert!(fine > coarse, "{fine} sections at the finer tolerance, {coarse} at the coarser one");
}

#[test]
fn test_full_layers_span_all_sections() {
    let mesh = mesh_of(&example_model());
    let all = 0..mesh.sections().len();

    for layer in mesh.layers() {
        assert_eq!(layer.sections, all, "Layer {} does not span the limb", layer.name);
    }

    // The outermost layers are the first and last one everywhere
    for section in 0..mesh.sections().len() {
        assert_eq!(mesh.back_layer(section), Some(0));
        assert_eq!(mesh.belly_layer(section), Some(2));
    }
}

#[test]
fn test_tapered_layer_extent() {
    // A layer whose height table ends at zero before the tip is absent from there on
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let mesh = mesh_of(&model);
    let sections = mesh.sections();

    let core = &mesh.layers()[1];
    assert_eq!(core.sections.start, 0);
    assert!(core.sections.end < sections.len());

    // The extent ends exactly at the last control point of the height distribution
    assert_eq!(sections[core.sections.end - 1].n, 0.6);

    // Beyond that the core is gone and the belly layer touches the back layer
    let beyond = core.sections.end;
    assert_eq!(mesh.back_layer(beyond), Some(0));
    assert_eq!(mesh.belly_layer(beyond), Some(2));
    assert_eq!(sections[beyond].bounds[1], sections[beyond].bounds[2]);
}

#[test]
fn test_cap_rule() {
    // A layer only needs a cap where it reaches the end of the limb
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let mesh = mesh_of(&model);

    assert!(mesh.needs_start_cap(1));
    assert!(!mesh.needs_end_cap(1), "The tapered layer must not be capped where it runs out");

    assert!(mesh.needs_start_cap(0) && mesh.needs_end_cap(0));
    assert!(mesh.needs_start_cap(2) && mesh.needs_end_cap(2));
}

#[test]
fn test_layers_cannot_start_or_end_discontinuously() {
    // The extent rule relies on this: a height distribution whose control points don't
    // reach the ends of the limb must have a height of zero there, so a layer either
    // extends to the end of the limb or tapers out
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.4, 0.010], [1.0, 0.006]]));
    assert!(LimbGeometry::new(&model).is_err(), "A layer must not start at a nonzero height");

    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.006]]));
    assert!(LimbGeometry::new(&model).is_err(), "A layer must not end at a nonzero height");
}

#[test]
fn test_boundaries_are_ordered_and_sides_are_symmetric() {
    let mesh = mesh_of(&example_model());

    for section in mesh.sections() {
        // Boundaries run from the back to the belly, so the offset decreases
        for pair in section.bounds.windows(2) {
            let back = pair[0][LEFT];
            let belly = pair[1][LEFT];
            assert!(belly.y <= back.y + 1e-12, "Boundaries are not ordered at n = {}", section.n);
        }

        // The two sides differ only in the sign of their z coordinate
        for bound in &section.bounds {
            assert_eq!(bound[LEFT].x, bound[RIGHT].x);
            assert_eq!(bound[LEFT].y, bound[RIGHT].y);
            assert_eq!(bound[LEFT].z, -bound[RIGHT].z);
            assert!(bound[LEFT].z > 0.0, "The width vanishes at n = {}", section.n);
        }
    }
}

#[test]
fn test_invalid_meshes_are_rejected() {
    let layer = || MeshLayer {
        name: String::from("Layer"),
        material: String::from("Wood"),
        colour: [1.0, 0.0, 0.0],
        sections: 0..10,
        capped_start: true,
        capped_end: true,
    };

    let section = |boundaries: usize| MeshSection {
        n: 0.0,
        bounds: vec![[Point::zeros(), vector![0.0, 0.0, -1.0]]; boundaries],
    };

    // Too few sections for a cubic interpolation along the limb
    assert!(LimbMesh::new(1.0, vec![section(2); 3], vec![layer()]).is_err());

    // No layers at all
    assert!(LimbMesh::new(1.0, vec![section(1); 10], vec![]).is_err());

    // A section that disagrees with the number of layers
    let mut sections = vec![section(3); 10];
    sections[4] = section(2);
    assert!(LimbMesh::new(1.0, sections, vec![layer(), layer()]).is_err());

    // Layer extent reaching beyond the sections
    let mut beyond = layer();
    beyond.sections = 0..11;
    assert!(LimbMesh::new(1.0, vec![section(2); 10], vec![beyond]).is_err());

    // A consistent mesh is accepted
    assert!(LimbMesh::new(1.0, vec![section(2); 10], vec![layer()]).is_ok());
}
