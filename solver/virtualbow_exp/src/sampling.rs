use std::collections::HashMap;
use std::ops::Range;

use nalgebra::{vector, SVector};
use virtualbow::geometry::LimbGeometry;
use virtualbow::sections::section::LayerGeometry;
use virtualbow_fem::elements::beam::geometry::{CrossSection, PlanarCurve};

mod topology;

pub use topology::{Edge, EdgeKind, Face, OrientedEdge, Surface, Vertex};
use topology::Topology;

pub type Vector3 = SVector<f64, 3>;    // TODO: Define common small vector types somewhere central

// Indices into the pair of points at a layer boundary
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;

// Common discrete representation of the limb geometry, as the source for the export formats
// and for drawing the limb in a user interface.
//
// The limb is sampled at a series of cross sections, each with the points at which the layer
// boundaries meet the two sides of the limb. On these points sits the topology of the layers
// as a boundary representation: the vertices, edges and faces that enclose every layer, and
// how they connect.
//
// Wherever two layers touch, they share the surface, the edges and the vertices of their
// interface rather than each having their own, so that the interface exists only once.
// Faces are split along the limb only where something about them changes, which is where a
// layer begins or ends, or where a different layer comes to lie on the other side of a
// boundary. Every face is bounded by a loop of edges that runs counterclockwise as seen from
// outside its layer, so that the faces of a layer traverse each of its edges once in each
// direction.
//
// The topology refers to the points by section, boundary and side rather than repeating
// them, and the methods below give the points of a vertex, an edge or a face. The actual
// curves and surfaces through those points are left to the format that the limb is
// exported to.
#[derive(Debug, Clone, PartialEq)]
pub struct SampledLimbGeometry {
    sections: Vec<LimbSection>,
    layers: Vec<LimbLayer>,
    vertices: Vec<Vertex>,
    edges: Vec<Edge>,
    surfaces: Vec<Surface>,
    faces: Vec<Face>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimbSection {
    pub eta: f64,                     // Normalized position along the limb, from 0 to 1
    pub boundaries: Vec<[Vector3; 2]>,    // 3D points of the layer boundaries, indexed [boundary][side]
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimbLayer {
    pub name: String,           // Name of the layer
    pub material: String,       // Name of the layer's material
    pub colour: [f64; 3],       // Color of the layer's material
    pub range: Range<usize>,    // Range of sections that this layer spans
    pub faces: Vec<usize>,      // Indices of the faces that enclose the layer as a closed shell
}

// Where a layer begins and ends among the sections, and whether it tapers out there. This
// is what building the topology needs to know about a layer. Afterwards the tapering shows
// in whether the layer has a cap at an end.
struct LayerExtent {
    range: Range<usize>,    // Range of sections that the layer spans
    tapered_start: bool,    // Whether the start tapers to a height of zero
    tapered_end: bool,      // Whether the end tapers to a height of zero
}

impl SampledLimbGeometry {
    // Samples the continuous limb geometry.
    //
    // The result includes sections at the control points of width, heights and profile curve.
    // The resolution of additional points in between is controlled by the specified tolerance,
    // which limits the deviation of the resulting polygon from the true geometry. Refinement
    // stops at LimbSection::MAX_REFINEMENT_DEPTH regardless, so the tolerance is a target and not a
    // guarantee.
    pub fn new(geometry: &LimbGeometry, tolerance: f64) -> Self {
        // Sample the sections along the limb's length according to the given tolerance,
        // then locate the layers within them and enclose each of them by its faces
        let sections = LimbSection::sample(geometry, tolerance);
        let extents: Vec<LayerExtent> = geometry.section.layers().iter()
            .map(|layer| LayerExtent::new(layer, &sections))
            .collect();

        let topology = Topology::new(&extents);

        let layers = geometry.section.layers().iter().zip(extents).zip(topology.shells)
            .map(|((layer, extent), faces)| LimbLayer {
                name: layer.name.clone(),
                material: layer.material.name.clone(),
                colour: parse_colour(&layer.material.color),
                range: extent.range,
                faces,
            })
            .collect();

        Self {
            sections,
            layers,
            vertices: topology.vertices,
            edges: topology.edges,
            surfaces: topology.surfaces,
            faces: topology.faces,
        }
    }

    // Immutable access to the limb's sections
    pub fn sections(&self) -> &[LimbSection] {
        &self.sections
    }

    // Immutable access to the limb's layers, which refer to their faces by index
    pub fn layers(&self) -> &[LimbLayer] {
        &self.layers
    }

    // Immutable access to the vertices, which the edges refer to by index
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    // Immutable access to the edges, which the faces refer to by index
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    // Immutable access to the surfaces, which the faces refer to by index
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    // Immutable access to the faces, which the layers refer to by index
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    // The faces on the outside of the limb, in the order of their layers.
    //
    // Where two layers touch, each has a face on their interface, on the same surface and
    // bounded by the same edges. The faces without such a twin are the ones that make up
    // the outside, and together they enclose the limb as one solid.
    pub fn exterior_faces(&self) -> Vec<usize> {
        let key = |face: &Face| {
            let mut edges: Vec<usize> = face.edges.iter().map(|oriented| oriented.edge).collect();
            edges.sort_unstable();

            (face.surface, edges)
        };

        let mut count: HashMap<(usize, Vec<usize>), usize> = HashMap::new();
        for face in &self.faces {
            *count.entry(key(face)).or_default() += 1;
        }

        (0..self.faces.len()).filter(|&face| count[&key(&self.faces[face])] == 1).collect()
    }

    // The point at which the vertex with the given index lies
    pub fn point(&self, vertex: usize) -> Vector3 {
        let vertex = self.vertices[vertex];
        self.sections[vertex.section].boundaries[vertex.boundary][vertex.side]
    }

    // The points of a layer boundary on one side of the limb, one for each section. Every
    // rail edge runs along a piece of one of these.
    pub fn rail(&self, boundary: usize, side: usize) -> Vec<Vector3> {
        self.sections.iter().map(|section| section.boundaries[boundary][side]).collect()
    }

    // The points of the edge with the given index, from its start to its end: one for each
    // section along a rail, and just the two ends for a straight edge across a section. The
    // ends are those of the vertices, so that every face meeting at a vertex places it at
    // the very same point.
    pub fn edge_points(&self, edge: usize) -> Vec<Vector3> {
        let edge = self.edges[edge];
        let mut points = vec![self.point(edge.start)];

        if let EdgeKind::Rail { boundary, side } = edge.kind {
            let (from, to) = (self.vertices[edge.start].section, self.vertices[edge.end].section);
            points.extend(self.sections[from + 1..to].iter().map(|section| section.boundaries[boundary][side]));
        }

        points.push(self.point(edge.end));
        points
    }

    // The face with the given index as a strip of point pairs. Its loop runs along the first
    // points of the pairs and returns along the second ones, so each quad between two
    // consecutive pairs goes round the same way as the loop, counterclockwise as seen from
    // outside.
    //
    // A face along the limb lies between two rails, which its loop runs along toward the tip
    // and back again, and the pairs match up their points section by section. A cap is a
    // flat quad and makes a strip of two pairs.
    pub fn strip(&self, face: usize) -> Vec<[Vector3; 2]> {
        let face = &self.faces[face];

        match self.surfaces[face.surface] {
            Surface::Boundary(_) | Surface::Side { .. } => {
                let [forward, backward] = [true, false].map(|direction| {
                    // The rail edges that the loop runs along in this direction, from the root
                    // to the tip
                    let mut edges: Vec<usize> = face.edges.iter()
                        .filter(|oriented| oriented.forward == direction)
                        .filter(|oriented| matches!(self.edges[oriented.edge].kind, EdgeKind::Rail { .. }))
                        .map(|oriented| oriented.edge)
                        .collect();

                    if !direction {
                        edges.reverse();
                    }

                    let mut row = Vec::new();
                    for edge in edges {
                        // Consecutive edges of a rail meet in a vertex, which the row needs only once
                        let skip = usize::from(!row.is_empty());
                        row.extend(self.edge_points(edge).into_iter().skip(skip));
                    }

                    row
                });

                assert_eq!(forward.len(), backward.len(), "The two rails of a face span the same sections");
                forward.into_iter().zip(backward).map(|(a, b)| [a, b]).collect()
            }

            Surface::Section(_) => {
                let corners: Vec<Vector3> = face.edges.iter().map(|oriented| {
                    let edge = self.edges[oriented.edge];
                    self.point(if oriented.forward { edge.start } else { edge.end })
                }).collect();

                let [a, b, c, d] = <[Vector3; 4]>::try_from(corners).expect("A cap is bounded by four edges");
                vec![[a, d], [b, c]]
            }
        }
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

impl LayerExtent {
    // Locates the layer with the given geometry within the given sections
    fn new(layer: &LayerGeometry, sections: &[LimbSection]) -> Self {
        // Layer's height control points
        let args = layer.height.args();
        let vals = layer.height.vals();

        // Range of sections covered by the layer
        let start = sections.partition_point(|section| section.eta < args[0]);
        let end = sections.partition_point(|section| section.eta <= args[args.len() - 1]);

        Self {
            range: start..end,
            tapered_start: (vals[0] == 0.0),               // Tapered if first control point is zero
            tapered_end: (vals[vals.len() - 1] == 0.0),    // Tapered if last control point is zero
        }
    }

    // Whether the layer inclusively spans the sections from `from` to `to`, counting zero height at taper
    fn covers(&self, from: usize, to: usize) -> bool {
        self.range.start <= from && to < self.range.end
    }

    // Whether the layer has a positive height at the given section, which is not the
    // case outside of its range and at an end of the range if it tapers out.
    fn positive_at(&self, section: usize) -> bool {
        self.range.contains(&section)
            && !(section == self.range.start && self.tapered_start)
            && !(section == self.range.end - 1 && self.tapered_end)
    }
}

impl LimbSection {
    // Breakpoints closer together than this are treated as one.
    const POSITION_EPSILON: f64 = 1e-12;

    // Upper bound on the recursion of the adaptive refinement,
    // so that a geometry can't produce an unbounded number of sections.
    const MAX_REFINEMENT_DEPTH: usize = 12;

    // Smallest number of sections that a limb can have. A bspline interpolation along the
    // limb needs one control point more than its degree, so this is step::limb::DEGREE + 1.
    const MIN_SECTIONS: usize = 4;

    // Constructs a Section by evaluating the limb geometry at the given normalized position
    fn new(geometry: &LimbGeometry, eta: f64) -> Self {
        let [x, y, φ] = geometry.profile.position(eta*geometry.profile.length());
        let w = geometry.section.width(eta);
        let (boundaries, _) = geometry.section.layer_boundaries(eta);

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
            eta,
            boundaries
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
        start.boundaries.iter().zip(&end.boundaries).zip(&center.boundaries)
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
