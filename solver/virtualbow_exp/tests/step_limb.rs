// Checks the structure of the STEP representation built for a limb. These are
// properties of the entity graph rather than of the text, so the file is parsed back
// into entities first.

use std::collections::{HashMap, HashSet};
use virtualbow_exp::step::limb::{convert_to_step, LimbData};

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

fn example() -> (String, HashMap<usize, Instance>) {
    let limb = LimbData::example();
    let step = convert_to_step(&limb, "Limb", "VirtualBow 0.10", "2026-09-05T12:00:00").expect("The example limb converts");

    let mut output = Vec::new();
    step.write(&mut output).expect("Writing to a vector can't fail");

    let source = String::from_utf8(output).expect("Output is valid UTF-8");
    let entities = parse(&source);

    (source, entities)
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
    let directions = of_type(&entities, "DIRECTION");
    assert_eq!(directions.len(), 6);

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
    let limb = LimbData::example();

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
fn test_invalid_limb_data_is_rejected() {
    use nalgebra::vector;
    use virtualbow_exp::step::limb::{Layer, Point};

    let layer = || Layer { name: String::from("Layer"), colour: [1.0, 0.0, 0.0] };
    let section = |n: usize| vec![[Point::zeros(), Point::zeros()]; n];

    // Too few sections for a cubic interpolation
    assert!(LimbData::new(vec![section(2); 3], vec![layer()]).is_err());

    // A single layer boundary encloses no layer
    assert!(LimbData::new(vec![section(1); 10], vec![]).is_err());

    // Inconsistent number of boundaries between the sections
    let mut points = vec![section(3); 10];
    points[4] = section(2);
    assert!(LimbData::new(points, vec![layer(), layer()]).is_err());

    // Number of layers must be one less than the number of boundaries
    assert!(LimbData::new(vec![section(3); 10], vec![layer()]).is_err());

    // A section without width can't define the directions of the section plane
    let flat = vec![vec![[vector![0.0, 0.0, 0.0], vector![0.0, 0.0, 0.0]]; 2]; 10];
    let limb = LimbData::new(flat, vec![layer()]).expect("The structure is valid");
    assert!(convert_to_step(&limb, "Limb", "VirtualBow", "2026-09-05T12:00:00").is_err());
}
