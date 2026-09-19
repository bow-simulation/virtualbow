use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;
use std::fmt::{Display, Formatter};

use crate::bspline::{compress_knots, make_interp_spline, SplineError};
use crate::loft::{LimbLoft, Point3d, LEFT, RIGHT};
use crate::step::writer::{Entity, Logical, SiUnit, Step};

// Degree of the curves and surfaces along the length of the limb
const DEGREE: usize = 3;

#[derive(Debug)]
pub enum LimbError {
    DegenerateSection(usize),
    SplineFailed(SplineError),
}

impl Display for LimbError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DegenerateSection(i) => write!(f, "Section {i} has zero width or zero height"),
            Self::SplineFailed(e) => write!(f, "Failed to interpolate a layer boundary: {e}"),
        }
    }
}

impl std::error::Error for LimbError {}

impl From<SplineError> for LimbError {
    fn from(e: SplineError) -> Self {
        Self::SplineFailed(e)
    }
}

// The entities of a cross section at which one or more layers begin or end.
//
// Boundaries that coincide because the layer between them has zero height here share
// their point, vertex and horizontal edge, so that the solids meet in a common edge
// instead of in two coincident ones. Only the edges that some face actually needs are
// created, which is why they are optional.
struct Station {
    vertices: Vec<[Entity; 2]>,           // Per boundary and side
    horizontal: Vec<Option<Entity>>,      // Per boundary, running from the right to the left side
    vertical: Vec<Option<[Entity; 2]>>,   // Per layer and side
    plane: Option<Entity>,                // Only present if a layer is capped here
}

// The faces of one layer, as runs of consecutive spans that a single face can cover.
//
// A boundary face has to end wherever the boundary it lies on changes, so that a layer
// and its neighbour split their common interface in the same places. The back boundary
// changes when a layer above tapers out and the belly boundary when one below does, so
// the two sides of the layer need their own runs. The sides of the layer are ruled
// between both boundaries but only the back one can change under them, which is why they
// share the runs of the back face.
struct LayerFaces {
    back: Vec<(usize, usize)>,
    belly: Vec<(usize, usize)>,
}

impl LayerFaces {
    // First and last span that the layer covers
    fn extent(&self) -> (usize, usize) {
        let first = self.back.first().expect("A layer covers at least one span").0;
        let last = self.back.last().expect("A layer covers at least one span").1;

        (first, last)
    }
}

