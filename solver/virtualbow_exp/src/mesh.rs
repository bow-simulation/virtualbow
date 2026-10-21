use std::ops::Range;

use crate::sampling::{SampledLimbGeometry, LimbSection, Vector3, LEFT, RIGHT};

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
// Every layer becomes one closed group of triangles, wound so that their normals point
// out of the solid. The layers are meshed one by one and two touching layers therefore
// have their own vertices along the interface. This is unlike the STEP export, where
// both layers refer to one shared face, and it is the right thing here: the two sides
// of an interface belong to differently coloured groups and are shaded separately.
#[derive(Debug, Clone, PartialEq)]
pub struct TriangleMesh {
    vertices: Vec<Vertex>,
    triangles: Vec<[u32; 3]>,
    groups: Vec<MeshGroup>,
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

        for (layer_index, layer) in limb.layers().iter().enumerate() {
            let first_triangle = mesh.triangles.len();

            // Caps are left out where the layer tapers to zero height, since its two
            // boundary faces already meet there
            let sections = &limb.sections()[layer.range.clone()];
            mesh.add_solid(sections, layer_index, layer_index + 1, !layer.tapered_start, !layer.tapered_end);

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
    // of the surface is inside has no answer. Here only the outside of the limb is
    // meshed, so every edge belongs to two triangles and the solid can be filled.
    //
    // The outermost boundaries bound the limb whatever the layers do in between, since
    // a layer that tapers out does not move them, it only meets its neighbour.
    pub fn shell(limb: &SampledLimbGeometry) -> Self {
        let mut mesh = Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
            groups: Vec::new(),
        };

        mesh.add_solid(limb.sections(), 0, limb.layers().len(), true, true);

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

    // Adds a closed surface between two boundaries of the limb, over the given sections.
    //
    // Four faces run along the limb and a cap closes each end, unless the caller asks
    // for it to be left open because the two boundaries already meet there.
    fn add_solid(&mut self, sections: &[LimbSection], back: usize, belly: usize, cap_start: bool, cap_end: bool) {
        // The order of the two rows decides which way the triangles of a face point, and
        // is chosen here so that all of them face out of the solid
        self.add_strip(sections, (back, LEFT), (back, RIGHT));
        self.add_strip(sections, (belly, RIGHT), (belly, LEFT));
        self.add_strip(sections, (belly, LEFT), (back, LEFT));
        self.add_strip(sections, (back, RIGHT), (belly, RIGHT));

        if cap_start {
            self.add_cap(&sections[0], back, belly, false);
        }
        if cap_end {
            self.add_cap(&sections[sections.len() - 1], back, belly, true);
        }
    }

    // Adds the triangles between two rows of points that run along the limb, with one
    // point of each row per section.
    //
    // The triangles are wound so that their normal is the direction along the limb
    // crossed with the direction from the first row to the second. Naming the rows in
    // the right order is therefore how the caller makes a face point outwards.
    fn add_strip(&mut self, sections: &[LimbSection], row0: (usize, usize), row1: (usize, usize)) {
        let mut indices: Vec<[u32; 2]> = Vec::with_capacity(sections.len());

        for section in sections {
            let position0 = section.bounds[row0.0][row0.1];
            let position1 = section.bounds[row1.0][row1.1];

            // Where the layer has tapered to zero height the two rows meet in a single
            // point, which both of them then share. The shared vertex still borders one
            // triangle that is not degenerate and so still gets a usable normal.
            let index0 = self.add_vertex(position0);
            let index1 = if position1 == position0 { index0 } else { self.add_vertex(position1) };

            indices.push([index0, index1]);
        }

        for pair in indices.windows(2) {
            let [a, b] = pair[0];
            let [c, d] = pair[1];

            self.add_triangle([a, c, d]);
            self.add_triangle([a, d, b]);
        }
    }

    // Adds the quad that closes off one end of a layer. The two boundaries swap roles
    // between the two ends, which turns the quad around so that both caps face outwards.
    fn add_cap(&mut self, section: &LimbSection, back: usize, belly: usize, at_end: bool) {
        let corners = if at_end {
            [(belly, LEFT), (belly, RIGHT), (back, RIGHT), (back, LEFT)]
        }
        else {
            [(belly, RIGHT), (belly, LEFT), (back, LEFT), (back, RIGHT)]
        };

        let corners = corners.map(|(boundary, side)| self.add_vertex(section.bounds[boundary][side]));

        self.add_triangle([corners[0], corners[1], corners[2]]);
        self.add_triangle([corners[0], corners[2], corners[3]]);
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
    // Since a position is only shared by triangles of the same face, this smooths the
    // shading within a face without rounding off the edges between them.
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
