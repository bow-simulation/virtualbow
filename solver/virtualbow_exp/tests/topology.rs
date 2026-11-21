// Checks the topology built from a sampled limb. These are the properties that make it a
// valid boundary representation: every face is bounded by a connected loop, every solid is
// closed and consistently oriented, nothing exists twice, and wherever two layers touch
// they share one interface.

use std::collections::{HashMap, HashSet};

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer};
use virtualbow_exp::examples::{simple_limb, tapered_limb};
use virtualbow_exp::sampling::{SampledLimbGeometry, Vector3, LEFT, RIGHT};
use virtualbow_exp::topology::{EdgeKind, LimbTopology, Surface};

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn sampled(model: &BowModel) -> SampledLimbGeometry {
    let geometry = LimbGeometry::new(model).expect("The example model is valid");
    SampledLimbGeometry::new(&geometry, TOLERANCE)
}

// Two adjacent layers vanishing and a third appearing at the same section, so that four
// boundaries coincide there
fn crossing_model() -> BowModel {
    let mut model = simple_limb();
    model.section.layers = vec![
        Layer::new("Back", "Glass Fibre", Height::constant(0.002)),
        Layer::new("A", "Maple", Height::new(vec![[0.0, 0.004], [0.5, 0.0]])),
        Layer::new("B", "Bamboo", Height::new(vec![[0.0, 0.003], [0.5, 0.0]])),
        Layer::new("C", "Maple", Height::new(vec![[0.5, 0.0], [1.0, 0.004]])),
    ];

    model
}

// Limbs whose layers between them begin and end in every way the bow model allows
fn limbs() -> Vec<(&'static str, SampledLimbGeometry)> {
    vec![
        ("simple", sampled(&simple_limb())),
        ("tapered", sampled(&tapered_limb())),
        ("crossing", sampled(&crossing_model())),
    ]
}

// The vertices that the edges of a face's loop run between, in the order of the loop
fn loop_steps(topology: &LimbTopology, face: usize) -> Vec<(usize, usize)> {
    topology.faces()[face].edges.iter().map(|oriented| {
        let edge = topology.edges()[oriented.edge];
        if oriented.forward { (edge.start, edge.end) } else { (edge.end, edge.start) }
    }).collect()
}

// Direction along the limb at the given section, toward the tip
fn along(limb: &SampledLimbGeometry, section: usize) -> Vector3 {
    let sections = limb.sections();
    let (from, to) = if section + 1 < sections.len() { (section, section + 1) } else { (section - 1, section) };

    sections[to].bounds[0][LEFT] - sections[from].bounds[0][LEFT]
}

// The edges that bound a face, regardless of their orientation
fn edges_of(topology: &LimbTopology, face: usize) -> Vec<usize> {
    let mut result: Vec<usize> = topology.faces()[face].edges.iter().map(|oriented| oriented.edge).collect();
    result.sort_unstable();

    result
}

#[test]
fn test_one_solid_per_layer() {
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        assert_eq!(topology.solids().len(), limb.layers().len(), "{name}: wrong number of solids");
        for (index, solid) in topology.solids().iter().enumerate() {
            assert_eq!(solid.layer, index, "{name}: the solids are not in the order of the layers");
        }
    }
}

#[test]
fn test_edges_run_the_way_their_kind_says() {
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        for (index, edge) in topology.edges().iter().enumerate() {
            let start = topology.vertices()[edge.start];
            let end = topology.vertices()[edge.end];

            match edge.kind {
                // Forward along the limb on one side. A vertex can lie on a lower boundary
                // than the rail, where the boundary coincides with that one at the section.
                EdgeKind::Rail { boundary, side } => {
                    assert!(start.section < end.section, "{name}: rail {index} does not run along the limb");
                    assert!(start.side == side && end.side == side, "{name}: rail {index} changes sides");
                    assert!(start.boundary <= boundary && end.boundary <= boundary, "{name}: rail {index} leaves its boundary");
                }

                // Across one boundary at one section, from the right side to the left
                EdgeKind::Width => {
                    assert_eq!(start.section, end.section, "{name}: width edge {index} spans two sections");
                    assert_eq!(start.boundary, end.boundary, "{name}: width edge {index} spans two boundaries");
                    assert_eq!((start.side, end.side), (RIGHT, LEFT), "{name}: width edge {index} runs the wrong way");
                }

                // Through a layer at one section and on one side, from the back to the belly
                EdgeKind::Height => {
                    assert_eq!(start.section, end.section, "{name}: height edge {index} spans two sections");
                    assert_eq!(start.side, end.side, "{name}: height edge {index} changes sides");
                    assert!(start.boundary < end.boundary, "{name}: height edge {index} does not run from back to belly");
                }
            }
        }
    }
}

