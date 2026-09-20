use std::ops::Range;

use nalgebra::{vector, SVector};
use virtualbow::geometry::LimbGeometry;
use virtualbow::sections::section::LayerGeometry;
use virtualbow_fem::elements::beam::geometry::{CrossSection, PlanarCurve};

pub type Vector3 = SVector<f64, 3>;    // TODO: Define common small vector types somewhere central

// Indices into the pair of points at a layer boundary
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

// Common discrete representation of the limb geometry as an intermediate format for other export/graphics formats
//
// It contains a list of sections, where the points of the layer boundaries are stored,
// as well as a list of layers, which define the layer properties and which sections they span.
#[derive(Debug, Clone, PartialEq)]
pub struct LimbLoft {
    sections: Vec<LoftSection>,
    layers: Vec<LoftLayer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoftSection {
    pub eta: f64,                     // Normalized position along the limb, from 0 to 1
    pub bounds: Vec<[Vector3; 2]>,    // 3D points of the layer boundaries, indexed [boundary][side]
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoftLayer {
    pub name: String,           // Name of the layer
    pub material: String,       // Name of the layer's material
    pub colour: [f64; 3],       // Color of the layer's material
    pub range: Range<usize>,    // Range of sections that this layer spans
    pub tapered_start: bool,    // Whether the start tapers to a height of zero
    pub tapered_end: bool,      // Whether the end tapers to a height of zero
}

impl LimbLoft {
    // Builds the loft from the continuous limb geometry.
    //
    // The result includes sections at the control points of width, heights and profile curve.
    // The resolution of additional points in between is controlled by the specified tolerance,
    // which limits the deviation of the resulting polygon from the true geometry. Refinement
    // stops at LoftSection::MAX_REFINEMENT_DEPTH regardless, so the tolerance is a target and not a
    // guarantee.
    pub fn from_geometry(geometry: &LimbGeometry, tolerance: f64) -> Self {
        // Sample the sections along the limb's length according to the given tolerance,
        // then place the layers within them
        let sections = LoftSection::sample(geometry, tolerance);
        let layers = geometry.section.layers().iter()
            .map(|layer| LoftLayer::new(layer, &sections))
            .collect();

        Self {
            sections,
            layers
        }
    }

    // Immutable access to the loft's sections
    pub fn sections(&self) -> &[LoftSection] {
        &self.sections
    }

    // Immutable access to the loft's layers
    pub fn layers(&self) -> &[LoftLayer] {
        &self.layers
    }

    // Index of the outermost layer covering the given section, seen from the back of the limb.
    pub fn back_layer(&self, section: usize) -> usize {
        self.layers.iter().position(|layer| layer.range.contains(&section))
            .expect("Every section is covered by at least one layer")
    }

    // Index of the outermost layer covering the given section, seen from the belly of the limb.
    pub fn belly_layer(&self, section: usize) -> usize {
        self.layers.iter().rposition(|layer| layer.range.contains(&section))
            .expect("Every section is covered by at least one layer")
    }
}

impl LoftLayer {
    // Builds the layer from its geometry, locating it within the given sections
    fn new(layer: &LayerGeometry, sections: &[LoftSection]) -> Self {
        // Layer's height control points
        let args = layer.height.args();
        let vals = layer.height.vals();

        // Range of sections covered by the layer
        let start = sections.partition_point(|section| section.eta < args[0]);
        let end = sections.partition_point(|section| section.eta <= args[args.len() - 1]);

        Self {
            name: layer.name.clone(),
            material: layer.material.name.clone(),
            colour: parse_colour(&layer.material.color),
            range: start..end,
            tapered_start: (vals[0] == 0.0),               // Tapered if first control point is zero
            tapered_end: (vals[vals.len() - 1] == 0.0),    // Tapered if last control point is zero
        }
    }

    // Whether the layer inclusively spans the sections from `from` to `to`, counting zero height at taper
    pub fn covers(&self, from: usize, to: usize) -> bool {
        self.range.start <= from && to < self.range.end
    }

    // Whether the layer has a positive height at the given section, which is not the
    // case outside of its range and at an end of the range if it tapers out.
    pub fn positive_at(&self, section: usize) -> bool {
        self.range.contains(&section)
            && !(section == self.range.start && self.tapered_start)
            && !(section == self.range.end - 1 && self.tapered_end)
    }
}

impl LoftSection {
    // Breakpoints closer together than this are treated as one.
    const POSITION_EPSILON: f64 = 1e-12;

    // Upper bound on the recursion of the adaptive refinement,
    // so that a geometry can't produce an unbounded number of sections.
    const MAX_REFINEMENT_DEPTH: usize = 12;

    // Smallest number of sections that a loft can have. A bspline interpolation along the
    // limb needs one control point more than its degree, so this is step::limb::DEGREE + 1.
    const MIN_SECTIONS: usize = 4;

    // Constructs a Section by evaluating the limb geometry at the given normalized position
    fn new(geometry: &LimbGeometry, eta: f64) -> Self {
        let [x, y, φ] = geometry.profile.position(eta*geometry.profile.length());
        let w = geometry.section.width(eta);
        let (bounds, _) = geometry.section.layer_bounds(eta);

        // The layer boundaries are offsets from the profile curve along the section
        // normal, and the two sides are half the width to either side of it
        let bounds = bounds.iter().map(|&b| {
            let x = x - b*f64::sin(φ);
            let y = y + b*f64::cos(φ);

            [
                vector![x, y,  0.5*w],
                vector![x, y, -0.5*w],
            ]
        }).collect();

        Self {
            eta,
            bounds
        }
    }

    // Divides the limb into a series of Sections, guided by the given tolerance
    fn sample(geometry: &LimbGeometry, tolerance: f64) -> Vec<Self> {
        // List of breakpoints, where a section is definitely needed (control points of width, height and profile)
        let breakpoints: Vec<Self> = Self::breakpoints(geometry).into_iter()
            .map(|eta| Self::new(geometry, eta))
            .collect();

        let mut result = Vec::new();

        // Iterate over the breakpoints in pairs
        for interval in breakpoints.windows(2) {
            result.push(interval[0].clone());                                                 // Add the first breakpoint to the results
            Self::refine(geometry, &interval[0], &interval[1], 0, tolerance, &mut result);    // Refine, if needed, by adding more sections between the first and second breakpoint
        }
        result.push(breakpoints[breakpoints.len() - 1].clone());    // Add the last breakpoint to the results, since it is still missing

        // If the number of sections is below the required minimum, keep subdividing the results.
        while result.len() < Self::MIN_SECTIONS {
            result = Self::subdivide(geometry, &result);
        }

        result
    }



    // Positions at which the geometry can change its character and which therefore have
    // to be hit exactly, in increasing order and without duplicates
    fn breakpoints(geometry: &LimbGeometry) -> Vec<f64> {
        // Add the start and end of the limb
        let mut result = vec![0.0, 1.0];

        // Add control points of the layer height distributions
        for layer in geometry.section.layers() {
            result.extend_from_slice(layer.height.args());
        }

        // Add control points of the width distribution
        result.extend_from_slice(geometry.section.width_args());

        // Add the nodes between the profile segments
        result.extend(geometry.profile.get_nodes().iter().map(|node| geometry.profile.normalize(node.length)));

        // Sort in ascending order and remove values that are extremely close
        result.sort_by(f64::total_cmp);
        result.dedup_by(|a, b| (*a - *b).abs() <= Self::POSITION_EPSILON);

        result
    }

    // Recursively halves the interval until the deviation of the chord from the true
    // geometry is within the tolerance, appending the interior sections to the result.
    //
    // The geometry at the ends of the interval is passed in and the one at its center is
    // handed down to both halves, so that a section is evaluated once no matter how deep
    // it ends up in the recursion. Only the centers of intervals that turn out not to
    // need refinement are evaluated in vain.
    fn refine(geometry: &LimbGeometry, start: &Self, end: &Self, depth: usize, tolerance: f64, result: &mut Vec<Self>) {
        // Stop refining if the recursion depth exceeds the maximum
        if depth >= Self::MAX_REFINEMENT_DEPTH {
            return;
        }

        // Construct the midpoint section between start and end and evaluate its error against the true geometry.
        // Stop refining if the error is below the tolerance
        let center = Self::new(geometry, 0.5*(start.eta + end.eta));
        if Self::chord_error(start, end, &center) <= tolerance {
            return;
        }

        Self::refine(geometry, start, &center, depth + 1, tolerance, result);    // Add refined points between start and center
        result.push(center.clone());                                             // Add centerpoint
        Self::refine(geometry, &center, end, depth + 1, tolerance, result);      // Add refined points between center and end
    }

    // Inserts the center of every interval into the given sections
    fn subdivide(geometry: &LimbGeometry, sections: &[Self]) -> Vec<Self> {
        let mut result = Vec::with_capacity(2*sections.len() - 1);

        // Iterate over pairs of input sections
        for interval in sections.windows(2) {
            result.push(interval[0].clone());                                             // Add first input section to the output
            result.push(Self::new(geometry, 0.5*(interval[0].eta + interval[1].eta)));    // Add new section at the interval midpoint to the output
        }
        result.push(sections[sections.len() - 1].clone());    // Add last input section to the output

        result
    }

    // Largest distance between the true geometry at the center of the interval and the straight connection between its ends, over all boundary points of the section.
    // Only the left-side boundary points are evaluated, since the bow is symmetrical.
    fn chord_error(start: &Self, end: &Self, center: &Self) -> f64 {
        start.bounds.iter().zip(&end.bounds).zip(&center.bounds)
            .map(|((b0, b1), b)| (b[LEFT] - 0.5*(b0[LEFT] + b1[LEFT])).norm())
            .fold(0.0, f64::max)
    }
}

// Parses a color into its components.
// TODO: Make this obsolete by using a numerical color representation in the bow model in the first place
fn parse_colour(value: &str) -> [f64; 3] {
    const FALLBACK: [f64; 3] = [0.5, 0.5, 0.5];

    let Some(digits) = value.strip_prefix('#').filter(|digits| digits.len() == 6) else {
        return FALLBACK;
    };

    let mut result = FALLBACK;
    for (i, component) in result.iter_mut().enumerate() {
        match u8::from_str_radix(&digits[2*i..2*i + 2], 16) {
            Ok(value) => *component = f64::from(value)/255.0,
            Err(_) => return FALLBACK,
        }
    }

    result
}
