use std::fmt::{Display, Formatter};
use iter_num_tools::lin_space;
use nalgebra::{vector, SVector};

use crate::bspline::{make_interp_spline, SplineError};
use crate::step::writer::{compress_knots, CurveForm, Entity, KnotType, Logical, SiUnit, Step, SurfaceForm};

pub type Point = SVector<f64, 3>;

// Degree of the curves and surfaces along the length of the limb
const DEGREE: usize = 3;

// Indices into the pair of points at a layer boundary
const LEFT: usize = 0;
const RIGHT: usize = 1;

#[derive(Debug)]
pub enum LimbError {
    TooFewSections { sections: usize, min: usize },
    TooFewBoundaries(usize),
    InconsistentSection { section: usize, expected: usize, actual: usize },
    LayerCountMismatch { layers: usize, boundaries: usize },
    DegenerateStartSection,
    DegenerateEndSection,
    SplineFailed(SplineError),
}

impl Display for LimbError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFewSections { sections, min } => write!(f, "At least {min} sections are required, got {sections}"),
            Self::TooFewBoundaries(n) => write!(f, "At least two layer boundaries are required, got {n}"),
            Self::InconsistentSection { section, expected, actual } => write!(f, "Section {section} has {actual} layer boundaries, expected {expected}"),
            Self::LayerCountMismatch { layers, boundaries } => write!(f, "{layers} layers don't match {boundaries} layer boundaries"),
            Self::DegenerateStartSection => write!(f, "The start section has zero width or zero height"),
            Self::DegenerateEndSection => write!(f, "The end section has zero width or zero height"),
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

// Name and color of a single layer
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub colour: [f64; 3],
}

// Geometry of a limb, given as the points on the layer boundaries.
//
// The points are indexed as [section][boundary][side], where the sections run along the
// limb, the boundaries from the belly to the back, and the two sides are the left (+z)
// and right (-z) end of the boundary. There is one layer between each pair of adjacent
// boundaries, so there are one fewer layers than boundaries.
#[derive(Debug, Clone, PartialEq)]
pub struct LimbData {
    points: Vec<Vec<[Point; 2]>>,
    layers: Vec<Layer>,
}

impl LimbData {
    pub fn new(points: Vec<Vec<[Point; 2]>>, layers: Vec<Layer>) -> Result<Self, LimbError> {
        if points.len() < DEGREE + 1 {
            return Err(LimbError::TooFewSections { sections: points.len(), min: DEGREE + 1 });
        }

        let boundaries = points[0].len();
        if boundaries < 2 {
            return Err(LimbError::TooFewBoundaries(boundaries));
        }

        if let Some((section, actual)) = points.iter().enumerate().map(|(i, s)| (i, s.len())).find(|&(_, n)| n != boundaries) {
            return Err(LimbError::InconsistentSection { section, expected: boundaries, actual });
        }

        if layers.len() + 1 != boundaries {
            return Err(LimbError::LayerCountMismatch { layers: layers.len(), boundaries });
        }

        Ok(Self { points, layers })
    }

    pub fn n_sections(&self) -> usize {
        self.points.len()
    }