// Converts the given limb loft to a STEP representation, with one solid per layer.
//
// The curves and surfaces of the layer boundaries span the whole limb and the solids are
// cut out of them by their edge loops. Wherever two layers touch, both refer to the very
// same surface, curves and vertices, so that CAD and FEM software sees one interface
// rather than two coincident faces. Faces are only split along the limb where something
// about them actually changes.
//
// A layer that tapers out is closed by its two boundary surfaces meeting in an edge of
// zero height rather than by a cap.
//
// The right hand side of the limb is the mirror image of the left hand side with respect
// to the xy plane, which the layer boundary curves are constructed from.
pub fn convert_to_step(loft: &LimbLoft, name: &str, preprocessor: &str, timestamp: &str) -> Result<Step, LimbError> {
    let n_layers = loft.layers().len();
    let n_boundaries = n_layers + 1;

    // Sections at which a layer begins or ends, without duplicates
    let mut indices: Vec<usize> = loft.layers().iter().flat_map(|layer| [layer.range.start, layer.range.end - 1]).collect();
    indices.sort_unstable();
    indices.dedup();

    // Spans between consecutive stations. Which layers are present is constant within a
    // span, and so is which of the layer boundaries coincide.
    let spans: Vec<(usize, usize)> = indices.windows(2).map(|w| (w[0], w[1])).collect();

    // For each span, the boundary that every layer boundary coincides with. Two adjacent
    // boundaries merge where the layer between them has zero height over the whole span,
    // and the lowest index of such a group represents it. The two layers that meet at a
    // merged boundary then refer to the same curves and surfaces, which is what makes
    // them share their interface exactly rather than only up to the fitting error.
    let canonical: Vec<Vec<usize>> = spans.iter().map(|&(from, to)| {
        let mut result = vec![0; n_boundaries];
        for boundary in 1..n_boundaries {
            result[boundary] = if loft.layers()[boundary - 1].covers(from, to) { boundary } else { result[boundary - 1] };
        }

        result
    }).collect();

    // How the faces of each layer are distributed over the spans
    let layout: Vec<LayerFaces> = (0..n_layers).map(|layer| plan_faces(loft, &spans, &canonical, layer)).collect();

    // The cross section edges that the faces actually need. Creating all of them would
    // leave unreferenced entities wherever consecutive spans were combined.
    let mut needed_horizontal: HashMap<usize, HashSet<usize>> = HashMap::new();
    let mut needed_vertical: HashMap<usize, HashSet<usize>> = HashMap::new();

    for (layer, faces) in layout.iter().enumerate() {
        for (groups, boundary) in [(&faces.back, layer), (&faces.belly, layer + 1)] {
            for &(first, last) in groups {
                needed_horizontal.entry(spans[first].0).or_default().insert(canonical[first][boundary]);
                needed_horizontal.entry(spans[last].1).or_default().insert(canonical[last][boundary]);
            }
        }

        for &(first, last) in &faces.back {
            needed_vertical.entry(spans[first].0).or_default().insert(layer);
            needed_vertical.entry(spans[last].1).or_default().insert(layer);
        }
    }

    let mut step = Step::new(name, preprocessor, timestamp);

    let mut stations = HashMap::with_capacity(indices.len());
    for &index in &indices {
        let horizontal = needed_horizontal.remove(&index).unwrap_or_default();
        let vertical = needed_vertical.remove(&index).unwrap_or_default();

        stations.insert(index, add_station(&mut step, loft, index, &horizontal, &vertical)?);
    }

    // B-Spline control points for the layer boundary curves and surfaces. These span the
    // whole limb regardless of where the individual layers begin and end.

    let args: Vec<f64> = (0..loft.sections().len()).map(|i| i as f64).collect();

    let mut control_left: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut control_right: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut spline_knots: Option<Vec<f64>> = None;

    for boundary in 0..n_boundaries {
        let values: Vec<Point3d> = loft.sections().iter().map(|section| section.bounds[boundary][LEFT]).collect();
        let spline = make_interp_spline(&args, &values, DEGREE)?;

        match &spline_knots {
            None => spline_knots = Some(spline.knots().to_vec()),
            Some(knots) => assert_eq!(spline.knots(), knots.as_slice(), "All boundary curves share one knot vector"),
        }

        // The control points of the right hand side follow from the left hand side by
        // mirroring them, see the note on convert_to_step
        control_left.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point(c.into())).collect());
        control_right.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point([c[0], c[1], -c[2]])).collect());
    }

    // The knot vector of the spline repeats the boundary knots, whereas the STEP format
    // wants distinct knots with explicit multiplicities
    let (knots, multiplicities) = compress_knots(&spline_knots.expect("There is at least one boundary"));

    // Curves and horizontal surfaces of the layer boundaries

    let mut curves = Vec::with_capacity(n_boundaries);
    let mut surfaces_horizontal = Vec::with_capacity(n_boundaries);

    for boundary in 0..n_boundaries {
        curves.push([
            add_curve(&mut step, &control_left[boundary], &multiplicities, &knots),
            add_curve(&mut step, &control_right[boundary], &multiplicities, &knots),
        ]);
        surfaces_horizontal.push(add_surface(&mut step, &control_left[boundary], &control_right[boundary], &multiplicities, &knots));
    }

    // One solid per layer. The edges along the limb are created per span, so that a face
    // combining several spans is bounded by several of them and two faces that share an
    // interface are bounded by exactly the same ones.

    let mut rails = Rails { stations: &stations, spans: &spans, curves: &curves, cache: HashMap::new() };
    let mut side_surfaces: HashMap<(usize, usize), [Entity; 2]> = HashMap::new();

    let mut solids = Vec::with_capacity(n_layers);
    let mut styled_items = Vec::with_capacity(n_layers);

    for (i, layer) in loft.layers().iter().enumerate() {
        let mut faces = Vec::new();

        // The back boundary of a layer can be merged with that of a layer above which has
        // tapered out, whereas the belly boundary always belongs to the layer itself
        let belly = i + 1;

        for &(first, last) in &layout[i].back {
            let back = canonical[first][i];

            // The back face, on the surface of the merged boundary so that the layer
            // above refers to the very same one
            let start = stations[&spans[first].0].horizontal(back);
            let stop = stations[&spans[last].1].horizontal(back);
            faces.push(add_rail_face(&mut step, &mut rails, surfaces_horizontal[back], first..=last, (Some(start), Some(stop)), Logical::False, (back, RIGHT), (back, LEFT)));

            // The sides, ruled between the two boundaries of the layer. They change
            // exactly where the back boundary does, so they are split in the same places.
            let sides = *side_surfaces.entry((back, belly)).or_insert_with(|| [
                add_surface(&mut step, &control_left[back], &control_left[belly], &multiplicities, &knots),
                add_surface(&mut step, &control_right[back], &control_right[belly], &multiplicities, &knots),
            ]);

            // Where the layer tapers out, the two boundary curves meet and there is no
            // cross section edge to close the side with
            let start = stations[&spans[first].0].vertical[i];
            let stop = stations[&spans[last].1].vertical[i];

            let ends = (start.map(|v| v[LEFT]), stop.map(|v| v[LEFT]));
            faces.push(add_rail_face(&mut step, &mut rails, sides[LEFT], first..=last, ends, Logical::False, (back, LEFT), (belly, LEFT)));

            let ends = (start.map(|v| v[RIGHT]), stop.map(|v| v[RIGHT]));
            faces.push(add_rail_face(&mut step, &mut rails, sides[RIGHT], first..=last, ends, Logical::True, (belly, RIGHT), (back, RIGHT)));
        }

        // The belly face is split where the layer below it changes instead
        for &(first, last) in &layout[i].belly {
            let start = stations[&spans[first].0].horizontal(belly);
            let stop = stations[&spans[last].1].horizontal(belly);

            faces.push(add_rail_face(&mut step, &mut rails, surfaces_horizontal[belly], first..=last, (Some(start), Some(stop)), Logical::True, (belly, LEFT), (belly, RIGHT)));
        }

        // Caps at the ends of the layer, unless it tapers in or out there
        let (first, last) = layout[i].extent();
        if !layer.tapered_start {
            faces.extend(add_cap(&mut step, &stations[&spans[first].0], i, canonical[first][i], belly, Logical::True));
        }
        if !layer.tapered_end {
            faces.extend(add_cap(&mut step, &stations[&spans[last].1], i, canonical[last][i], belly, Logical::False));
        }

        let shell = step.add_closed_shell(&faces);
        let solid = step.add_manifold_solid_brep(&layer.name, shell);

        solids.push(solid);
        styled_items.push(step.add_styled_item(solid, layer.colour));
    }

    let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
    let contexts = step.add_application_context();

    // Each layer becomes a part of its own, held by an assembly that stands for the whole
    // limb, so that CAD systems show the layers as separately named components
    let limb = step.add_assembly(name, contexts, context);
    for (i, (layer, &solid)) in loft.layers().iter().zip(&solids).enumerate() {
        let part = step.add_part(&layer.name, contexts, &[solid], context);
        step.add_next_assembly_usage_occurrence(&(i + 1).to_string(), limb, part);
    }

    step.add_mechanical_design_geometric_presentation_representation(&styled_items, context);

    Ok(step)
}

