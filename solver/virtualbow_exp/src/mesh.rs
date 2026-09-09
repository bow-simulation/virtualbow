use std::fmt::{Display, Formatter};
use std::ops::Range;

use nalgebra::{vector, SVector};
use virtualbow::geometry::LimbGeometry;
use virtualbow_fem::elements::beam::geometry::{CrossSection, PlanarCurve};

pub type Point = SVector<f64, 3>;

// Indices into the pair of points at a layer boundary
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

// Breakpoints closer together than this are treated as one.
//
// Most breakpoints are control point positions taken from the bow model and are exact,
// but the transitions between the profile segments are computed as a ratio of arc
// lengths. A layer that is meant to begin where a profile segment does therefore ends up
// a few units in the last place away from it instead of on it. Keeping both would place
// two sections almost on top of each other, which makes the interpolation along the limb
// ill conditioned, so they are merged. This is the only place where positions are
// compared inexactly.
const POSITION_EPSILON: f64 = 1e-12;

// Upper bound on the recursion of the adaptive refinement, so that a pathological
// geometry can't produce an unbounded number of sections
const MAX_REFINEMENT_DEPTH: usize = 12;

// Smallest number of sections that a mesh can have, given by the number of control
// points that a cubic interpolation along the limb needs
const MIN_SECTIONS: usize = 4;

#[derive(Debug)]
pub enum MeshError {
    TooFewSections { sections: usize, min: usize },
    NoLayers,
    InconsistentSection { section: usize, expected: usize, actual: usize },
    EmptyLayerExtent(String),
}

impl Display for MeshError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFewSections { sections, min } => write!(f, "At least {min} sections are required, got {sections}"),
            Self::NoLayers => write!(f, "At least one layer is required"),
            Self::InconsistentSection { section, expected, actual } => write!(f, "Section {section} has {actual} layer boundaries, expected {expected}"),
            Self::EmptyLayerExtent(name) => write!(f, "Layer {name} has no region of positive height"),
        }
    }
}

impl std::error::Error for MeshError {}

// A single cross section of the limb, given by the points on the layer boundaries.
//
// The boundaries run from the back of the limb to its belly and there are one more of
// them than there are layers. Each boundary has a point on the left (+z) and on the
// right (-z) side of the limb.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshSection {
    pub n: f64,                     // Normalized position along the limb, from 0 to 1
    pub bounds: Vec<[Point; 2]>,    // Points of the layer boundaries, indexed [boundary][side]
}

// A single layer of the limb, together with the range of sections that it covers.
// Outside of that range the two boundaries of the layer coincide.
//
// The range includes the section at which the layer tapers out, so that the solid of
// the layer is closed there. Whether the layer ends in such a taper or with a real
// cross section is what the two capped flags express, and that can't be derived from
// the range alone.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshLayer {
    pub name: String,
    pub material: String,
    pub colour: [f64; 3],
    pub sections: Range<usize>,
    pub capped_start: bool,
    pub capped_end: bool,
}

// Discretized geometry of one limb, shared by the exports and intended to also serve
// the 3D visualization eventually.
//
// This is a structured representation rather than a list of faces: the sections are
// ordered along the limb and the boundaries within a section are ordered from back to
// belly. Consumers that need curves along the limb, such as the STEP export, depend on
// that ordering, and consumers that need faces can derive them from it.
#[derive(Debug, Clone, PartialEq)]
pub struct LimbMesh {
    length: f64,
    sections: Vec<MeshSection>,
    layers: Vec<MeshLayer>,
}

impl LimbMesh {
    pub fn new(length: f64, sections: Vec<MeshSection>, layers: Vec<MeshLayer>) -> Result<Self, MeshError> {
        if sections.len() < MIN_SECTIONS {
            return Err(MeshError::TooFewSections { sections: sections.len(), min: MIN_SECTIONS });
        }
        if layers.is_empty() {
            return Err(MeshError::NoLayers);
        }

        // The number of boundaries follows from the number of layers, so every section
        // has to agree with it
        let boundaries = layers.len() + 1;
        if let Some((section, actual)) = sections.iter().enumerate().map(|(i, s)| (i, s.bounds.len())).find(|&(_, n)| n != boundaries) {
            return Err(MeshError::InconsistentSection { section, expected: boundaries, actual });
        }

        for layer in &layers {
            if layer.sections.is_empty() || layer.sections.end > sections.len() {
                return Err(MeshError::EmptyLayerExtent(layer.name.clone()));
            }
        }

        Ok(Self { length, sections, layers })
    }

