// Checks the discretization of the limb geometry into a LimbLoft

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer};
use virtualbow_exp::loft::{LimbLoft, LEFT, RIGHT};
use virtualbow_exp::step::limb::convert_to_step;

const TOLERANCE: f64 = 1e-5;

fn example_model() -> BowModel {
    virtualbow_exp::examples::simple_limb()
}

fn loft_of(model: &BowModel) -> LimbLoft {
    let geometry = LimbGeometry::new(model).expect("The model is valid");
    LimbLoft::from_geometry(&geometry, TOLERANCE)
}

#[test]
fn test_structure() {
    let loft = loft_of(&example_model());

    // Three layers produce four boundaries, and every section has to agree
    assert_eq!(loft.layers().len(), 3);
    assert!(loft.sections().iter().all(|section| section.bounds.len() == 4));

    // The positions run from zero to one and are strictly increasing
    assert_eq!(loft.sections().first().unwrap().eta, 0.0);
    assert_eq!(loft.sections().last().unwrap().eta, 1.0);
    assert!(loft.sections().windows(2).all(|w| w[0].eta < w[1].eta));
}

#[test]
fn test_layer_properties_are_carried_over() {
    let loft = loft_of(&example_model());

    let names: Vec<&str> = loft.layers().iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Back", "Core", "Belly"]);

    // Glass Fibre is #1f6fd0 in the model
    let colour = loft.layers()[0].colour;
    assert!((colour[0] - 0x1f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[1] - 0x6f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[2] - 0xd0 as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
}

#[test]
fn test_breakpoints_are_hit_exactly() {
    // The transition between the two profile segments is at 0.3 of the total length
    let loft = loft_of(&example_model());
    let positions: Vec<f64> = loft.sections().iter().map(|s| s.eta).collect();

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
    let loft = loft_of(&example_model());
    let transition: f64 = 0.3/0.8;

    let straight = loft.sections().iter().filter(|s| s.eta < transition).count();
    let curved = loft.sections().iter().filter(|s| s.eta > transition).count();

    assert!(curved > 4*straight, "{straight} sections on the straight part, {curved} on the curved part");
}

#[test]
fn test_exactly_straight_limb_still_has_enough_sections() {
    // The stock example is a straight profile with a linear width and height, which is
    // reproduced exactly by its two end sections. The interpolation along the limb
    // still needs a minimum number of points to work with.
    let loft = loft_of(&BowModel::example());

    assert!(loft.sections().len() >= 4, "Only {} sections", loft.sections().len());
    assert_eq!(loft.sections().first().unwrap().eta, 0.0);
    assert_eq!(loft.sections().last().unwrap().eta, 1.0);

    // And it still converts
    assert!(convert_to_step(&loft, "Limb", "VirtualBow", "2026-09-08T12:00:00").is_ok());
}

#[test]
fn test_layer_extents_are_found_exactly() {
    // The control points of a layer height distribution are carried into the sections
    // unchanged, so a layer extent lands on a section with no rounding at all
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let loft = loft_of(&model);
    let core = &loft.layers()[1];

    assert_eq!(loft.sections()[core.range.end - 1].eta, 0.6);
    assert!(loft.sections()[core.range.end].eta > 0.6);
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

    let loft = loft_of(&model);

    let near: Vec<f64> = loft.sections().iter().map(|s| s.eta).filter(|n| (n - transition).abs() < 1e-9).collect();
    assert_eq!(near.len(), 1, "Expected one section near the transition, got {near:?}");

    // And no two sections end up pathologically close anywhere
    for pair in loft.sections().windows(2) {
        assert!(pair[1].eta - pair[0].eta > 1e-9, "Sections at {} and {} are nearly coincident", pair[0].eta, pair[1].eta);
    }
}

#[test]
fn test_tolerance_controls_the_resolution() {
    let model = example_model();
    let coarse = loft_of(&model).sections().len();

    let geometry = LimbGeometry::new(&model).unwrap();
    let fine = LimbLoft::from_geometry(&geometry, TOLERANCE/100.0).sections().len();

    assert!(fine > coarse, "{fine} sections at the finer tolerance, {coarse} at the coarser one");
}

#[test]
fn test_full_layers_span_all_sections() {
    let loft = loft_of(&example_model());
    let all = 0..loft.sections().len();

    for layer in loft.layers() {
        assert_eq!(layer.range, all, "Layer {} does not span the limb", layer.name);
    }

    // The outermost layers are the first and last one everywhere
    for section in 0..loft.sections().len() {
        assert_eq!(loft.back_layer(section), 0);
        assert_eq!(loft.belly_layer(section), 2);
    }
}

#[test]
fn test_tapered_layer_extent() {
    // A layer whose height table ends at zero before the tip is absent from there on
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let loft = loft_of(&model);
    let sections = loft.sections();

    let core = &loft.layers()[1];
    assert_eq!(core.range.start, 0);
    assert!(core.range.end < sections.len());

    // The extent ends exactly at the last control point of the height distribution
    assert_eq!(sections[core.range.end - 1].eta, 0.6);

    // Beyond that the core is gone and the belly layer touches the back layer
    let beyond = core.range.end;
    assert_eq!(loft.back_layer(beyond), 0);
    assert_eq!(loft.belly_layer(beyond), 2);
    assert_eq!(sections[beyond].bounds[1], sections[beyond].bounds[2]);
}

#[test]
fn test_cap_rule() {
    // A layer only needs a cap where it reaches the end of the limb
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let loft = loft_of(&model);

    assert!(!loft.layers()[1].tapered_start);
    assert!(loft.layers()[1].tapered_end, "The tapered layer must not be capped where it runs out");

    assert!(!loft.layers()[0].tapered_start && !loft.layers()[0].tapered_end);
    assert!(!loft.layers()[2].tapered_start && !loft.layers()[2].tapered_end);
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
    let loft = loft_of(&example_model());

    for section in loft.sections() {
        // Boundaries run from the back to the belly, so the offset decreases
        for pair in section.bounds.windows(2) {
            let back = pair[0][LEFT];
            let belly = pair[1][LEFT];
            assert!(belly.y <= back.y + 1e-12, "Boundaries are not ordered at n = {}", section.eta);
        }

        // The two sides differ only in the sign of their z coordinate
        for bound in &section.bounds {
            assert_eq!(bound[LEFT].x, bound[RIGHT].x);
            assert_eq!(bound[LEFT].y, bound[RIGHT].y);
            assert_eq!(bound[LEFT].z, -bound[RIGHT].z);
            assert!(bound[LEFT].z > 0.0, "The width vanishes at n = {}", section.eta);
        }
    }
}