    pub fn n_boundaries(&self) -> usize {
        self.points[0].len()
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    // Example limb with a parabolic profile and a width that decreases towards the tip,
    // as used by the Python prototype of this export.
    pub fn example() -> Self {
        const A: f64 = 0.25;      // Profile parameter
        const L: f64 = 1.0;       // Length in x direction
        const N: usize = 100;     // Number of sections
        const W0: f64 = 0.06;     // Width at the start
        const W1: f64 = 0.02;     // Width at the end

        const OFFSETS: [f64; 4] = [-0.010, -0.005, 0.005, 0.010];

        let layers = vec![
            Layer { name: String::from("Layer 1"), colour: [1.0, 0.0, 0.0] },
            Layer { name: String::from("Layer 2"), colour: [0.0, 1.0, 0.0] },
            Layer { name: String::from("Layer 3"), colour: [0.0, 0.0, 1.0] },
        ];

        let points = lin_space(0.0..=L, N).map(|x| {
            let y = A*x*x;
            let width = (W1 - W0)/(L*L)*x*x + W0;
            let φ = f64::atan(2.0*A*x);

            OFFSETS.iter().map(|&offset| {
                let x_layer = x - offset*f64::sin(φ);
                let y_layer = y + offset*f64::cos(φ);

                [
                    vector![x_layer, y_layer,  0.5*width],
                    vector![x_layer, y_layer, -0.5*width],
                ]
            }).collect()
        }).collect();

        Self::new(points, layers).expect("The example data is valid")
    }
}

// Converts the given limb geometry to a STEP representation, with one solid per layer.
//
// The right hand side of the limb is assumed to be the mirror image of the left hand
// side with respect to the xy plane, which is what the layer boundary curves are
// constructed from.
pub fn convert_to_step(limb: &LimbData, name: &str, preprocessor: &str, timestamp: &str) -> Result<Step, LimbError> {
    let mut step = Step::new(name, preprocessor, timestamp);

    let points = &limb.points;
    let n_boundaries = limb.n_boundaries();
    let n_layers = limb.layers.len();

    let section_start = points.first().expect("Sections are not empty");
    let section_end = points.last().expect("Sections are not empty");

    // Vertex points of the start and end sections

    let points_start_left = add_section_points(&mut step, section_start, LEFT);
    let points_start_right = add_section_points(&mut step, section_start, RIGHT);
    let points_end_left = add_section_points(&mut step, section_end, LEFT);
    let points_end_right = add_section_points(&mut step, section_end, RIGHT);

    let vertices_start_left = add_vertices(&mut step, &points_start_left);
    let vertices_start_right = add_vertices(&mut step, &points_start_right);
    let vertices_end_left = add_vertices(&mut step, &points_end_left);
    let vertices_end_right = add_vertices(&mut step, &points_end_right);

    // Directions at the start and end sections. In contrast to the prototype these are
    // normalized, since consumers of the file expect unit directions.

    let z_start = section_start[0][LEFT] - section_start[0][RIGHT];
    let y_start = section_start[n_boundaries - 1][LEFT] - section_start[0][LEFT];
    let x_start = y_start.cross(&z_start);

    let z_end = section_end[0][LEFT] - section_end[0][RIGHT];
    let y_end = section_end[n_boundaries - 1][LEFT] - section_end[0][LEFT];
    let x_end = y_end.cross(&z_end);

    let x_start = unit(x_start).ok_or(LimbError::DegenerateStartSection)?;
    let y_start = unit(y_start).ok_or(LimbError::DegenerateStartSection)?;
    let z_start = unit(z_start).ok_or(LimbError::DegenerateStartSection)?;

    let x_end = unit(x_end).ok_or(LimbError::DegenerateEndSection)?;
    let y_end = unit(y_end).ok_or(LimbError::DegenerateEndSection)?;
    let z_end = unit(z_end).ok_or(LimbError::DegenerateEndSection)?;

    let direction_x_start = step.add_direction(x_start);
    let direction_y_start = step.add_direction(y_start);
    let direction_z_start = step.add_direction(z_start);

    let direction_x_end = step.add_direction(x_end);
    let direction_y_end = step.add_direction(y_end);
    let direction_z_end = step.add_direction(z_end);

    let vector_y_start = step.add_vector(direction_y_start, 1.0);
    let vector_z_start = step.add_vector(direction_z_start, 1.0);

    let vector_y_end = step.add_vector(direction_y_end, 1.0);
    let vector_z_end = step.add_vector(direction_z_end, 1.0);

    // Edges of the start and end sections

    let edges_start_left = add_boundary_edges(&mut step, &points_start_left, &vertices_start_left, vector_y_start);
    let edges_start_right = add_boundary_edges(&mut step, &points_start_right, &vertices_start_right, vector_y_start);
    let edges_start_horizontal = add_horizontal_edges(&mut step, &points_start_right, &vertices_start_right, &vertices_start_left, vector_z_start);

    let edges_end_left = add_boundary_edges(&mut step, &points_end_left, &vertices_end_left, vector_y_end);
    let edges_end_right = add_boundary_edges(&mut step, &points_end_right, &vertices_end_right, vector_y_end);
    let edges_end_horizontal = add_horizontal_edges(&mut step, &points_end_right, &vertices_end_right, &vertices_end_left, vector_z_end);

    // B-Spline control points and knots for the layer boundary curves and surfaces.
    // The curves are parameterized by the section index, so all of them share the same
    // knot vector. The ruled surfaces below depend on that, since they can only be
    // built between curves with identical knots.

    let args: Vec<f64> = (0..limb.n_sections()).map(|i| i as f64).collect();

    let mut bspline_points_left: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut bspline_points_right: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut knots: Option<Vec<f64>> = None;

    for i in 0..n_boundaries {
        let values: Vec<Point> = points.iter().map(|section| section[i][LEFT]).collect();
        let spline = make_interp_spline(&args, &values, DEGREE)?;

        match &knots {
            None => knots = Some(spline.knots().to_vec()),
            Some(knots) => assert_eq!(spline.knots(), knots.as_slice(), "All boundary curves share one knot vector"),
        }

        // The control points of the right hand side follow from the left hand side by
        // mirroring them, see the note on convert_to_step
        bspline_points_left.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point(c.into())).collect());
        bspline_points_right.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point([c[0], c[1], -c[2]])).collect());
    }

    // The knot vector of the spline repeats the boundary knots, whereas the STEP format
    // wants distinct knots with explicit multiplicities
    let (knots, multiplicities) = compress_knots(&knots.expect("There is at least one boundary"));

    // Left and right edges of the layer boundaries

    let mut boundary_edges_left = Vec::with_capacity(n_boundaries);
    let mut boundary_edges_right = Vec::with_capacity(n_boundaries);

    for i in 0..n_boundaries {
        let curve_left = add_curve(&mut step, &bspline_points_left[i], &multiplicities, &knots);
        boundary_edges_left.push(step.add_edge_curve(vertices_start_left[i], vertices_end_left[i], curve_left, Logical::True));

        let curve_right = add_curve(&mut step, &bspline_points_right[i], &multiplicities, &knots);
        boundary_edges_right.push(step.add_edge_curve(vertices_start_right[i], vertices_end_right[i], curve_right, Logical::True));
    }

    // Surfaces of the layer boundaries. The horizontal surface at boundary i is shared
    // between the layers above and below it, which lets CAD and FEM software recognize
    // the layers as being in contact.

    let mut surfaces_horizontal = Vec::with_capacity(n_boundaries);
    for i in 0..n_boundaries {
        surfaces_horizontal.push(add_surface(&mut step, &bspline_points_left[i], &bspline_points_right[i], &multiplicities, &knots));
    }

    let mut surfaces_left = Vec::with_capacity(n_layers);
    let mut surfaces_right = Vec::with_capacity(n_layers);
    for i in 0..n_layers {
        surfaces_left.push(add_surface(&mut step, &bspline_points_left[i], &bspline_points_left[i + 1], &multiplicities, &knots));
        surfaces_right.push(add_surface(&mut step, &bspline_points_right[i], &bspline_points_right[i + 1], &multiplicities, &knots));
    }

    // Planes at the start and end sections

    let axis_start = step.add_axis2_placement_3d(points_start_right[0], direction_x_start, direction_z_start);
    let plane_start = step.add_plane(axis_start);

    let axis_end = step.add_axis2_placement_3d(points_end_right[0], direction_x_end, direction_z_end);
    let plane_end = step.add_plane(axis_end);

    // One solid per layer, bounded by the two section planes and the four surfaces
    // between the adjacent layer boundaries

    let mut solids = Vec::with_capacity(n_layers);
    let mut styled_items = Vec::with_capacity(n_layers);

    for (i, layer) in limb.layers.iter().enumerate() {
        let face_start = add_face(&mut step, [
            (edges_start_left[i], Logical::True),
            (edges_start_horizontal[i + 1], Logical::False),
            (edges_start_right[i], Logical::False),
            (edges_start_horizontal[i], Logical::True),
        ], plane_start);

        let face_end = add_face(&mut step, [
            (edges_end_left[i], Logical::False),
            (edges_end_horizontal[i], Logical::False),
            (edges_end_right[i], Logical::True),
            (edges_end_horizontal[i + 1], Logical::True),
        ], plane_end);

        let face_bottom = add_face(&mut step, [
            (edges_start_horizontal[i], Logical::False),
            (boundary_edges_right[i], Logical::True),
            (edges_end_horizontal[i], Logical::True),
            (boundary_edges_left[i], Logical::False),
        ], surfaces_horizontal[i]);

        let face_top = add_face(&mut step, [
            (edges_start_horizontal[i + 1], Logical::True),
            (boundary_edges_left[i + 1], Logical::True),
            (edges_end_horizontal[i + 1], Logical::False),
            (boundary_edges_right[i + 1], Logical::False),
        ], surfaces_horizontal[i + 1]);

        let face_left = add_face(&mut step, [
            (edges_start_left[i], Logical::False),
            (boundary_edges_left[i], Logical::True),
            (edges_end_left[i], Logical::True),
            (boundary_edges_left[i + 1], Logical::False),
        ], surfaces_left[i]);

        let face_right = add_face(&mut step, [
            (edges_start_right[i], Logical::True),
            (boundary_edges_right[i + 1], Logical::True),
            (edges_end_right[i], Logical::False),
            (boundary_edges_right[i], Logical::False),
        ], surfaces_right[i]);

        let shell = step.add_closed_shell(&[face_start, face_end, face_bottom, face_top, face_left, face_right]);
        let solid = step.add_manifold_solid_brep(&layer.name, shell);

        solids.push(solid);
        styled_items.push(step.add_styled_item(solid, layer.colour));
    }

    let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
    step.add_shape_definition_representation(name, &solids, context);
    step.add_mechanical_design_geometric_presentation_representation(&styled_items, context);

    Ok(step)
}