    // Arc length of the limb profile
    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn sections(&self) -> &[MeshSection] {
        &self.sections
    }

    pub fn layers(&self) -> &[MeshLayer] {
        &self.layers
    }

    // Number of layer boundaries, which is one more than the number of layers
    pub fn n_boundaries(&self) -> usize {
        self.layers.len() + 1
    }

    // Arc length at the given section
    pub fn arc_length(&self, section: usize) -> f64 {
        self.length*self.sections[section].n
    }

    // Index of the outermost layer that is present at the given section, seen from the
    // back and from the belly of the limb. None if no layer is present at all, which
    // the validation of the bow model rules out.
    pub fn back_layer(&self, section: usize) -> Option<usize> {
        self.layers.iter().position(|layer| layer.sections.contains(&section))
    }

    pub fn belly_layer(&self, section: usize) -> Option<usize> {
        self.layers.iter().rposition(|layer| layer.sections.contains(&section))
    }

    // Whether the given layer needs a cap at the start or end of its range. A layer
    // that tapers out closes itself in an edge of zero height and must not be capped
    // there, which also applies at the very ends of the limb.
    pub fn needs_start_cap(&self, layer: usize) -> bool {
        self.layers[layer].capped_start
    }

    pub fn needs_end_cap(&self, layer: usize) -> bool {
        self.layers[layer].capped_end
    }

    // Whether the given layer separates its two boundaries over the whole range of
    // sections, which is the case if the range lies within the range of the layer. The
    // ends of the layer's own range are included, since the boundaries only meet in a
    // single point there.
    pub fn layer_covers(&self, layer: usize, from: usize, to: usize) -> bool {
        let layer = &self.layers[layer];
        layer.sections.start <= from && to < layer.sections.end
    }

    // Whether the given layer has a positive height at the given section, which is not
    // the case outside of its range and at an end of the range where it tapers out.
    // Equivalently, whether the two boundaries of the layer are distinct there.
    pub fn layer_present(&self, layer: usize, section: usize) -> bool {
        let layer = &self.layers[layer];

        layer.sections.contains(&section)
            && (section != layer.sections.start || layer.capped_start)
            && (section != layer.sections.end - 1 || layer.capped_end)
    }

    // Builds the mesh from the geometry of a bow model.
    //
    // A layer covers the range between the first and last control point of its height
    // distribution. The bow model requires a height of zero wherever those control
    // points don't reach the ends of the limb, so a layer either extends to the end of
    // the limb or tapers out, and the constant extrapolation outside of the control
    // points is always an extrapolation of zero.
    //
    // The sections are placed at the positions where the geometry can change its
    // character, that is at the control points of the width and layer height
    // distributions and at the transitions between profile segments, and are refined in
    // between until the deviation of the resulting polygon from the true geometry is
    // below the given tolerance.
    pub fn from_geometry(geometry: &LimbGeometry, tolerance: f64) -> Result<Self, MeshError> {
        let positions = sample_positions(geometry, tolerance);

        let sections = positions.iter().map(|&n| MeshSection {
            n,
            bounds: section_bounds(geometry, n),
        }).collect();

        let layers = geometry.section.layers().iter().map(|layer| {
            let args = layer.height.args();
            let vals = layer.height.vals();

            MeshLayer {
                name: layer.name.clone(),
                material: layer.material.name.clone(),
                colour: parse_colour(&layer.material.color),
                sections: section_range(&positions, args[0], args[args.len() - 1]),
                capped_start: vals[0] > 0.0,
                capped_end: vals[vals.len() - 1] > 0.0,
            }
        }).collect();

        Self::new(geometry.profile.length(), sections, layers)
    }
}

// Range of section indices covering the given interval of normalized positions.
//
// The bounds are control points of a layer height distribution and are carried into the
// sections unchanged, so they are found by exact comparison. Refinement only ever adds
// positions strictly between two breakpoints and never replaces one.
fn section_range(positions: &[f64], lower: f64, upper: f64) -> Range<usize> {
    let start = positions.partition_point(|&n| n < lower);
    let end = positions.partition_point(|&n| n <= upper);

    start..end
}