// Decides how the faces of the given layer are distributed over the spans it covers.
//
// A boundary face has to end wherever the boundary it lies on changes, either because it
// merges with another one or because a different layer lies on its other side. Both
// layers that meet at a boundary see the same change and therefore split their faces in
// the same places. A side face only has to end where one of the two boundaries that it
// is ruled between changes.
fn plan_faces(loft: &LimbLoft, spans: &[(usize, usize)], canonical: &[Vec<usize>], layer: usize) -> LayerFaces {
    let covered: Vec<usize> = (0..spans.len())
        .filter(|&span| loft.layers()[layer].covers(spans[span].0, spans[span].1))
        .collect();

    // The layer that lies below the given boundary over the given span, if any
    let neighbour = |span: usize, boundary: usize| -> Option<usize> {
        (0..loft.layers().len()).find(|&other| {
            other != layer
                && loft.layers()[other].covers(spans[span].0, spans[span].1)
                && canonical[span][other] == boundary
        })
    };

    // The back boundary identifies the layer above it, so grouping by the boundary and
    // grouping by that layer amount to the same thing. The belly boundary is always the
    // layer's own, so there the layer below has to be asked for directly.
    LayerFaces {
        back: group(&covered, |span| canonical[span][layer]),
        belly: group(&covered, |span| neighbour(span, layer + 1)),
    }
}

// Splits the given consecutive spans into runs over which the key stays the same
fn group<K: PartialEq>(spans: &[usize], key: impl Fn(usize) -> K) -> Vec<(usize, usize)> {
    let mut result: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<K> = None;

    for &span in spans {
        let current = key(span);
        match (&previous, result.last_mut()) {
            (Some(previous), Some(last)) if *previous == current => last.1 = span,
            _ => result.push((span, span)),
        }

        previous = Some(current);
    }

    result
}

