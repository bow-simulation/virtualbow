// Checks the structure of the STEP representation built for a limb. These are
// properties of the entity graph rather than of the text, so the file is parsed back
// into entities first.

use std::collections::{HashMap, HashSet};

use nalgebra::Vector3;
use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer};
use virtualbow_exp::sampling::SampledLimbGeometry;
use virtualbow_exp::step::limb::convert_to_step;

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

// A bow model with three layers and a profile made of a straight and a curved segment,
// so that the export is exercised with several layers and a curvature discontinuity
fn example_model() -> BowModel {
    virtualbow_exp::examples::simple_limb()
}

fn example_limb() -> SampledLimbGeometry {
    let model = example_model();
    let geometry = LimbGeometry::new(&model).expect("The example model is valid");

    SampledLimbGeometry::new(&geometry, TOLERANCE)
}

// One entity instance of the data section, split into its type and its arguments
struct Instance {
    keyword: String,
    arguments: String,
}

impl Instance {
    // Entity references occurring in the arguments, in order of appearance
    fn references(&self) -> Vec<usize> {
        let mut result = Vec::new();

        for (i, c) in self.arguments.char_indices() {
            if c == '#' {
                let digits: String = self.arguments[i + 1..].chars().take_while(char::is_ascii_digit).collect();
                result.push(digits.parse().expect("Reference has a number"));
            }
        }

        result
    }

    // Contents of the first parenthesized group, split at the commas
    fn values(&self) -> Vec<&str> {
        let begin = self.arguments.find('(').expect("Arguments contain a group") + 1;
        let end = self.arguments[begin..].find(')').expect("Group is closed") + begin;

        self.arguments[begin..end].split(',').collect()
    }

    // Parenthesized groups within the argument list, in order of appearance
    fn groups(&self) -> Vec<String> {
        let mut result = Vec::new();
        let mut current = String::new();
        let mut depth = 0;

        for c in self.arguments.chars() {
            match c {
                '(' => {
                    depth += 1;
                    if depth == 2 {
                        current.clear();
                    }
                }
                ')' => {
                    if depth == 2 {
                        result.push(current.clone());
                    }
                    depth -= 1;
                }
                _ if depth == 2 => current.push(c),
                _ => {}
            }
        }

        result
    }
}

// The coordinates of a point or the ratios of a direction
fn coordinates(instance: &Instance) -> Vector3<f64> {
    let values: Vec<f64> = instance.values().iter().skip(1)
        .map(|v| v.trim_matches(|c| c == '(' || c == ')').replace('E', "e").parse().expect("Coordinate is a valid real"))
        .collect();

    Vector3::new(values[0], values[1], values[2])
}

// Parses the data section into a map from entity number to instance
fn parse(source: &str) -> HashMap<usize, Instance> {
    let mut result = HashMap::new();
    let mut inside = false;

    for line in source.lines() {
        if line == "DATA;" {
            inside = true;
            continue;
        }
        if line == "ENDSEC;" {
            inside = false;
            continue;
        }
        if !inside {
            continue;
        }

        let (id, definition) = line.split_once('=').expect("Line is an entity instance");
        let id: usize = id.trim_start_matches('#').parse().expect("Entity has a number");
        let definition = definition.strip_suffix(';').expect("Line ends with a semicolon");

        // Complex instances such as (NAMED_UNIT(..)SI_UNIT(..)) have no single keyword
        let (keyword, arguments) = match definition.split_once('(') {
            Some((keyword, arguments)) if !keyword.is_empty() => (keyword.to_string(), format!("({arguments}")),
            _ => (String::new(), definition.to_string()),
        };

        result.insert(id, Instance { keyword, arguments });
    }

    result
}

fn converted(limb: &SampledLimbGeometry) -> (String, HashMap<usize, Instance>) {
    let step = convert_to_step(limb, "Limb", "VirtualBow 0.10", "2026-09-05T12:00:00").expect("The limb converts");

    let mut output = Vec::new();
    step.write(&mut output).expect("Writing to a vector can't fail");

    let source = String::from_utf8(output).expect("Output is valid UTF-8");
    let entities = parse(&source);

    (source, entities)
}