// Points of the layer boundaries at the given normalized position
fn section_bounds(geometry: &LimbGeometry, n: f64) -> Vec<[Point; 2]> {
    let [x, y, φ] = geometry.profile.position(n*geometry.profile.length());
    let w = geometry.section.width(n);
    let (bounds, _) = geometry.section.layer_bounds(n);

    bounds.iter().map(|&b| {
        let x = x - b*f64::sin(φ);
        let y = y + b*f64::cos(φ);

        [
            vector![x, y,  0.5*w],
            vector![x, y, -0.5*w],
        ]
    }).collect()
}

// Positions at which the limb is evaluated, in increasing order
fn sample_positions(geometry: &LimbGeometry, tolerance: f64) -> Vec<f64> {
    let breakpoints = breakpoints(geometry);

    let mut result = vec![breakpoints[0]];
    for interval in breakpoints.windows(2) {
        refine(geometry, interval[0], interval[1], 0, tolerance, &mut result);
        result.push(interval[1]);
    }

    // A limb that is exactly straight and tapers linearly is reproduced by its end
    // sections alone, but the interpolation along the limb still needs a minimum number
    // of points to work with. Bisecting keeps the breakpoints in place.
    while result.len() < MIN_SECTIONS {
        result = bisect(&result);
    }

    result
}

// Inserts the center of every interval into the given positions
fn bisect(positions: &[f64]) -> Vec<f64> {
    let mut result = Vec::with_capacity(2*positions.len() - 1);

    for interval in positions.windows(2) {
        result.push(interval[0]);
        result.push(0.5*(interval[0] + interval[1]));
    }
    result.push(positions[positions.len() - 1]);

    result
}

// Positions at which the geometry can change its character and which therefore have to
// be hit exactly, in increasing order and without duplicates
fn breakpoints(geometry: &LimbGeometry) -> Vec<f64> {
    let mut result = vec![0.0, 1.0];

    // Control points of the layer height distributions. The first and last of those are
    // where a layer starts or ends, which must not be smeared over an interval.
    for layer in geometry.section.layers() {
        result.extend_from_slice(layer.height.args());
    }

    // Control points of the width distribution
    result.extend_from_slice(geometry.section.width_args());

    // Transitions between the profile segments, where the curvature can jump
    let length = geometry.profile.length();
    result.extend(geometry.profile.get_nodes().iter().map(|node| node.length/length));

    result.retain(|n| (0.0..=1.0).contains(n));
    result.sort_by(f64::total_cmp);
    result.dedup_by(|a, b| (*a - *b).abs() <= POSITION_EPSILON);

    result
}

// Recursively bisects the interval until the deviation of the chord from the true
// geometry is within the tolerance, appending the interior positions to the result
fn refine(geometry: &LimbGeometry, n0: f64, n1: f64, depth: usize, tolerance: f64, result: &mut Vec<f64>) {
    if depth >= MAX_REFINEMENT_DEPTH {
        return;
    }

    let center = 0.5*(n0 + n1);
    if chord_error(geometry, n0, n1, center) <= tolerance {
        return;
    }

    refine(geometry, n0, center, depth + 1, tolerance, result);
    result.push(center);
    refine(geometry, center, n1, depth + 1, tolerance, result);
}

// Largest distance between the true geometry at the center of the interval and the
// straight connection between its ends, over all boundary points of the section
fn chord_error(geometry: &LimbGeometry, n0: f64, n1: f64, center: f64) -> f64 {
    let bounds0 = section_bounds(geometry, n0);
    let bounds1 = section_bounds(geometry, n1);
    let bounds = section_bounds(geometry, center);

    bounds0.iter().zip(&bounds1).zip(&bounds)
        .flat_map(|((b0, b1), b)| [LEFT, RIGHT].map(|side| (b[side] - 0.5*(b0[side] + b1[side])).norm()))
        .fold(0.0, f64::max)
}

// Parses a color of the form #rrggbb or #rgb into its components. Colors are not
// validated as part of the bow model, so an unparsable value falls back to grey rather
// than failing the export over a cosmetic property.
fn parse_colour(value: &str) -> [f64; 3] {
    const FALLBACK: [f64; 3] = [0.5, 0.5, 0.5];

    let digits = value.trim().trim_start_matches('#');
    let (width, scale) = match digits.len() {
        3 => (1, 15.0),
        6 => (2, 255.0),
        _ => return FALLBACK,
    };

    let mut result = [0.0; 3];
    for (i, component) in result.iter_mut().enumerate() {
        match u8::from_str_radix(&digits[i*width..(i + 1)*width], 16) {
            Ok(value) => *component = f64::from(value)/scale,
            Err(_) => return FALLBACK,
        }
    }

    result
}
