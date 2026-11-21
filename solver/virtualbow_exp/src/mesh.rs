use std::collections::HashMap;
use std::ops::Range;

use crate::sampling::{SampledLimbGeometry, Surface, Vector3};

// A vertex of the mesh
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: Vector3,
    pub normal: Vector3,    // Unit length, averaged over the triangles meeting here
}

// The triangles that make up one layer of the limb, named and coloured like it
#[derive(Debug, Clone, PartialEq)]
pub struct MeshGroup {
    pub name: String,                // Name of the layer
    pub material: String,            // Name of the layer's material
    pub colour: [f64; 3],            // Color of that material, repeated here so that drawing needs no lookup
    pub triangles: Range<usize>,     // Range of triangles that this layer spans
}

// Triangulated limb geometry, as the common source for the mesh based export formats
// and for drawing the limb in a user interface.
//
// The triangles are those of the faces of the limb's topology, so the mesh has the same
// faces as the STEP export, pointing the same way. Every layer becomes one closed group
// of triangles, wound so that their normals point out of the solid. Two touching layers
// have their own vertices along the interface, unlike in the STEP export, where both
// refer to the same surface and edges. That is the right thing here: the two sides of an
// interface belong to differently coloured groups and are shaded separately.
#[derive(Debug, Clone, PartialEq)]
pub struct TriangleMesh {
    vertices: Vec<Vertex>,
    triangles: Vec<[u32; 3]>,
    groups: Vec<MeshGroup>,
}

// The way a face looks: toward the back or the belly of the limb, to its left or right,
// or along it toward the root or the tip.
//
// Faces that look the same way continue each other smoothly where they meet, like the
// back of a layer before and after the layer above it ends, and share their vertices
// there. Faces that look different ways meet at an edge, which keeps a vertex on either
// side so that the shading does not round it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Facing {
    Back,
    Belly,
    Left,
    Right,
    Root,
    Tip,
}

impl Facing {
    // A face points either to the positive side of its surface or away from it
    fn of(surface: Surface, positive: bool) -> Self {
        match (surface, positive) {
            (Surface::Boundary(_), false) => Self::Back,
            (Surface::Boundary(_), true) => Self::Belly,
            (Surface::Side { .. }, true) => Self::Left,
            (Surface::Side { .. }, false) => Self::Right,
            (Surface::Section(_), true) => Self::Root,
            (Surface::Section(_), false) => Self::Tip,
        }
    }
}

impl TriangleMesh {
    // Builds the mesh from the sampled limb geometry, one group of triangles per layer.
    //
    // The resolution is the one the sampling already has, so a finer mesh comes from
    // sampling the geometry with a smaller tolerance rather than from anything here.
    pub fn new(limb: &SampledLimbGeometry) -> Self {
        let mut mesh = Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
            groups: Vec::new(),
        };

        for layer in limb.layers() {
            let first_triangle = mesh.triangles.len();

            mesh.add_faces(limb, &layer.faces);

            mesh.groups.push(MeshGroup {
                name: layer.name.clone(),
                material: layer.material.clone(),
                colour: layer.colour,
                triangles: first_triangle..mesh.triangles.len(),
            });
        }

        mesh.compute_normals();
        mesh
    }

    // Builds the mesh of the limb as one solid, without the layers inside it.
    //
    // In the layered mesh every layer is a closed solid of its own, so two layers that
    // touch cover their shared interface twice, once from either side. A viewer wants
    // exactly that, because the two sides are coloured differently, but it leaves an
    // edge on an interface belonging to four triangles, and a tool that asks which side
    // of the surface is inside has no answer. Here only the faces on the outside of the
    // limb are meshed, so every edge belongs to two triangles and the solid can be filled.
    pub fn shell(limb: &SampledLimbGeometry) -> Self {
        let mut mesh = Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
            groups: Vec::new(),
        };

        mesh.add_faces(limb, &limb.exterior_faces());

        // The limb as a whole is made of several materials and so has neither one name
        // of its own nor one colour. Formats that carry those are better served by the
        // layered mesh anyway.
        mesh.groups.push(MeshGroup {
            name: String::from("Limb"),
            material: String::new(),
            colour: [0.5, 0.5, 0.5],
            triangles: 0..mesh.triangles.len(),
        });

        mesh.compute_normals();
        mesh
    }

    // Immutable access to the mesh's vertices, which the triangles index into
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    // Immutable access to the mesh's triangles, as triples of vertex indices
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    // Immutable access to the mesh's groups, which partition the triangles by layer
    pub fn groups(&self) -> &[MeshGroup] {
        &self.groups
    }

    // Adds the triangles of the given faces. Each face comes as a strip whose quads go round
    // the same way as its edge loop, counterclockwise as seen from outside, and the triangles
    // follow them so that they point outward.
    fn add_faces(&mut self, limb: &SampledLimbGeometry, faces: &[usize]) {
        // Vertices by the way their face looks and by their position, which coinciding
        // points have bit for bit, since they are computed from the same numbers
        let mut welded: HashMap<(Facing, [u64; 3]), u32> = HashMap::new();

        for &face in faces {
            let facing = Facing::of(limb.surfaces()[limb.faces()[face].surface], limb.faces()[face].positive);

            let pairs: Vec<[u32; 2]> = limb.strip(face).into_iter().map(|pair| pair.map(|position: Vector3| {
                let key = (facing, [position.x.to_bits(), position.y.to_bits(), position.z.to_bits()]);
                *welded.entry(key).or_insert_with(|| self.add_vertex(position))
            })).collect();

            for window in pairs.windows(2) {
                let ([a, b], [c, d]) = (window[0], window[1]);

                self.add_triangle([a, c, d]);
                self.add_triangle([a, d, b]);
            }
        }
    }

    // Adds a vertex without a normal yet and returns its index
    fn add_vertex(&mut self, position: Vector3) -> u32 {
        let index = u32::try_from(self.vertices.len()).expect("A limb mesh has fewer than 2^32 vertices");
        self.vertices.push(Vertex { position, normal: Vector3::zeros() });

        index
    }

    // Adds a triangle, unless two of its corners are the same vertex. That happens at
    // the tip of a layer that tapers out, where a quad of the strip collapses into one.
    fn add_triangle(&mut self, corners: [u32; 3]) {
        let [a, b, c] = corners;
        if a != b && b != c && c != a {
            self.triangles.push(corners);
        }
    }

    // Averages the normals of the triangles meeting at each vertex, weighted by their
    // area, which is what the cross product of two triangle edges already provides.
    //
    // Only faces that look the same way share vertices, so this smooths the shading
    // across them without rounding off the edges where the limb turns a corner.
    fn compute_normals(&mut self) {
        for index in 0..self.triangles.len() {
            let [a, b, c] = self.triangles[index];

            let position = |i: u32| self.vertices[i as usize].position;
            let normal = (position(b) - position(a)).cross(&(position(c) - position(a)));

            for corner in [a, b, c] {
                self.vertices[corner as usize].normal += normal;
            }
        }

        // A vertex of a valid sampling always borders a triangle with an area, so the sum
        // cannot vanish. The check is there to keep a degenerate input from turning the
        // normal into a NaN that would spread through everything downstream.
        for vertex in &mut self.vertices {
            let norm = vertex.normal.norm();
            if norm > 0.0 {
                vertex.normal /= norm;
            }
        }
    }
}