fn example() -> (String, HashMap<usize, Instance>) {
    converted(&example_limb())
}

// The same limb, but with the core layer tapering out to zero height at 0.6
fn tapered_core_limb() -> SampledLimbGeometry {
    let mut model = example_model();
    model.section.layers[1] = Layer::new("Core", "Maple", Height::new(vec![[0.0, 0.010], [0.6, 0.0]]));

    let geometry = LimbGeometry::new(&model).expect("The model is valid");
    SampledLimbGeometry::new(&geometry, TOLERANCE)
}

// A limb with a layer of every kind: spanning, tapering out, tapering in and out, and
// tapering in
fn mixed_limb() -> SampledLimbGeometry {
    let model = virtualbow_exp::examples::tapered_limb();
    let geometry = LimbGeometry::new(&model).expect("The model is valid");

    SampledLimbGeometry::new(&geometry, TOLERANCE)
}

// Edges of the given face, without their orientation
fn edges_of(entities: &HashMap<usize, Instance>, face: usize) -> HashSet<usize> {
    let bound = entities[&face].references()[0];
    let edge_loop = entities[&bound].references()[0];

    entities[&edge_loop].references().iter().map(|oriented| entities[oriented].references()[0]).collect()
}

// Groups the faces of the named solids by the set of edges bounding them. Faces that
// coincide must come in pairs from two different solids and refer to the same surface,
// which is what makes an interface shared rather than merely coincident. Returns the
// number of such interfaces.
fn shared_interfaces(entities: &HashMap<usize, Instance>, source: &str, names: &[&str]) -> usize {
    let mut by_edges: HashMap<Vec<usize>, Vec<(usize, usize, String)>> = HashMap::new();
    for name in names {
        for (face, surface, _) in faces_of(entities, source, name) {
            let mut key: Vec<usize> = edges_of(entities, face).into_iter().collect();
            key.sort_unstable();

            by_edges.entry(key).or_default().push((face, surface, name.to_string()));
        }
    }

    let mut interfaces = 0;
    for faces in by_edges.values() {
        if faces.len() == 1 {
            continue;
        }

        assert_eq!(faces.len(), 2, "More than two faces share the same edges: {faces:?}");
        let (first, surface_first, name_first) = &faces[0];
        let (second, surface_second, name_second) = &faces[1];

        assert_ne!(name_first, name_second, "Faces #{first} and #{second} of layer {name_first} coincide");
        assert_eq!(
            surface_first, surface_second,
            "Faces #{first} of {name_first} and #{second} of {name_second} coincide but lie on different surfaces"
        );

        interfaces += 1;
    }

    interfaces
}

// Asserts that every edge of the given solid is used by exactly two of its faces, which
// is what makes the shell closed
fn assert_closed(entities: &HashMap<usize, Instance>, faces: &[(usize, usize, usize)], name: &str) {
    let mut usage: HashMap<usize, usize> = HashMap::new();
    for &(face, _, _) in faces {
        for edge in edges_of(entities, face) {
            *usage.entry(edge).or_default() += 1;
        }
    }

    for (edge, count) in usage {
        assert_eq!(count, 2, "Edge #{edge} of layer {name} is used {count} times instead of twice");
    }
}

// Faces of the solid with the given name, as (face id, surface id, number of edges)
fn faces_of(entities: &HashMap<usize, Instance>, source: &str, name: &str) -> Vec<(usize, usize, usize)> {
    let solid = of_type(entities, "MANIFOLD_SOLID_BREP").into_iter()
        .find(|(id, _)| source.lines().any(|l| l.starts_with(&format!("#{id}=")) && l.contains(&format!("'{name}'"))))
        .map(|(_, solid)| solid)
        .unwrap_or_else(|| panic!("No solid named {name}"));

    let shell = solid.references()[0];

    entities[&shell].references().iter().map(|&face| {
        let references = entities[&face].references();
        let bound = references[0];
        let surface = references[1];
        let edge_loop = entities[&bound].references()[0];

        (face, surface, entities[&edge_loop].references().len())
    }).collect()
}