// The edges running along the limb, created once per boundary, side and span.
//
// Faces that share an interface ask for the same edges and therefore get the same
// entities, which is what ties the two solids together.
struct Rails<'a> {
    stations: &'a HashMap<usize, Station>,
    spans: &'a [(usize, usize)],
    curves: &'a [[Entity; 2]],
    cache: HashMap<(usize, usize, usize), Entity>,
}

impl Rails<'_> {
    fn edge(&mut self, step: &mut Step, boundary: usize, side: usize, span: usize) -> Entity {
        let (from, to) = self.spans[span];

        *self.cache.entry((boundary, side, span)).or_insert_with(|| {
            let start = self.stations[&from].vertices[boundary][side];
            let stop = self.stations[&to].vertices[boundary][side];

            step.add_edge_curve(start, stop, self.curves[boundary][side], Logical::True)
        })
    }
}

// A face bounded by two rails running along the limb over a run of spans, closed at both
// ends by a cross section edge.
//
// The rails are traversed forward and backward so that the loop runs around the face,
// and the two ends carry opposite orientations for the same reason. Where a layer tapers
// out its two boundaries meet, leaving no cross section edge to close the face with, so
// the ends are optional and the loop is one edge shorter.
fn add_rail_face(
    step: &mut Step,
    rails: &mut Rails,
    surface: Entity,
    spans: RangeInclusive<usize>,
    ends: (Option<Entity>, Option<Entity>),
    orientation: Logical,
    forward: (usize, usize),
    backward: (usize, usize),
) -> Entity {
    let mut bound = Vec::new();

    bound.extend(ends.0.map(|edge| (edge, orientation)));
    for span in spans.clone() {
        bound.push((rails.edge(step, forward.0, forward.1, span), Logical::True));
    }

    bound.extend(ends.1.map(|edge| (edge, !orientation)));
    for span in spans.rev() {
        bound.push((rails.edge(step, backward.0, backward.1, span), Logical::False));
    }

    add_face(step, &bound, surface)
}

// The cross section face that closes a layer at one end of its range, unless the two
// boundaries meet there and the face would be degenerate
fn add_cap(step: &mut Step, station: &Station, layer: usize, back: usize, belly: usize, orientation: Logical) -> Option<Entity> {
    let vertical = station.vertical[layer]?;
    let plane = station.plane?;

    // The two boundaries swap roles between the two ends, which is what turns the loop
    // around so that both caps face outwards
    let (near, far) = match orientation {
        Logical::True => (belly, back),
        _ => (back, belly),
    };

    Some(add_face(step, &[
        (vertical[LEFT], orientation),
        (station.horizontal(near), !orientation),
        (vertical[RIGHT], !orientation),
        (station.horizontal(far), orientation),
    ], plane))
}

impl Station {
    fn horizontal(&self, boundary: usize) -> Entity {
        self.horizontal[boundary].expect("The cross section edge was requested when the station was built")
    }
}

