// Checks the triangle mesh built from a sampled limb geometry. The properties tested are the
// ones an exporter and a renderer rely on: every layer is a closed surface, wound so
// that it faces outwards, with normals that are smooth within a face and sharp across
// the edges between them.

use std::collections::{HashMap, HashSet};

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::BowModel;
use virtualbow_exp::sampling::{SampledLimbGeometry, Section, LEFT, RIGHT};
use virtualbow_exp::mesh::{MeshGroup, TriangleMesh, Vertex};

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn mesh_of(model: &BowModel) -> (SampledLimbGeometry, TriangleMesh) {
    let geometry = LimbGeometry::new(model).expect("The example model is valid");
    let limb = SampledLimbGeometry::new(&geometry, TOLERANCE);
    let mesh = TriangleMesh::new(&limb);

    (limb, mesh)
}

fn simple() -> (SampledLimbGeometry, TriangleMesh) {
    mesh_of(&virtualbow_exp::examples::simple_limb())
}

// The same limb, but with layers that begin and end in every possible way
fn tapered() -> (SampledLimbGeometry, TriangleMesh) {
    mesh_of(&virtualbow_exp::examples::tapered_limb())
}

// The same limbs, meshed as one solid without the layers inside
fn shells() -> [(SampledLimbGeometry, TriangleMesh); 2] {
    [simple(), tapered()].map(|(limb, _)| {
        let shell = TriangleMesh::shell(&limb);
        (limb, shell)
    })
}

// A position as an exact key, so that vertices which two faces placed at the same point
// can be recognized as coincident. Coinciding positions are computed from the same
// numbers and are therefore equal bit for bit.
type Position = [u64; 3];

fn position_of(vertex: &Vertex) -> Position {
    [vertex.position.x.to_bits(), vertex.position.y.to_bits(), vertex.position.z.to_bits()]
}

// Volume enclosed by a group, from the divergence theorem over its triangles. It comes
// out positive exactly when they are wound counterclockwise as seen from outside.
fn volume_of(mesh: &TriangleMesh, group: &MeshGroup) -> f64 {
    triangles_of(mesh, group).iter()
        .map(|corners| corners.map(|i| mesh.vertices()[i as usize].position))
        .map(|[a, b, c]| a.dot(&b.cross(&c))/6.0)
        .sum()
}

// The triangles of one group, as triples of vertex indices
fn triangles_of<'a>(mesh: &'a TriangleMesh, group: &MeshGroup) -> &'a [[u32; 3]] {
    &mesh.triangles()[group.triangles.clone()]
}

#[test]
fn test_groups_match_the_layers() {
    for (limb, mesh) in [simple(), tapered()] {
        assert_eq!(mesh.groups().len(), limb.layers().len());

        // The groups carry the layer names and colours, in the original order
        for (group, layer) in mesh.groups().iter().zip(limb.layers()) {
            assert_eq!(group.name, layer.name);
            assert_eq!(group.colour, layer.colour);
        }

        // Together they cover every triangle exactly once, without gaps or overlap
        let mut next = 0;
        for group in mesh.groups() {
            assert_eq!(group.triangles.start, next, "Group {} does not follow the previous one", group.name);
            assert!(!group.triangles.is_empty(), "Group {} has no triangles", group.name);
            next = group.triangles.end;
        }

        assert_eq!(next, mesh.triangles().len());
    }
}

#[test]
fn test_every_layer_is_a_closed_surface() {
    // A closed and consistently oriented surface traverses each of its edges once in
    // each direction. Comparing positions rather than indices is what makes this work
    // across the seam where a strip meets a cap, since the two have their own vertices.
    for (_, mesh) in [simple(), tapered()] {
        for group in mesh.groups() {
            let mut edges: HashMap<(Position, Position), i32> = HashMap::new();

            for &corners in triangles_of(&mesh, group) {
                let [a, b, c] = corners.map(|i| position_of(&mesh.vertices()[i as usize]));

                for (from, to) in [(a, b), (b, c), (c, a)] {
                    // Count the two directions of an edge against each other, so that a
                    // closed surface leaves nothing behind
                    let (key, delta) = if from <= to { ((from, to), 1) } else { ((to, from), -1) };
                    *edges.entry(key).or_default() += delta;
                }
            }

            let open: Vec<_> = edges.iter().filter(|(_, &count)| count != 0).collect();
            assert!(open.is_empty(), "Group {} has {} unmatched edges", group.name, open.len());
        }
    }
}

#[test]
fn test_every_layer_is_wound_outwards() {
    for (limb, mesh) in [simple(), tapered()] {
        for (group, layer) in mesh.groups().iter().zip(limb.layers()) {
            let volume = volume_of(&mesh, group);
            assert!(volume > 0.0, "Layer {} has volume {volume}, so it is wound inside out", layer.name);
        }
    }
}