fn of_type<'a>(entities: &'a HashMap<usize, Instance>, keyword: &str) -> Vec<(usize, &'a Instance)> {
    let mut result: Vec<(usize, &Instance)> = entities.iter()
        .filter(|(_, instance)| instance.keyword == keyword)
        .map(|(&id, instance)| (id, instance))
        .collect();

    result.sort_by_key(|&(id, _)| id);
    result
}

#[test]
fn test_referential_integrity() {
    // Every referenced entity must exist, which catches indices that ran off the end
    let (_, entities) = example();
    assert!(!entities.is_empty(), "The file has entities");

    for (id, instance) in &entities {
        for reference in instance.references() {
            assert!(entities.contains_key(&reference), "Entity #{id} references #{reference}, which does not exist");
        }
    }

    // Entity numbers are consecutive, starting at one
    for id in 1..=entities.len() {
        assert!(entities.contains_key(&id), "Entity #{id} is missing");
    }
}

#[test]
fn test_entity_counts() {
    // The example limb has four layer boundaries and therefore three layers
    let (_, entities) = example();
    let boundaries = 4;
    let layers = 3;

    assert_eq!(of_type(&entities, "MANIFOLD_SOLID_BREP").len(), layers);
    assert_eq!(of_type(&entities, "CLOSED_SHELL").len(), layers);
    assert_eq!(of_type(&entities, "STYLED_ITEM").len(), layers);
    assert_eq!(of_type(&entities, "ADVANCED_FACE").len(), 6*layers);

    // One curve per boundary and side
    assert_eq!(of_type(&entities, "B_SPLINE_CURVE_WITH_KNOTS").len(), 2*boundaries);

    // One horizontal surface per boundary, plus a left and right surface per layer
    assert_eq!(of_type(&entities, "B_SPLINE_SURFACE_WITH_KNOTS").len(), boundaries + 2*layers);

    // The section planes are shared between all layers
    assert_eq!(of_type(&entities, "PLANE").len(), 2);
}

#[test]
fn test_shells_are_closed_by_six_faces() {
    let (_, entities) = example();

    for (id, shell) in of_type(&entities, "CLOSED_SHELL") {
        let faces = shell.references();
        assert_eq!(faces.len(), 6, "Shell #{id} has {} faces", faces.len());

        // Each face must be bounded by a loop of four edges
        for face in faces {
            let bound = entities[&face].references()[0];
            let edge_loop = entities[&bound].references()[0];
            let edges = entities[&edge_loop].references();

            assert_eq!(entities[&face].keyword, "ADVANCED_FACE");
            assert_eq!(entities[&edge_loop].keyword, "EDGE_LOOP");
            assert_eq!(edges.len(), 4, "Face #{face} is bounded by {} edges", edges.len());
        }
    }
}

#[test]
fn test_adjacent_layers_share_their_interface_surface() {
    // Layers in contact must reference the same surface entity, so that CAD and FEM
    // software can recognize the interface instead of seeing two coincident faces
    let (_, entities) = example();

    // Only the curved surfaces are of interest here. The two section planes are shared
    // between all layers by construction, adjacent or not.
    let surfaces: Vec<HashSet<usize>> = of_type(&entities, "MANIFOLD_SOLID_BREP").iter().map(|(_, solid)| {
        let shell = solid.references()[0];

        entities[&shell].references().iter().filter_map(|face| {
            let references = entities[face].references();
            assert_eq!(references.len(), 2, "Face #{face} has one bound and one surface");

            let surface = references[1];
            (entities[&surface].keyword == "B_SPLINE_SURFACE_WITH_KNOTS").then_some(surface)
        }).collect()
    }).collect();

    // Four of the six faces of a layer lie on a B-Spline surface
    assert_eq!(surfaces.len(), 3);
    assert!(surfaces.iter().all(|s| s.len() == 4));

    for i in 0..surfaces.len() - 1 {
        let shared: Vec<&usize> = surfaces[i].intersection(&surfaces[i + 1]).collect();
        assert_eq!(shared.len(), 1, "Layers {i} and {} share {} surfaces, expected exactly one", i + 1, shared.len());
    }

    // Layers that are not adjacent must not share a curved surface
    assert_eq!(surfaces[0].intersection(&surfaces[2]).count(), 0);
}