#[test]
fn test_face_loops_are_connected() {
    // Each edge of a loop has to end where the next one begins, and the last one where the
    // first begins
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        for face in 0..topology.faces().len() {
            let steps = loop_steps(&topology, face);
            for k in 0..steps.len() {
                let next = steps[(k + 1) % steps.len()];
                assert_eq!(steps[k].1, next.0, "{name}: the loop of face {face} breaks after edge {k}");
            }
        }
    }
}

#[test]
fn test_every_solid_is_closed_and_consistently_oriented() {
    // A closed shell whose faces agree on which side is outside traverses each of its edges
    // exactly once in each direction
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        for solid in topology.solids() {
            let mut uses: HashMap<(usize, bool), usize> = HashMap::new();
            for &face in &solid.faces {
                for oriented in &topology.faces()[face].edges {
                    *uses.entry((oriented.edge, oriented.forward)).or_default() += 1;
                }
            }

            let edges: HashSet<usize> = uses.keys().map(|&(edge, _)| edge).collect();
            for edge in edges {
                let forward = uses.get(&(edge, true)).copied().unwrap_or(0);
                let backward = uses.get(&(edge, false)).copied().unwrap_or(0);

                assert!(
                    forward == 1 && backward == 1,
                    "{name}: edge {edge} of layer {} is traversed {forward} times forward and {backward} times backward",
                    solid.layer
                );
            }
        }
    }
}

#[test]
fn test_faces_point_out_of_their_solid() {
    // Each solid traverses every one of its edges once in each direction, so its faces agree
    // on which side is the outside, and seeing some of them point outward settles it for
    // all. The sides are taken for that, because the direction across the width does not
    // turn with the profile the way the direction through the height does, and so are the
    // caps, which are flat.
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        for (solid, layer) in topology.solids().iter().zip(limb.layers()) {
            for &face in &solid.faces {
                // The vector area of the loop, which points to the side that the loop runs
                // counterclockwise around
                let corners: Vec<Vector3> = loop_steps(&topology, face).iter().map(|&(from, _)| {
                    let vertex = topology.vertices()[from];
                    limb.sections()[vertex.section].bounds[vertex.boundary][vertex.side]
                }).collect();

                let area: Vector3 = (0..corners.len()).map(|k| corners[k].cross(&corners[(k + 1) % corners.len()])).sum();

                // How far the face points outward: to the left or right of the limb for a side,
                // toward the root or the tip for a cap
                let outward = match topology.surfaces()[topology.faces()[face].surface] {
                    Surface::Side { side, .. } => if side == LEFT { area.z } else { -area.z },
                    Surface::Section(section) => {
                        let toward_tip = area.dot(&along(&limb, section));
                        if section == layer.range.start { -toward_tip } else { toward_tip }
                    }
                    Surface::Boundary(_) => continue,
                };

                assert!(outward > 0.0, "{name}: face {face} of layer {} points into it", layer.name);
            }
        }
    }
}

#[test]
fn test_nothing_exists_twice() {
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        // No two vertices at the same point, which is what sharing them across coinciding
        // boundaries and across touching layers amounts to
        let positions: HashSet<[u64; 3]> = topology.vertices().iter()
            .map(|vertex| limb.sections()[vertex.section].bounds[vertex.boundary][vertex.side])
            .map(|position| [position.x.to_bits(), position.y.to_bits(), position.z.to_bits()])
            .collect();

        assert_eq!(positions.len(), topology.vertices().len(), "{name}: two vertices lie at the same point");

        // Two edges may connect the same vertices, where a layer tapers in and out again
        // between them, but then they lie on different curves
        let edges: HashSet<_> = topology.edges().iter().collect();
        assert_eq!(edges.len(), topology.edges().len(), "{name}: an edge exists twice");

        let surfaces: HashSet<_> = topology.surfaces().iter().collect();
        assert_eq!(surfaces.len(), topology.surfaces().len(), "{name}: a surface exists twice");
    }
}