#[test]
fn test_volumes_agree_with_a_direct_quadrature() {
    // Summing cross section areas along the limb arrives at the volume by a completely
    // different route than the divergence theorem does. Agreeing to a fraction of a
    // percent rules out a surface that is closed and consistently wound but does not
    // enclose the solid the limb describes.
    for (limb, mesh) in [simple(), tapered()] {
        for (index, (group, layer)) in mesh.groups().iter().zip(limb.layers()).enumerate() {
            // Height times width, and the distance the cross section travels
            let area = |section: &Section| {
                let boundaries = &section.boundaries;
                (boundaries[index][LEFT] - boundaries[index + 1][LEFT]).norm()*(boundaries[index][LEFT].z - boundaries[index][RIGHT].z)
            };
            let centre = |section: &Section| {
                0.5*(section.boundaries[index][LEFT] + section.boundaries[index + 1][LEFT])
            };

            let quadrature: f64 = limb.sections()[limb.layer_sections(index)].windows(2)
                .map(|pair| 0.5*(area(&pair[0]) + area(&pair[1]))*(centre(&pair[1]) - centre(&pair[0])).norm())
                .sum();

            let volume = volume_of(&mesh, group);
            let error = (volume - quadrature).abs()/quadrature;

            assert!(error < 0.01, "Layer {} encloses {volume} against {quadrature} from quadrature", layer.name);
        }
    }
}

#[test]
fn test_no_triangle_is_degenerate() {
    // Where a layer tapers out, a quad of the strip collapses into a single triangle
    // and the leftover has to be dropped rather than emitted with zero area
    for (_, mesh) in [simple(), tapered()] {
        for (index, corners) in mesh.triangles().iter().enumerate() {
            let [a, b, c] = corners.map(|i| mesh.vertices()[i as usize].position);
            let area = 0.5*(b - a).cross(&(c - a)).norm();

            assert!(area > 0.0, "Triangle {index} has no area");
        }
    }
}

#[test]
fn test_normals_are_unit_length_and_face_outwards() {
    for (_, mesh) in [simple(), tapered()] {
        for (index, vertex) in mesh.vertices().iter().enumerate() {
            let norm = vertex.normal.norm();
            assert!((norm - 1.0).abs() < 1e-12, "Vertex {index} has a normal of length {norm}");
        }

        // A vertex normal is an average over the triangles at that vertex, so it has to
        // agree with each of them on which side of the surface is the outside
        for (index, corners) in mesh.triangles().iter().enumerate() {
            let [a, b, c] = corners.map(|i| mesh.vertices()[i as usize].position);
            let face = (b - a).cross(&(c - a)).normalize();

            for &corner in corners {
                let vertex = &mesh.vertices()[corner as usize];
                assert!(face.dot(&vertex.normal) > 0.0, "Vertex {corner} faces away from triangle {index}");
            }
        }
    }
}

#[test]
fn test_edges_between_faces_stay_sharp() {
    // The four corners of a cross section belong to two faces each, and those faces
    // meet at a right angle there. Both need their own vertex, or averaging the normals
    // would round the edge off.
    let (_, mesh) = simple();

    let mut vertices_at: HashMap<Position, Vec<usize>> = HashMap::new();
    for (index, vertex) in mesh.vertices().iter().enumerate() {
        vertices_at.entry(position_of(vertex)).or_default().push(index);
    }

    let shared = vertices_at.values().filter(|indices| indices.len() > 1).count();
    assert!(shared > 0, "No position is shared between faces, so the mesh has no edges");

    // Wherever a position carries more than one vertex, at least two of them disagree
    // about the normal, which is the whole reason for keeping them apart
    for indices in vertices_at.values().filter(|indices| indices.len() > 1) {
        let normals: Vec<_> = indices.iter().map(|&i| mesh.vertices()[i].normal).collect();
        let distinct = normals.iter().any(|normal| (normal - normals[0]).norm() > 1e-9);

        assert!(distinct, "All vertices at a shared position have the same normal");
    }
}

#[test]
fn test_vertices_come_from_the_sampling() {
    // The mesh only connects points that the limb already computed, it does not invent
    // geometry of its own
    for (limb, mesh) in [simple(), tapered()] {
        let known: HashSet<Position> = limb.sections().iter()
            .flat_map(|section| &section.boundaries)
            .flatten()
            .map(|point| [point.x.to_bits(), point.y.to_bits(), point.z.to_bits()])
            .collect();

        for (index, vertex) in mesh.vertices().iter().enumerate() {
            assert!(known.contains(&position_of(vertex)), "Vertex {index} is not a point of the limb");
        }
    }
}