#[test]
fn test_directions_are_normalized() {
    // The prototype emitted raw coordinate differences here
    let (_, entities) = example();
    let limb = example_limb();

    // Six for the two section planes and the lines within them, plus two for the
    // coordinate system of the limb and of each of its layers
    let directions = of_type(&entities, "DIRECTION");
    assert_eq!(directions.len(), 6 + 2*(limb.layers().len() + 1));

    for (id, direction) in directions {
        let ratios: Vec<f64> = direction.values().iter().skip(1)
            .map(|v| v.trim_matches(|c| c == '(' || c == ')').replace('E', "e").parse().expect("Ratio is a valid real"))
            .collect();

        assert_eq!(ratios.len(), 3, "Direction #{id} is three dimensional");

        let norm = ratios.iter().map(|r| r*r).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-12, "Direction #{id} has norm {norm}");
    }
}

#[test]
fn test_faces_agree_with_their_surfaces() {
    // A face states with same_sense whether it points to the side of its surface that the
    // surface's own normal does. That normal follows from how the export parametrizes the
    // surface rather than from the topology, so this is where the two meet and have to be
    // checked against each other.
    for limb in [example_limb(), mixed_limb()] {
        let (_, entities) = converted(&limb);

        let forward = |instance: &Instance| instance.arguments.ends_with(".T.)");
        let point = |vertex: usize| coordinates(&entities[&entities[&vertex].references()[0]]);

        for (id, face) in of_type(&entities, "ADVANCED_FACE") {
            let references = face.references();
            let (bound, surface) = (references[0], references[1]);

            // The corners of the loop, and the vector area it encloses, which points to the
            // side that the loop runs counterclockwise around
            let edge_loop = entities[&bound].references()[0];
            let corners: Vec<Vector3<f64>> = entities[&edge_loop].references().iter().map(|oriented| {
                let ends = entities[&entities[oriented].references()[0]].references();
                point(if forward(&entities[oriented]) { ends[0] } else { ends[1] })
            }).collect();

            let area: Vector3<f64> = (0..corners.len()).map(|k| corners[k].cross(&corners[(k + 1) % corners.len()])).sum();

            // The normal of the surface itself, near the face
            let normal = match entities[&surface].keyword.as_str() {
                "PLANE" => {
                    let placement = entities[&surface].references()[0];
                    coordinates(&entities[&entities[&placement].references()[1]])
                }
                "B_SPLINE_SURFACE_WITH_KNOTS" => {
                    // The control points are the surface's only references, one row for each
                    // end of u with v running along it. The derivatives are taken at the column
                    // closest to the face, since the surface turns with the profile.
                    let points: Vec<Vector3<f64>> = entities[&surface].references().iter().map(|p| coordinates(&entities[p])).collect();
                    let (row_0, row_1) = points.split_at(points.len()/2);

                    let centre = corners.iter().sum::<Vector3<f64>>()/(corners.len() as f64);
                    let column = (0..row_0.len() - 1)
                        .min_by(|&a, &b| (row_0[a] - centre).norm().total_cmp(&(row_0[b] - centre).norm()))
                        .expect("A surface has more than one column");

                    (row_1[column] - row_0[column]).cross(&(row_0[column + 1] - row_0[column]))
                }
                other => panic!("Face #{id} lies on an unexpected {other}"),
            };

            let same_sense = forward(face);
            assert_eq!(area.dot(&normal) > 0.0, same_sense, "Face #{id} claims a same_sense of {same_sense} that its surface contradicts");
        }
    }
}

