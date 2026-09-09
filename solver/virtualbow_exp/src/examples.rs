// Example bow models used by the tests and by the export example. These are kept here
// rather than duplicated per test, so that the exported files and the files that the
// tests check are built from the same geometry.

use virtualbow::input::{Arc, BowModel, Height, Layer, Line, Material, Profile, ProfileSegment, Width};

// A limb with three layers that all span its whole length, and a profile made of a
// straight and a curved segment
pub fn simple_limb() -> BowModel {
    let mut model = BowModel::example();

    model.section.width = Width::linear(0.04, 0.015);
    model.section.materials = materials();
    model.section.layers = vec![
        Layer::new("Back", "Glass Fibre", Height::constant(0.002)),
        Layer::new("Core", "Maple", Height::linear(0.010, 0.006)),
        Layer::new("Belly", "Bamboo", Height::constant(0.003)),
    ];
    model.profile = profile();

    model
}

// A limb that exercises every way in which a layer can begin and end:
//
// * Back      spans the whole limb and is capped at both ends
// * Fade Out  starts at the root and tapers out at 60% of the length
// * Lens      tapers in at 20% and out again at 80%, so it is capped nowhere
// * Fade In   tapers in at 30% and runs to the tip
//
// The back layer covers the whole limb, which keeps the combined height positive
// everywhere as the bow model requires.
pub fn tapered_limb() -> BowModel {
    let mut model = BowModel::example();

    model.section.width = Width::linear(0.04, 0.015);
    model.section.materials = materials();
    model.section.layers = vec![
        Layer::new("Back", "Glass Fibre", Height::constant(0.002)),
        Layer::new("Fade Out", "Maple", Height::new(vec![[0.0, 0.006], [0.6, 0.0]])),
        Layer::new("Lens", "Bamboo", Height::new(vec![[0.2, 0.0], [0.5, 0.008], [0.8, 0.0]])),
        Layer::new("Fade In", "Horn", Height::new(vec![[0.3, 0.0], [1.0, 0.005]])),
    ];
    model.profile = profile();

    model
}

// Strongly contrasting colors, so that the individual layers are easy to tell apart in
// a 3D view rather than realistic wood tones
fn materials() -> Vec<Material> {
    vec![
        Material::new("Glass Fibre", "#1f6fd0", 1900.0, 40e9, 4e9),    // Blue
        Material::new("Maple", "#e08010", 705.0, 10e9, 5e9),           // Orange
        Material::new("Bamboo", "#2ea44f", 675.0, 12e9, 6e9),          // Green
        Material::new("Horn", "#c62828", 1250.0, 8e9, 3e9),            // Red
    ]
}

fn profile() -> Profile {
    Profile::new(vec![
        ProfileSegment::Line(Line::new(0.3)),
        ProfileSegment::Arc(Arc::new(0.5, 2.0)),
    ])
}