#[test]
fn test_tapered_layers_are_not_capped() {
    // A layer that tapers out is closed by its own faces meeting in an edge. A cap
    // there would lie in the plane of the end section, so no triangle may.
    let (limb, mesh) = tapered();

    for (index, (group, layer)) in mesh.groups().iter().zip(limb.layers()).enumerate() {
        let extent = limb.layer_sections(index);
        for section in [extent.start, extent.end - 1] {
            // At a taper the two boundaries of the layer meet, so its cross section
            // there is a line rather than a rectangle and carries just two points
            let boundaries = &limb.sections()[section].boundaries;
            if boundaries[index] != boundaries[index + 1] {
                continue;
            }

            let ends: HashSet<Position> = [boundaries[0], boundaries[boundaries.len() - 1]].iter()
                .flatten()
                .map(|point| [point.x.to_bits(), point.y.to_bits(), point.z.to_bits()])
                .collect();

            let capped = triangles_of(&mesh, group).iter()
                .map(|corners| corners.map(|i| position_of(&mesh.vertices()[i as usize])))
                .any(|corners| corners.iter().all(|corner| ends.contains(corner)));

            assert!(!capped, "Layer {} has a cap where it tapers out", layer.name);
        }
    }
}

#[test]
fn test_the_shell_is_one_solid_covering_the_whole_limb() {
    for (limb, shell) in shells() {
        assert_eq!(shell.groups().len(), 1, "The shell is more than one group");
        assert_eq!(shell.groups()[0].triangles, 0..shell.triangles().len());

        // The interfaces between the layers are not in it. Of the triangles that reach
        // across the width of the limb, which are the ones that could lie on one, each is
        // either on the outermost boundaries or on a cap, within a single cross section.
        let outer: HashSet<Position> = limb.sections().iter()
            .flat_map(|section| [section.boundaries[0], section.boundaries[section.boundaries.len() - 1]])
            .flatten()
            .map(|point| [point.x.to_bits(), point.y.to_bits(), point.z.to_bits()])
            .collect();

        let section_of: HashMap<Position, usize> = limb.sections().iter().enumerate()
            .flat_map(|(index, section)| section.boundaries.iter().flatten().map(move |point| ([point.x.to_bits(), point.y.to_bits(), point.z.to_bits()], index)))
            .collect();

        for (index, corners) in shell.triangles().iter().enumerate() {
            let corners = corners.map(|i| &shell.vertices()[i as usize]);

            let across = corners.iter().any(|vertex| vertex.position.z > 0.0) && corners.iter().any(|vertex| vertex.position.z < 0.0);
            let outside = corners.iter().all(|vertex| outer.contains(&position_of(vertex)));
            let cap = corners.iter().all(|vertex| section_of[&position_of(vertex)] == section_of[&position_of(corners[0])]);

            assert!(!across || outside || cap, "Triangle {index} lies inside the limb");
        }
    }
}

#[test]
fn test_the_shell_is_manifold_where_the_layered_mesh_is_not() {
    // Two layers that touch cover their interface from either side, so welding the
    // vertices leaves those edges with four triangles. The shell has no interfaces in
    // it and every edge belongs to exactly two, which is what a slicer needs.
    for ((_, layered), (_, shell)) in [simple(), tapered()].into_iter().zip(shells()) {
        assert!(worst_edge(&layered) > 2, "The layered mesh has no interface edges after all");
        assert_eq!(worst_edge(&shell), 2, "The shell has an edge that is not shared by exactly two triangles");
    }
}

#[test]
fn test_the_shell_encloses_what_the_layers_add_up_to() {
    // The two meshes describe the same solid by different routes, one as a stack of
    // layers and one as its outside, so they have to agree on its volume
    for ((limb, layered), (_, shell)) in [simple(), tapered()].into_iter().zip(shells()) {
        let layers: f64 = layered.groups().iter().map(|group| volume_of(&layered, group)).sum();
        let outside = volume_of(&shell, &shell.groups()[0]);

        let error = (outside - layers).abs()/layers;
        assert!(error < 1e-3, "The shell encloses {outside} against {layers} from the layers ({} layers)", limb.layers().len());
    }
}

// The largest number of triangles that any edge of the mesh belongs to, with vertices
// welded onto their position the way a slicer does
fn worst_edge(mesh: &TriangleMesh) -> usize {
    let mut edges: HashMap<(Position, Position), usize> = HashMap::new();

    for corners in mesh.triangles() {
        let [a, b, c] = corners.map(|i| position_of(&mesh.vertices()[i as usize]));

        for (from, to) in [(a, b), (b, c), (c, a)] {
            let edge = if from <= to { (from, to) } else { (to, from) };
            *edges.entry(edge).or_default() += 1;
        }
    }

    edges.into_values().max().expect("A mesh has at least one edge")
}