#[test]
fn test_knots_are_strictly_increasing() {
    // The STEP format requires distinct knots with explicit multiplicities, whereas the
    // prototype emitted the repeated knots of the spline with multiplicity one
    let (_, entities) = example();

    for (id, curve) in of_type(&entities, "B_SPLINE_CURVE_WITH_KNOTS") {
        // The groups of the argument list are the control points, the multiplicities
        // and the knots, in that order
        let groups = curve.groups();
        assert_eq!(groups.len(), 3, "Curve #{id} has {} argument groups", groups.len());

        let multiplicities: Vec<usize> = groups[1].split(',').map(|v| v.parse().expect("Multiplicity is an integer")).collect();
        let knots: Vec<f64> = groups[2].split(',').map(|v| v.replace('E', "e").parse().expect("Knot is a valid real")).collect();

        assert_eq!(multiplicities.len(), knots.len(), "Curve #{id} has mismatched knots and multiplicities");
        assert!(knots.windows(2).all(|w| w[0] < w[1]), "Curve #{id} has knots that are not strictly increasing: {knots:?}");

        // A clamped cubic curve repeats its boundary knots degree + 1 times
        assert_eq!(multiplicities.first(), Some(&4), "Curve #{id} is not clamped at the start");
        assert_eq!(multiplicities.last(), Some(&4), "Curve #{id} is not clamped at the end");

        // The number of control points follows from the knots and the degree
        let control_points = entities[&id].references().len();
        assert_eq!(control_points + 4, multiplicities.iter().sum::<usize>(), "Curve #{id} has an inconsistent number of control points");
    }
}

#[test]
fn test_solids_carry_the_layer_names_and_colours() {
    let (source, entities) = example();
    let limb = example_limb();

    let solids = of_type(&entities, "MANIFOLD_SOLID_BREP");
    assert_eq!(solids.len(), limb.layers().len());

    for ((id, _), layer) in solids.iter().zip(limb.layers()) {
        let line = source.lines().find(|l| l.starts_with(&format!("#{id}="))).expect("Solid is in the file");
        assert!(line.contains(&format!("'{}'", layer.name)), "Solid #{id} does not carry the name {}", layer.name);
    }

    // Each styled item leads to a colour, in the order the layers were given
    let colours = of_type(&entities, "COLOUR_RGB");
    assert_eq!(colours.len(), limb.layers().len());

    for ((_, colour), layer) in colours.iter().zip(limb.layers()) {
        let values: Vec<f64> = colour.arguments
            .trim_start_matches("('',").trim_end_matches(')')
            .split(',').map(|v| v.replace('E', "e").parse().expect("Colour is a valid real"))
            .collect();

        assert_eq!(values, layer.colour, "Unexpected colour for layer {}", layer.name);
    }
}

#[test]
fn test_layers_become_named_components() {
    let (_, entities) = example();
    let limb = example_limb();

    // One product for the limb itself, followed by one for every layer. Identifier and
    // name both carry it, since importers differ in which of the two they show.
    let products = of_type(&entities, "PRODUCT");
    let names: Vec<String> = std::iter::once(String::from("Limb"))
        .chain(limb.layers().iter().map(|layer| layer.name.clone()))
        .collect();

    assert_eq!(products.len(), names.len());
    for ((id, product), name) in products.iter().zip(&names) {
        assert!(product.arguments.starts_with(&format!("('{name}','{name}',")), "Unexpected product #{id}: {}", product.arguments);
    }

    // Only the limb's own representation is without geometry, each layer holds one solid
    assert_eq!(of_type(&entities, "SHAPE_REPRESENTATION").len(), 1);
    assert_eq!(of_type(&entities, "ADVANCED_BREP_SHAPE_REPRESENTATION").len(), limb.layers().len());

    // Every layer is placed in the limb once, and all of them below the same parent
    let occurrences = of_type(&entities, "NEXT_ASSEMBLY_USAGE_OCCURRENCE");
    assert_eq!(occurrences.len(), limb.layers().len());

    let parents: HashSet<usize> = occurrences.iter().map(|(_, o)| o.references()[0]).collect();
    let children: HashSet<usize> = occurrences.iter().map(|(_, o)| o.references()[1]).collect();

    assert_eq!(parents.len(), 1, "The layers are placed in more than one assembly");
    assert_eq!(children.len(), limb.layers().len(), "A layer is placed more than once");
}

