use std::collections::HashMap;
use std::ops::Range;

use virtualbow::geometry::LimbGeometry;
use virtualbow::sections::section::LayerGeometry;

use super::topology::{LayerExtent, Topology};
use super::{Edge, EdgeKind, Face, Section, Surface, Vector3, Vertex};

// Common discrete representation of the limb geometry, as the source for the export formats and for drawing the limb in the user interface.
//
// The limb is sampled at a series of cross sections, each with the points at which the layer boundaries meet the two sides (left/right) of the limb.
// On these points sits the topology of the layers as a boundary representation: the vertices, edges and faces that enclose every layer, and how they connect.
//
// Wherever two layers touch, they share the surface, the edges and the vertices of their interface rather than each having their own, so that the interface exists
// only once. Faces are split along the limb only where something about them changes, which is where a layer begins or ends, or where a different layer comes to lie
// on the other side of a boundary. Every face is bounded by a loop of edges that runs counterclockwise as seen from outside its layer.
#[derive(Debug, Clone, PartialEq)]
pub struct SampledLimbGeometry {
    sections: Vec<Section>,       // The cross sections the limb is sampled at, each with the points of its layer boundaries
    vertices: Vec<Vertex>,        // Points where edges meet, as reference to sampled section points
    edges: Vec<Edge>,             // Edges between vertices, along the points of the sections
    surfaces: Vec<Surface>,       // Through the points of the sections, between rails or across a section
    faces: Vec<Face>,             // On a surface, bounded by edges
    layers: Vec<Layer>,           // Enclosed by faces
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,           // Name of the layer
    pub material: String,       // Name of the layer's material
    pub colour: [f64; 3],       // Color of the layer's material
    pub faces: Vec<usize>,      // Indices of the faces that enclose the layer as a closed shell
}

impl SampledLimbGeometry {
    // Samples the continuous limb geometry.
    // The result includes sections at the control points of width, heights and profile curve.
    // The resolution of additional points in between is controlled by the specified tolerance, which limits the deviation of the resulting polygon
    // from the true geometry. Refinement stops at Section::MAX_REFINEMENT_DEPTH regardless, so the tolerance is a target and not a guarantee.
    pub fn new(geometry: &LimbGeometry, tolerance: f64) -> Self {
        // Sample the sections along the limb's length according to the given tolerance, then locate the layers within them and enclose each of them by its faces
        let sections = Section::sample(geometry, tolerance);
        let extents: Vec<LayerExtent> = geometry.section.layers().iter()
            .map(|layer| locate(layer, &sections))
            .collect();

        let Topology { vertices, edges, surfaces, faces, shells } = Topology::new(&extents);

        let layers = geometry.section.layers().iter().zip(shells)
            .map(|(layer, shell)| Layer {
                name: layer.name.clone(),
                material: layer.material.name.clone(),
                colour: parse_colour(&layer.material.color),
                faces: shell,
            })
            .collect();

        Self {
            sections,
            vertices,
            edges,
            surfaces,
            faces,
            layers
        }
    }

    // Immutable access to the limb's sections, which hold all of its points
    pub fn sections(&self) -> &[Section] {
        &self.sections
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

    // Immutable access to the limb's layers, which refer to their faces by index
    pub fn layers(&self) -> &[Layer] {
        &self.layers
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

    // The range of sections that the layer with the given index spans, from the first
    // section that its faces reach to the last
    pub fn layer_sections(&self, layer: usize) -> Range<usize> {
        let sections: Vec<usize> = self.layers[layer].faces.iter()
            .flat_map(|&face| &self.faces[face].edges)
            .flat_map(|oriented| {
                let edge = self.edges[oriented.edge];
                [edge.start, edge.end]
            })
            .map(|vertex| self.vertices[vertex].section)
            .collect();

        let first = sections.iter().min().expect("A layer is enclosed by faces");
        let last = sections.iter().max().expect("A layer is enclosed by faces");

        *first..*last + 1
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
}

// Locates the layer with the given geometry among the given sections
fn locate(layer: &LayerGeometry, sections: &[Section]) -> LayerExtent {
    // Layer's height control points
    let args = layer.height.args();
    let vals = layer.height.vals();

    // Range of sections covered by the layer. Its first and last control point each have a
    // section of their own, though possibly at a breakpoint they were merged into, so those
    // sections are matched within the distance at which the sampling merges breakpoints.
    let start = sections.partition_point(|section| section.rel_length < args[0] - Section::POSITION_EPSILON);
    let end = sections.partition_point(|section| section.rel_length <= args[args.len() - 1] + Section::POSITION_EPSILON);

    // The layer tapers out at an end where its height control point is zero
    LayerExtent::new(start..end, vals[0] == 0.0, vals[vals.len() - 1] == 0.0)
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