// Creates the entities of the cross section at the given section index
fn add_station(step: &mut Step, loft: &LimbLoft, index: usize, horizontals: &HashSet<usize>, verticals: &HashSet<usize>) -> Result<Station, LimbError> {
    let bounds = &loft.sections()[index].bounds;
    let n_boundaries = bounds.len();
    let n_layers = loft.layers().len();

    // Directions of the cross section plane. In contrast to the prototype these are
    // normalized, since consumers of the file expect unit directions.
    let z = bounds[0][LEFT] - bounds[0][RIGHT];
    let y = bounds[n_boundaries - 1][LEFT] - bounds[0][LEFT];
    let x = y.cross(&z);

    let unit_x = unit(x).ok_or(LimbError::DegenerateSection(index))?;
    let unit_y = unit(y).ok_or(LimbError::DegenerateSection(index))?;
    let unit_z = unit(z).ok_or(LimbError::DegenerateSection(index))?;

    // What this station is actually used for. A station is created because some layer
    // begins or ends here, which does not mean that every kind of entity is needed.
    let capped = loft.layers().iter().any(|layer| {
        (layer.range.start == index && !layer.tapered_start) || (layer.range.end - 1 == index && !layer.tapered_end)
    });

    let any_horizontal = !horizontals.is_empty();
    let any_vertical = verticals.iter().any(|&layer| loft.layers()[layer].positive_at(index));

    // Points and vertices of the layer boundaries. Boundaries that coincide because the
    // layer between them has zero height here share their entities.
    let mut points: Vec<[Entity; 2]> = Vec::with_capacity(n_boundaries);
    let mut vertices: Vec<[Entity; 2]> = Vec::with_capacity(n_boundaries);

    for boundary in 0..n_boundaries {
        if boundary > 0 && !loft.layers()[boundary - 1].positive_at(index) {
            points.push(points[boundary - 1]);
            vertices.push(vertices[boundary - 1]);
            continue;
        }

        let point = [
            step.add_cartesian_point(bounds[boundary][LEFT].into()),
            step.add_cartesian_point(bounds[boundary][RIGHT].into()),
        ];

        points.push(point);
        vertices.push([step.add_vertex_point(point[LEFT]), step.add_vertex_point(point[RIGHT])]);
    }

    // Only the directions that an edge or the cross section plane refers to
    let direction_z = (any_horizontal || capped).then(|| step.add_direction(unit_z));
    let vector_z = any_horizontal.then(|| step.add_vector(direction_z.expect("The direction was created"), 1.0));
    let vector_y = any_vertical.then(|| {
        let direction_y = step.add_direction(unit_y);
        step.add_vector(direction_y, 1.0)
    });

    // Edges running from the right to the left side of a layer boundary, for those
    // boundaries where a face ends here
    let mut horizontal: Vec<Option<Entity>> = vec![None; n_boundaries];
    for boundary in 0..n_boundaries {
        if !horizontals.contains(&boundary) || horizontal[boundary].is_some() {
            continue;
        }

        let line = step.add_line(points[boundary][RIGHT], vector_z.expect("The vector was created"));
        let edge = step.add_edge_curve(vertices[boundary][RIGHT], vertices[boundary][LEFT], line, Logical::True);

        // Coinciding boundaries share the edge, just like they share their vertices
        for other in boundary..n_boundaries {
            if other > boundary && loft.layers()[other - 1].positive_at(index) {
                break;
            }

            horizontal[other] = Some(edge);
        }
    }

    // Edges running from one layer boundary to the next, for those layers whose side
    // ends here and that have a positive height
    let vertical = (0..n_layers).map(|layer| {
        (verticals.contains(&layer) && loft.layers()[layer].positive_at(index)).then(|| {
            [LEFT, RIGHT].map(|side| {
                let line = step.add_line(points[layer][side], vector_y.expect("The vector was created"));
                step.add_edge_curve(vertices[layer][side], vertices[layer + 1][side], line, Logical::True)
            })
        })
    }).collect();

    // The cross section plane is only needed if a layer is actually capped here
    let plane = capped.then(|| {
        let direction_x = step.add_direction(unit_x);
        let placement = step.add_axis2_placement_3d(points[0][RIGHT], direction_x, direction_z.expect("The direction was created"));

        step.add_plane(placement)
    });

    Ok(Station { vertices, horizontal, vertical, plane })
}

// Normalizes the given vector, or returns None if it is too short to be normalized
fn unit(value: Point3d) -> Option<[f64; 3]> {
    let norm = value.norm();
    let result = value/norm;

    (norm > 0.0 && result.iter().all(|v| v.is_finite())).then(|| result.into())
}

fn add_curve(step: &mut Step, control_points: &[Entity], multiplicities: &[usize], knots: &[f64]) -> Entity {
    step.add_b_spline_curve_with_knots(
        DEGREE,
        control_points,
        Logical::False,
        Logical::False,
        multiplicities,
        knots,
    )
}

// Ruled surface between two curves with identical knots
fn add_surface(step: &mut Step, control_points_1: &[Entity], control_points_2: &[Entity], multiplicities: &[usize], knots: &[f64]) -> Entity {
    step.add_b_spline_surface_with_knots(
        1,
        DEGREE,
        &[control_points_1, control_points_2],
        Logical::False,
        Logical::False,
        Logical::False,
        &[2, 2],
        multiplicities,
        &[0.0, 1.0],
        knots,
    )
}

// Face bounded by a loop of the given edges, each with the orientation it has within
// the loop
fn add_face(step: &mut Step, edges: &[(Entity, Logical)], surface: Entity) -> Entity {
    let oriented: Vec<Entity> = edges.iter()
        .map(|&(edge, orientation)| step.add_oriented_edge(edge, orientation))
        .collect();

    let edge_loop = step.add_edge_loop(&oriented);
    let bound = step.add_face_outer_bound(edge_loop, Logical::True);

    step.add_advanced_face(&[bound], surface, Logical::True)
}