#[test]
fn test_tapered_layer_is_not_capped() {
    // The tapered layer is closed by its two boundary surfaces meeting in an edge, so
    // it has one face fewer than a layer that spans the whole limb
    let (source, entities) = converted(&tapered_core_limb());

    let core = faces_of(&entities, &source, "Core");
    assert_eq!(core.len(), 5, "The tapered layer should have five faces");

    // The two neighbours gain a face where the core stops separating them and they
    // start touching each other
    let back = faces_of(&entities, &source, "Back");
    let belly = faces_of(&entities, &source, "Belly");
    assert_eq!(back.len(), 7);
    assert_eq!(belly.len(), 9);

    // Its two sides lose the edge at the tapered end, the other four faces keep four
    let mut edge_counts: Vec<usize> = core.iter().map(|&(_, _, edges)| edges).collect();
    edge_counts.sort_unstable();
    assert_eq!(edge_counts, [3, 3, 4, 4, 4], "Unexpected edge counts on the tapered layer");

    assert_closed(&entities, &back, "Back");
    assert_closed(&entities, &belly, "Belly");
}

#[test]
fn test_every_kind_of_layer_end() {
    // Each way of beginning and ending a layer produces a different shell. A cap is
    // present only where the layer reaches the end of the limb with a positive height,
    // and each taper removes the corresponding edge from the two sides.
    let (source, entities) = converted(&mixed_limb());

    // Faces and cross section caps. A face is only split along the limb where the
    // boundary it lies on changes, so the counts stay close to the six faces of an
    // unsplit solid even though the limb has five spans.
    let expected: [(&str, usize, usize); 4] = [
        ("Back",     8, 2),    // Its belly face meets three different neighbours
        ("Fade Out", 6, 1),    // Capped at the start, tapers out
        ("Lens",     8, 0),    // Tapers in and out, capped nowhere
        ("Fade In",  8, 1),    // Tapers in, capped at the end
    ];

    for (name, faces, caps) in expected {
        let actual = faces_of(&entities, &source, name);
        assert_eq!(actual.len(), faces, "Layer {name} has {} faces", actual.len());

        // A cap is the only kind of face that lies on a plane
        let planes = actual.iter().filter(|&&(_, surface, _)| entities[&surface].keyword == "PLANE").count();
        assert_eq!(planes, caps, "Layer {name} has {planes} caps");

        assert_closed(&entities, &actual, name);
    }
}

#[test]
fn test_touching_faces_are_identical() {
    // The point of splitting the faces at the spans: wherever two layers touch, the
    // interface must be one pair of faces on the same surface with the same edges,
    // rather than two faces that merely happen to lie in the same place.
    let (source, entities) = converted(&mixed_limb());
    let interfaces = shared_interfaces(&entities, &source, &["Back", "Fade Out", "Lens", "Fade In"]);

    // One interface per contiguous stretch over which the same two layers touch: back
    // against each of the other three, fade out against the lens, and the lens against
    // fade in
    assert_eq!(interfaces, 5, "Expected five shared interfaces, found {interfaces}");
}

