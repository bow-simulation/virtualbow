use nalgebra::vector;
use virtualbow::geometry::LimbGeometry;
use virtualbow_fem::elements::beam::geometry::{CrossSection, PlanarCurve};

use super::{Vector3, LEFT};

// A cross section at which the limb is sampled, with the points where its layer boundaries
// meet the two sides of the limb
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub rel_length: f64,                  // Position along the limb as a fraction of its length, from 0 to 1
    pub boundaries: Vec<[Vector3; 2]>,    // 3D points of the layer boundaries, indexed [boundary][side]
}

impl Section {
    // Breakpoints closer together than this are treated as one. Locating the layers among
    // the sections uses it as well, since a layer's control point may have been merged into
    // one that lies slightly before it.
    pub(super) const POSITION_EPSILON: f64 = 1e-12;

    // Upper bound on the recursion of the adaptive refinement,
    // so that a geometry can't produce an unbounded number of sections.
    const MAX_REFINEMENT_DEPTH: usize = 12;

    // Smallest number of sections that a limb can have. A bspline interpolation along the
    // limb needs one control point more than its degree, so this is step::conversion::DEGREE + 1.
    const MIN_SECTIONS: usize = 4;

    // Constructs a section by evaluating the limb geometry at the given relative length
    fn new(geometry: &LimbGeometry, rel_length: f64) -> Self {
        let [x, y, φ] = geometry.profile.position(rel_length*geometry.profile.length());
        let w = geometry.section.width(rel_length);
        let (boundaries, _) = geometry.section.layer_boundaries(rel_length);

        // The layer boundaries are offsets from the profile curve along the section
        // normal, and the two sides are half the width to either side of it
        let boundaries = boundaries.iter().map(|&b| {
            let x = x - b*f64::sin(φ);
            let y = y + b*f64::cos(φ);

            [
                vector![x, y,  0.5*w],
                vector![x, y, -0.5*w],
            ]
        }).collect();

        Self {
            rel_length,
            boundaries
        }
    }

    // Divides the limb into a series of sections, guided by the given tolerance
    pub(super) fn sample(geometry: &LimbGeometry, tolerance: f64) -> Vec<Self> {
        // List of breakpoints, where a section is definitely needed (control points of width, height and profile)
        let breakpoints: Vec<Self> = Self::breakpoints(geometry).into_iter()
            .map(|rel_length| Self::new(geometry, rel_length))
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
        let center = Self::new(geometry, 0.5*(start.rel_length + end.rel_length));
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
            result.push(Self::new(geometry, 0.5*(interval[0].rel_length + interval[1].rel_length)));    // Add new section at the interval midpoint to the output
        }
        result.push(sections[sections.len() - 1].clone());    // Add last input section to the output

        result
    }

    // Largest distance between the true geometry at the center of the interval and the straight connection between its ends, over all boundary points of the section.
    // Only the left-side boundary points are evaluated, since the bow is symmetrical.
    fn chord_error(start: &Self, end: &Self, center: &Self) -> f64 {
        start.boundaries.iter().zip(&end.boundaries).zip(&center.boundaries)
            .map(|((b0, b1), b)| (b[LEFT] - 0.5*(b0[LEFT] + b1[LEFT])).norm())
            .fold(0.0, f64::max)
    }
}
