// Checks the discretization of the limb geometry into a SampledLimbGeometry

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer};
use virtualbow_exp::sampling::{SampledLimbGeometry, Surface, LEFT, RIGHT};
use virtualbow_exp::step::convert_to_step;

const TOLERANCE: f64 = 1e-5;

fn example_model() -> BowModel {
    virtualbow_exp::examples::simple_limb()
}

fn sampled(model: &BowModel) -> SampledLimbGeometry {
    let geometry = LimbGeometry::new(model).expect("The model is valid");
    SampledLimbGeometry::new(&geometry, TOLERANCE)
}

#[test]
fn test_structure() {
    let limb = sampled(&example_model());

    // Three layers produce four boundaries, and every section has to agree
    assert_eq!(limb.layers().len(), 3);
    assert!(limb.sections().iter().all(|section| section.boundaries.len() == 4));

    // The positions run from zero to one and are strictly increasing
    assert_eq!(limb.sections().first().unwrap().rel_length, 0.0);
    assert_eq!(limb.sections().last().unwrap().rel_length, 1.0);
    assert!(limb.sections().windows(2).all(|w| w[0].rel_length < w[1].rel_length));
}

#[test]
fn test_layer_properties_are_carried_over() {
    let limb = sampled(&example_model());

    let names: Vec<&str> = limb.layers().iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Back", "Core", "Belly"]);

    // Glass Fibre is #1f6fd0 in the model
    let colour = limb.layers()[0].colour;
    assert!((colour[0] - 0x1f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[1] - 0x6f as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
    assert!((colour[2] - 0xd0 as f64/255.0).abs() < 1e-12, "Unexpected colour {colour:?}");
}

#[test]
fn test_breakpoints_are_hit_exactly() {
    // The transition between the two profile segments is at 0.3 of the total length
    let limb = sampled(&example_model());
    let positions: Vec<f64> = limb.sections().iter().map(|s| s.rel_length).collect();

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
    let limb = sampled(&example_model());
    let transition: f64 = 0.3/0.8;

    let straight = limb.sections().iter().filter(|s| s.rel_length < transition).count();
    let curved = limb.sections().iter().filter(|s| s.rel_length > transition).count();

    assert!(curved > 4*straight, "{straight} sections on the straight part, {curved} on the curved part");
}

#[test]
fn test_exactly_straight_limb_still_has_enough_sections() {
    // The stock example is a straight profile with a linear width and height, which is
    // reproduced exactly by its two end sections. The interpolation along the limb
    // still needs a minimum number of points to work with.
    let limb = sampled(&BowModel::example());

    assert!(limb.sections().len() >= 4, "Only {} sections", limb.sections().len());
    assert_eq!(limb.sections().first().unwrap().rel_length, 0.0);
    assert_eq!(limb.sections().last().unwrap().rel_length, 1.0);

    // And it still converts
    assert!(convert_to_step(&limb, "Limb", "VirtualBow", "2026-09-08T12:00:00").is_ok());
}

#[test]
fn test_layer_extents_survive_merged_breakpoints() {
    // Breakpoints closer together than the sampling can tell apart become a single section.
    // A layer whose control point was merged into another one still has to begin at that
    // section, as here, where one layer starts at 0.1 + 0.2 and the other one exactly at 0.3.
    let mut model = example_model();
    model.section.layers = vec![
        Layer::new("Back", "Glass Fibre", Height::constant(0.002)),
        Layer::new("A", "Maple", Height::new(vec![[0.3, 0.0], [1.0, 0.004]])),
        Layer::new("B", "Bamboo", Height::new(vec![[0.1 + 0.2, 0.0], [1.0, 0.003]])),
    ];

    let limb = sampled(&model);

    // Both layers begin at the same section, where neither of them has any height yet
    let start = limb.layer_sections(1).start;
    assert_eq!(limb.layer_sections(2).start, start, "Layer B begins at a different section than layer A");

    let boundaries = &limb.sections()[start].boundaries;
    assert_eq!(boundaries[2], boundaries[3], "Layer B has a height where it begins");
}

#[test]
fn test_layer_extents_are_found_exactly() {
    // The control points of a layer height distribution are carried into the sections
    // unchanged, so a layer extent lands on a section with no rounding at all
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let limb = sampled(&model);
    let core = limb.layer_sections(1);

    assert_eq!(limb.sections()[core.end - 1].rel_length, 0.6);
    assert!(limb.sections()[core.end].rel_length > 0.6);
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

    let limb = sampled(&model);

    let near: Vec<f64> = limb.sections().iter().map(|s| s.rel_length).filter(|n| (n - transition).abs() < 1e-9).collect();
    assert_eq!(near.len(), 1, "Expected one section near the transition, got {near:?}");

    // And no two sections end up pathologically close anywhere
    for pair in limb.sections().windows(2) {
        assert!(pair[1].rel_length - pair[0].rel_length > 1e-9, "Sections at {} and {} are nearly coincident", pair[0].rel_length, pair[1].rel_length);
    }
}

#[test]
fn test_tolerance_controls_the_resolution() {
    let model = example_model();
    let coarse = sampled(&model).sections().len();

    let geometry = LimbGeometry::new(&model).unwrap();
    let fine = SampledLimbGeometry::new(&geometry, TOLERANCE/100.0).sections().len();

    assert!(fine > coarse, "{fine} sections at the finer tolerance, {coarse} at the coarser one");
}

#[test]
fn test_full_layers_span_all_sections() {
    let limb = sampled(&example_model());
    let all = 0..limb.sections().len();

    for (index, layer) in limb.layers().iter().enumerate() {
        assert_eq!(limb.layer_sections(index), all, "Layer {} does not span the limb", layer.name);
    }
}

#[test]
fn test_tapered_layer_extent() {
    // A layer whose height table ends at zero before the tip is absent from there on
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let limb = sampled(&model);
    let sections = limb.sections();

    let core = limb.layer_sections(1);
    assert_eq!(core.start, 0);
    assert!(core.end < sections.len());

    // The extent ends exactly at the last control point of the height distribution
    assert_eq!(sections[core.end - 1].rel_length, 0.6);

    // Beyond that the core is gone and the belly layer touches the back layer
    let beyond = core.end;
    assert!(limb.layer_sections(0).contains(&beyond) && limb.layer_sections(2).contains(&beyond));
    assert_eq!(sections[beyond].boundaries[1], sections[beyond].boundaries[2]);
}

#[test]
fn test_cap_rule() {
    // A layer only needs a cap where it reaches the end of the limb
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let limb = sampled(&model);
    let last = limb.sections().len() - 1;

    // The sections at which a layer has a cap
    let caps = |layer: usize| -> Vec<usize> {
        limb.layers()[layer].faces.iter()
            .filter_map(|&face| match limb.surfaces()[limb.faces()[face].surface] {
                Surface::Section(section) => Some(section),
                _ => None,
            })
            .collect()
    };

    assert_eq!(caps(1), [0], "The tapered layer must not be capped where it runs out");
    assert_eq!(caps(0), [0, last]);
    assert_eq!(caps(2), [0, last]);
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
    let limb = sampled(&example_model());

    for section in limb.sections() {
        // Boundaries run from the back to the belly, so the offset decreases
        for pair in section.boundaries.windows(2) {
            let back = pair[0][LEFT];
            let belly = pair[1][LEFT];
            assert!(belly.y <= back.y + 1e-12, "Boundaries are not ordered at n = {}", section.rel_length);
        }

        // The two sides differ only in the sign of their z coordinate
        for boundary in &section.boundaries {
            assert_eq!(boundary[LEFT].x, boundary[RIGHT].x);
            assert_eq!(boundary[LEFT].y, boundary[RIGHT].y);
            assert_eq!(boundary[LEFT].z, -boundary[RIGHT].z);
            assert!(boundary[LEFT].z > 0.0, "The width vanishes at n = {}", section.rel_length);
        }
    }
}
