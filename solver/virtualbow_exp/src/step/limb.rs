use std::collections::{HashMap, HashSet};
use std::fmt::{Display, Formatter};

use crate::bspline::{make_interp_spline, SplineError};
use crate::mesh::{LimbMesh, Point, LEFT, RIGHT};
use crate::step::writer::{compress_knots, CurveForm, Entity, KnotType, Logical, SiUnit, Step, SurfaceForm};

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

// The faces of one layer, as runs of consecutive spans that can be covered by a single
// face. The two boundary faces are split wherever the boundary they lie on changes its
// identity or its neighbour on the other side, so that a layer and its neighbour always
// split their common interface in the same places. The sides are split only where the
// surface they lie on changes.
struct LayerFaces {
    back: Vec<(usize, usize)>,
    belly: Vec<(usize, usize)>,
    sides: Vec<(usize, usize)>,
}

// Converts the given limb mesh to a STEP representation, with one solid per layer.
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
pub fn convert_to_step(mesh: &LimbMesh, name: &str, preprocessor: &str, timestamp: &str) -> Result<Step, LimbError> {
    let n_boundaries = mesh.n_boundaries();
    let n_layers = mesh.layers().len();

    // Sections at which a layer begins or ends, without duplicates
    let mut indices: Vec<usize> = mesh.layers().iter().flat_map(|layer| [layer.sections.start, layer.sections.end - 1]).collect();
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
            result[boundary] = if mesh.layer_covers(boundary - 1, from, to) { boundary } else { result[boundary - 1] };
        }

        result
    }).collect();

    // How the faces of each layer are distributed over the spans
    let layout: Vec<LayerFaces> = (0..n_layers).map(|layer| plan_faces(mesh, &spans, &canonical, layer)).collect();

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

        for &(first, last) in &faces.sides {
            needed_vertical.entry(spans[first].0).or_default().insert(layer);
            needed_vertical.entry(spans[last].1).or_default().insert(layer);
        }
    }

    let mut step = Step::new(name, preprocessor, timestamp);

    let mut stations = HashMap::with_capacity(indices.len());
    for &index in &indices {
        let horizontal = needed_horizontal.remove(&index).unwrap_or_default();
        let vertical = needed_vertical.remove(&index).unwrap_or_default();

        stations.insert(index, add_station(&mut step, mesh, index, &horizontal, &vertical)?);
    }

    // B-Spline control points for the layer boundary curves and surfaces. These span the
    // whole limb regardless of where the individual layers begin and end.

    let args: Vec<f64> = (0..mesh.sections().len()).map(|i| i as f64).collect();

    let mut control_left: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut control_right: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut spline_knots: Option<Vec<f64>> = None;

    for boundary in 0..n_boundaries {
        let values: Vec<Point> = mesh.sections().iter().map(|section| section.bounds[boundary][LEFT]).collect();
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

    let mut edges: HashMap<(usize, usize, usize, usize), Entity> = HashMap::new();
    let mut side_surfaces: HashMap<(usize, usize), [Entity; 2]> = HashMap::new();

    let mut solids = Vec::with_capacity(n_layers);
    let mut styled_items = Vec::with_capacity(n_layers);

    for (i, layer) in mesh.layers().iter().enumerate() {
        let mut faces = Vec::new();

        // The two boundary faces, on the surfaces of the merged boundaries so that a
        // neighbouring layer refers to the very same ones
        for &(first, last) in &layout[i].back {
            let boundary = canonical[first][i];
            let mut bound = vec![(stations[&spans[first].0].horizontal(boundary), Logical::False)];

            for span in first..=last {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, boundary, RIGHT, spans[span]), Logical::True));
            }
            bound.push((stations[&spans[last].1].horizontal(boundary), Logical::True));
            for span in (first..=last).rev() {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, boundary, LEFT, spans[span]), Logical::False));
            }

            faces.push(add_face(&mut step, &bound, surfaces_horizontal[boundary]));
        }

        for &(first, last) in &layout[i].belly {
            let boundary = canonical[first][i + 1];
            let mut bound = vec![(stations[&spans[first].0].horizontal(boundary), Logical::True)];

            for span in first..=last {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, boundary, LEFT, spans[span]), Logical::True));
            }
            bound.push((stations[&spans[last].1].horizontal(boundary), Logical::False));
            for span in (first..=last).rev() {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, boundary, RIGHT, spans[span]), Logical::False));
            }

            faces.push(add_face(&mut step, &bound, surfaces_horizontal[boundary]));
        }

        // The sides, ruled between the same two boundaries. Where the layer tapers out,
        // the two boundary curves meet and the side is bounded by one edge fewer.
        for &(first, last) in &layout[i].sides {
            let back = canonical[first][i];
            let belly = canonical[first][i + 1];

            let sides = *side_surfaces.entry((back, belly)).or_insert_with(|| [
                add_surface(&mut step, &control_left[back], &control_left[belly], &multiplicities, &knots),
                add_surface(&mut step, &control_right[back], &control_right[belly], &multiplicities, &knots),
            ]);

            let begin = stations[&spans[first].0].vertical[i];
            let end = stations[&spans[last].1].vertical[i];

            let mut bound = Vec::new();
            if let Some(vertical) = begin {
                bound.push((vertical[LEFT], Logical::False));
            }
            for span in first..=last {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, back, LEFT, spans[span]), Logical::True));
            }
            if let Some(vertical) = end {
                bound.push((vertical[LEFT], Logical::True));
            }
            for span in (first..=last).rev() {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, belly, LEFT, spans[span]), Logical::False));
            }
            faces.push(add_face(&mut step, &bound, sides[LEFT]));

            let mut bound = Vec::new();
            if let Some(vertical) = begin {
                bound.push((vertical[RIGHT], Logical::True));
            }
            for span in first..=last {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, belly, RIGHT, spans[span]), Logical::True));
            }
            if let Some(vertical) = end {
                bound.push((vertical[RIGHT], Logical::False));
            }
            for span in (first..=last).rev() {
                bound.push((boundary_edge(&mut step, &mut edges, &stations, &curves, back, RIGHT, spans[span]), Logical::False));
            }
            faces.push(add_face(&mut step, &bound, sides[RIGHT]));
        }

        // Caps at the ends of the layer, unless it tapers in or out there
        let first = layout[i].sides.first().expect("A layer covers at least one span").0;
        let last = layout[i].sides.last().expect("A layer covers at least one span").1;

        let station = &stations[&spans[first].0];
        if let (true, Some(plane), Some(vertical)) = (layer.capped_start, station.plane, station.vertical[i]) {
            faces.push(add_face(&mut step, &[
                (vertical[LEFT], Logical::True),
                (station.horizontal(canonical[first][i + 1]), Logical::False),
                (vertical[RIGHT], Logical::False),
                (station.horizontal(canonical[first][i]), Logical::True),
            ], plane));
        }

        let station = &stations[&spans[last].1];
        if let (true, Some(plane), Some(vertical)) = (layer.capped_end, station.plane, station.vertical[i]) {
            faces.push(add_face(&mut step, &[
                (vertical[LEFT], Logical::False),
                (station.horizontal(canonical[last][i]), Logical::False),
                (vertical[RIGHT], Logical::True),
                (station.horizontal(canonical[last][i + 1]), Logical::True),
            ], plane));
        }

        let shell = step.add_closed_shell(&faces);
        let solid = step.add_manifold_solid_brep(&layer.name, shell);

        solids.push(solid);
        styled_items.push(step.add_styled_item(solid, layer.colour));
    }

    let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
    step.add_shape_definition_representation(name, &solids, context);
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
fn plan_faces(mesh: &LimbMesh, spans: &[(usize, usize)], canonical: &[Vec<usize>], layer: usize) -> LayerFaces {
    let covered: Vec<usize> = (0..spans.len())
        .filter(|&span| mesh.layer_covers(layer, spans[span].0, spans[span].1))
        .collect();

    // The layer on the other side of the given boundary, if any
    let neighbour = |span: usize, boundary: usize, above: bool| -> Option<usize> {
        (0..mesh.layers().len()).find(|&other| {
            other != layer
                && mesh.layer_covers(other, spans[span].0, spans[span].1)
                && canonical[span][if above { other + 1 } else { other }] == boundary
        })
    };

    LayerFaces {
        back: group(&covered, |span| {
            let boundary = canonical[span][layer];
            (boundary, neighbour(span, boundary, true))
        }),
        belly: group(&covered, |span| {
            let boundary = canonical[span][layer + 1];
            (boundary, neighbour(span, boundary, false))
        }),
        sides: group(&covered, |span| (canonical[span][layer], canonical[span][layer + 1])),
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

// Edge along the limb on the given boundary, covering exactly one span. Faces that share
// an interface request the same edges and therefore get the same entities.
fn boundary_edge(
    step: &mut Step,
    cache: &mut HashMap<(usize, usize, usize, usize), Entity>,
    stations: &HashMap<usize, Station>,
    curves: &[[Entity; 2]],
    boundary: usize,
    side: usize,
    span: (usize, usize),
) -> Entity {
    *cache.entry((boundary, side, span.0, span.1)).or_insert_with(|| {
        let start = stations[&span.0].vertices[boundary][side];
        let stop = stations[&span.1].vertices[boundary][side];

        step.add_edge_curve(start, stop, curves[boundary][side], Logical::True)
    })
}

impl Station {
    fn horizontal(&self, boundary: usize) -> Entity {
        self.horizontal[boundary].expect("The cross section edge was requested when the station was built")
    }
}

// Creates the entities of the cross section at the given section index
fn add_station(step: &mut Step, mesh: &LimbMesh, index: usize, horizontals: &HashSet<usize>, verticals: &HashSet<usize>) -> Result<Station, LimbError> {
    let bounds = &mesh.sections()[index].bounds;
    let n_boundaries = mesh.n_boundaries();
    let n_layers = mesh.layers().len();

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
    let capped = mesh.layers().iter().any(|layer| {
        (layer.sections.start == index && layer.capped_start) || (layer.sections.end - 1 == index && layer.capped_end)
    });

    let any_horizontal = !horizontals.is_empty();
    let any_vertical = verticals.iter().any(|&layer| mesh.layer_present(layer, index));

    // Points and vertices of the layer boundaries. Boundaries that coincide because the
    // layer between them has zero height here share their entities.
    let mut points: Vec<[Entity; 2]> = Vec::with_capacity(n_boundaries);
    let mut vertices: Vec<[Entity; 2]> = Vec::with_capacity(n_boundaries);

    for boundary in 0..n_boundaries {
        if boundary > 0 && !mesh.layer_present(boundary - 1, index) {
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
            if other > boundary && mesh.layer_present(other - 1, index) {
                break;
            }

            horizontal[other] = Some(edge);
        }
    }

    // Edges running from one layer boundary to the next, for those layers whose side
    // ends here and that have a positive height
    let vertical = (0..n_layers).map(|layer| {
        (verticals.contains(&layer) && mesh.layer_present(layer, index)).then(|| {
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
fn unit(value: Point) -> Option<[f64; 3]> {
    let norm = value.norm();
    let result = value/norm;

    (norm > 0.0 && result.iter().all(|v| v.is_finite())).then(|| result.into())
}

fn add_curve(step: &mut Step, control_points: &[Entity], multiplicities: &[usize], knots: &[f64]) -> Entity {
    step.add_b_spline_curve_with_knots(
        DEGREE,
        control_points,
        CurveForm::Unspecified,
        Logical::False,
        Logical::False,
        multiplicities,
        knots,
        KnotType::Unspecified,
    )
}

// Ruled surface between two curves with identical knots
fn add_surface(step: &mut Step, control_points_1: &[Entity], control_points_2: &[Entity], multiplicities: &[usize], knots: &[f64]) -> Entity {
    step.add_b_spline_surface_with_knots(
        1,
        DEGREE,
        &[control_points_1, control_points_2],
        SurfaceForm::Unspecified,
        Logical::False,
        Logical::False,
        Logical::False,
        &[2, 2],
        multiplicities,
        &[0.0, 1.0],
        knots,
        KnotType::Unspecified,
    )
}

// Face bounded by a loop of the given edges, each with the orientation it has within
// the loop
fn add_face(step: &mut Step, edges: &[(Entity, Logical)], surface: Entity) -> Entity {
    let oriented: Vec<Entity> = edges.iter()
        .map(|&(edge, orientation)| step.add_oriented_edge(None, None, edge, orientation))
        .collect();

    let edge_loop = step.add_edge_loop(&oriented);
    let bound = step.add_face_outer_bound(edge_loop, Logical::True);

    step.add_advanced_face(&[bound], surface, Logical::True)
}