// Normalizes the given vector, or returns None if it is too short to be normalized
fn unit(value: Point) -> Option<[f64; 3]> {
    let norm = value.norm();
    let result = value/norm;

    (norm > 0.0 && result.iter().all(|v| v.is_finite())).then(|| result.into())
}

fn add_section_points(step: &mut Step, section: &[[Point; 2]], side: usize) -> Vec<Entity> {
    section.iter().map(|boundary| step.add_cartesian_point(boundary[side].into())).collect()
}

fn add_vertices(step: &mut Step, points: &[Entity]) -> Vec<Entity> {
    points.iter().map(|&point| step.add_vertex_point(point)).collect()
}

// Edges running from one layer boundary to the next within a section
fn add_boundary_edges(step: &mut Step, points: &[Entity], vertices: &[Entity], direction: Entity) -> Vec<Entity> {
    (0..points.len() - 1).map(|i| {
        let line = step.add_line(points[i], direction);
        step.add_edge_curve(vertices[i], vertices[i + 1], line, Logical::True)
    }).collect()
}

// Edges running from the right to the left hand side of a layer boundary
fn add_horizontal_edges(step: &mut Step, points_right: &[Entity], vertices_right: &[Entity], vertices_left: &[Entity], direction: Entity) -> Vec<Entity> {
    (0..points_right.len()).map(|i| {
        let line = step.add_line(points_right[i], direction);
        step.add_edge_curve(vertices_right[i], vertices_left[i], line, Logical::True)
    }).collect()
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
fn add_face(step: &mut Step, edges: [(Entity, Logical); 4], surface: Entity) -> Entity {
    let oriented: Vec<Entity> = edges.iter()
        .map(|&(edge, orientation)| step.add_oriented_edge(None, None, edge, orientation))
        .collect();

    let edge_loop = step.add_edge_loop(&oriented);
    let bound = step.add_face_outer_bound(edge_loop, Logical::True);

    step.add_advanced_face(&[bound], surface, Logical::True)
}