#[test]
fn test_mixed_limb_is_structurally_sound() {
    let (source, entities) = converted(&mixed_limb());

    for (id, instance) in &entities {
        for reference in instance.references() {
            assert!(entities.contains_key(&reference), "Entity #{id} references #{reference}, which does not exist");
        }
    }
    for id in 1..=entities.len() {
        assert!(entities.contains_key(&id), "Entity #{id} is missing");
    }

    assert_eq!(of_type(&entities, "MANIFOLD_SOLID_BREP").len(), 4);
    assert_eq!(of_type(&entities, "CLOSED_SHELL").len(), 4);

    // Only the two ends of the limb carry a cross section plane, none of the four
    // stations at which a layer tapers
    assert_eq!(of_type(&entities, "PLANE").len(), 2);

    let _ = source;
}

#[test]
fn test_bigon_closes_at_both_ends() {
    // The lens shaped layer tapers at both ends, so it is capped nowhere and its two
    // boundary surfaces meet in an edge of zero height at each end
    let (source, entities) = converted(&mixed_limb());
    let lens = faces_of(&entities, &source, "Lens");

    assert!(
        lens.iter().all(|&(_, surface, _)| entities[&surface].keyword != "PLANE"),
        "The lens shaped layer must not be capped"
    );

    // At each tapered end the two boundary faces have to meet in one and the same edge,
    // otherwise that edge would belong to a single face and the shell would be open.
    // Closedness is therefore what proves that the layer closes at both ends.
    assert_closed(&entities, &lens, "Lens");
}

#[test]
fn test_tapered_layer_closes_in_a_shared_edge() {
    // Where the layer tapers out, its two boundary faces must meet in one and the same
    // edge rather than in two coincident ones, otherwise the solid is not closed
    let (source, entities) = converted(&tapered_core_limb());

    let core = faces_of(&entities, &source, "Core");
    let edges_of = |face: usize| -> HashSet<usize> {
        let bound = entities[&face].references()[0];
        let edge_loop = entities[&bound].references()[0];

        entities[&edge_loop].references().iter().map(|oriented| entities[oriented].references()[0]).collect()
    };

    // The two four-edged faces that are not the cap are the boundary faces, and they
    // share the horizontal edge at the tapered end as well as the cap edge
    let sides: Vec<usize> = core.iter().filter(|&&(_, _, edges)| edges == 3).map(|&(face, _, _)| face).collect();
    assert_eq!(sides.len(), 2);

    let shared: HashSet<usize> = edges_of(sides[0]).intersection(&edges_of(sides[1])).copied().collect();
    assert!(shared.is_empty(), "The left and right side must not share edges");

    // Every edge of the shell is used by exactly two faces, which is what makes the
    // solid closed
    let mut usage: HashMap<usize, usize> = HashMap::new();
    for &(face, _, _) in &core {
        for edge in edges_of(face) {
            *usage.entry(edge).or_default() += 1;
        }
    }

    for (edge, count) in usage {
        assert_eq!(count, 2, "Edge #{edge} of the tapered layer is used {count} times instead of twice");
    }
}

#[test]
fn test_tapered_layer_still_shares_its_interfaces() {
    // Back touches Core and Core touches Belly where the core separates them, and Back
    // touches Belly directly beyond the taper. All three interfaces must be shared.
    let (source, entities) = converted(&tapered_core_limb());
    let interfaces = shared_interfaces(&entities, &source, &["Back", "Core", "Belly"]);

    assert_eq!(interfaces, 3, "Expected three shared interfaces, found {interfaces}");
}

#[test]
fn test_tapered_file_is_structurally_sound() {
    // The same checks as for the untapered limb
    let (_, entities) = converted(&tapered_core_limb());

    for (id, instance) in &entities {
        for reference in instance.references() {
            assert!(entities.contains_key(&reference), "Entity #{id} references #{reference}, which does not exist");
        }
    }
    for id in 1..=entities.len() {
        assert!(entities.contains_key(&id), "Entity #{id} is missing");
    }

    assert_eq!(of_type(&entities, "MANIFOLD_SOLID_BREP").len(), 3);
    assert_eq!(of_type(&entities, "CLOSED_SHELL").len(), 3);

    // Two cross section planes for the limb ends, and none at the tapered end
    assert_eq!(of_type(&entities, "PLANE").len(), 2);
}