#[test]
fn test_everything_is_used() {
    // Nothing is created that no face or solid refers to, which would end up as an entity
    // dangling in the exported file
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        let used_vertices: HashSet<usize> = topology.edges().iter().flat_map(|edge| [edge.start, edge.end]).collect();
        assert_eq!(used_vertices.len(), topology.vertices().len(), "{name}: a vertex is not part of any edge");

        let used_edges: HashSet<usize> = topology.faces().iter().flat_map(|face| face.edges.iter().map(|oriented| oriented.edge)).collect();
        assert_eq!(used_edges.len(), topology.edges().len(), "{name}: an edge does not bound any face");

        let used_surfaces: HashSet<usize> = topology.faces().iter().map(|face| face.surface).collect();
        assert_eq!(used_surfaces.len(), topology.surfaces().len(), "{name}: a surface carries no face");

        // Each face belongs to exactly one solid
        let mut owners = vec![0; topology.faces().len()];
        for solid in topology.solids() {
            for &face in &solid.faces {
                owners[face] += 1;
            }
        }

        assert!(owners.iter().all(|&count| count == 1), "{name}: a face does not belong to exactly one solid");
    }
}

#[test]
fn test_touching_layers_share_their_interface() {
    // Wherever two layers touch, the face of one and the face of the other lie on the same
    // surface and are bounded by the same edges, rather than merely lying in the same place.
    //
    // Simple: back against core and core against belly. Tapered: back against each of the
    // other three, fade out against the lens, and the lens against fade in. Crossing: back
    // against A, A against B, and back against C once the other two have vanished.
    let expected = [("simple", 2), ("tapered", 5), ("crossing", 3)];

    for ((name, limb), (expected_name, expected_count)) in limbs().into_iter().zip(expected) {
        assert_eq!(name, expected_name);
        let topology = LimbTopology::new(&limb);

        let mut interfaces = 0;
        for (i, a) in topology.solids().iter().enumerate() {
            for b in &topology.solids()[i + 1..] {
                for &fa in &a.faces {
                    for &fb in &b.faces {
                        let same_surface = topology.faces()[fa].surface == topology.faces()[fb].surface;
                        if same_surface && edges_of(&topology, fa) == edges_of(&topology, fb) {
                            interfaces += 1;
                        }
                    }
                }
            }
        }

        assert_eq!(interfaces, expected_count, "{name}: unexpected number of shared interfaces");
    }
}

#[test]
fn test_layers_are_capped_exactly_where_they_do_not_taper() {
    // A layer that tapers out is closed by its two boundary faces meeting in an edge, so it
    // gets a cap only at an end where it keeps its height
    for (name, limb) in limbs() {
        let topology = LimbTopology::new(&limb);

        for (solid, layer) in topology.solids().iter().zip(limb.layers()) {
            let caps: Vec<usize> = solid.faces.iter()
                .filter_map(|&face| match topology.surfaces()[topology.faces()[face].surface] {
                    Surface::Section(section) => Some(section),
                    _ => None,
                })
                .collect();

            let mut expected = Vec::new();
            if !layer.tapered_start {
                expected.push(layer.range.start);
            }
            if !layer.tapered_end {
                expected.push(layer.range.end - 1);
            }

            assert_eq!(caps, expected, "{name}: layer {} is capped in the wrong places", layer.name);
        }
    }
}

#[test]
fn test_coinciding_boundaries_share_their_vertices() {
    // Where two layers vanish and a third appears at the same section, the four boundaries
    // between them coincide there and leave only the back and the boundary below it, each
    // with a vertex on both sides
    let limb = sampled(&crossing_model());
    let topology = LimbTopology::new(&limb);

    let section = limb.layers()[1].range.end - 1;
    assert_eq!(limb.layers()[2].range.end - 1, section, "The two layers do not vanish at the same section");
    assert_eq!(limb.layers()[3].range.start, section, "The third layer does not appear where the others vanish");

    let mut found: Vec<(usize, usize)> = topology.vertices().iter()
        .filter(|vertex| vertex.section == section)
        .map(|vertex| (vertex.boundary, vertex.side))
        .collect();

    found.sort_unstable();
    assert_eq!(found, [(0, LEFT), (0, RIGHT), (1, LEFT), (1, RIGHT)]);
}
