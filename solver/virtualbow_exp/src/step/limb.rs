use std::collections::{BTreeSet, HashMap};
use std::fmt::{Display, Formatter};

use virtualbow_num::bspline::{compress_knots, make_interp_spline, SplineError};

use crate::sampling::{SampledLimbGeometry, Vector3, LEFT, RIGHT};
use crate::step::writer::{Entity, Logical, SiUnit, Step};
use crate::topology::{EdgeKind, LimbTopology, Surface, Vertex};

// Degree of the curves and surfaces along the length of the limb
const DEGREE: usize = 3;

#[derive(Debug)]
pub enum ConversionError {
    DegenerateSection(usize),
    SplineFailed(SplineError),
}

impl Display for ConversionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DegenerateSection(i) => write!(f, "Section {i} has zero width or zero height"),
            Self::SplineFailed(e) => write!(f, "Failed to interpolate a layer boundary: {e}"),
        }
    }
}

impl std::error::Error for ConversionError {}

impl From<SplineError> for ConversionError {
    fn from(e: SplineError) -> Self {
        Self::SplineFailed(e)
    }
}

// The directions of a cross section that its straight edges and its plane are built on
struct Frame {
    unit_x: [f64; 3],               // Normal to the cross section
    direction_z: Option<Entity>,    // Across the width, from the right side to the left
    width: Option<Entity>,          // Vector for the edges across the width
    height: Option<Entity>,         // Vector for the edges through the height of a layer
}

// Converts the given sampled limb geometry to a STEP representation, with one solid per layer.
//
// Which vertices, edges and faces there are, and which of them two layers share, is decided
// by the topology of the limb. What happens here is giving them their geometry: the curves
// and surfaces of the layer boundaries span the whole limb, and the faces are cut out of
// them by their edge loops.
pub fn convert_to_step(limb: &SampledLimbGeometry, name: &str, preprocessor: &str, timestamp: &str) -> Result<Step, ConversionError> {
    let topology = LimbTopology::new(limb);
    let n_boundaries = limb.layers().len() + 1;

    let mut step = Step::new(name, preprocessor, timestamp);

    // B-Spline control points for the layer boundary curves and surfaces.
    // These span the whole limb regardless of where the individual layers begin and end.

    let args: Vec<f64> = (0..limb.sections().len()).map(|i| i as f64).collect();

    let mut control_left: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut control_right: Vec<Vec<Entity>> = Vec::with_capacity(n_boundaries);
    let mut spline_knots: Option<Vec<f64>> = None;

    for boundary in 0..n_boundaries {
        let values: Vec<Vector3> = limb.sections().iter().map(|section| section.bounds[boundary][LEFT]).collect();
        let spline = make_interp_spline(&args, &values, DEGREE)?;

        match &spline_knots {
            None => spline_knots = Some(spline.knots().to_vec()),
            Some(knots) => assert_eq!(spline.knots(), knots.as_slice(), "All boundary curves share one knot vector"),
        }

        // The control points of the right hand side follow from those of the left hand side
        // by mirroring them at the xy plane, which the limb is symmetric to
        control_left.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point(c.into())).collect());
        control_right.push(spline.coefficients().iter().map(|&c| step.add_cartesian_point([c[0], c[1], -c[2]])).collect());
    }

    // The knot vector of the spline repeats the boundary knots, whereas the STEP format
    // wants distinct knots with explicit multiplicities
    let (knots, multiplicities) = compress_knots(&spline_knots.expect("There is at least one boundary"));

    // Curves of the layer boundaries, which the edges along the limb lie on
    let curves: Vec<[Entity; 2]> = (0..n_boundaries).map(|boundary| [
        add_curve(&mut step, &control_left[boundary], &multiplicities, &knots),
        add_curve(&mut step, &control_right[boundary], &multiplicities, &knots),
    ]).collect();

    // Vertices, and the points they are at
    let mut points = Vec::with_capacity(topology.vertices().len());
    let mut vertices = Vec::with_capacity(topology.vertices().len());

    for vertex in topology.vertices() {
        let position = limb.sections()[vertex.section].bounds[vertex.boundary][vertex.side];
        let point = step.add_cartesian_point(position.into());

        points.push(point);
        vertices.push(step.add_vertex_point(point));
    }

    let frames = add_frames(&mut step, limb, &topology)?;

    // Edges, on the curve of a layer boundary or on a straight line across a cross section
    let mut edges = Vec::with_capacity(topology.edges().len());
    for edge in topology.edges() {
        let section = topology.vertices()[edge.start].section;

        let curve = match edge.kind {
            EdgeKind::Rail { boundary, side } => curves[boundary][side],
            EdgeKind::Width => step.add_line(points[edge.start], frames[&section].width.expect("The vector was created")),
            EdgeKind::Height => step.add_line(points[edge.start], frames[&section].height.expect("The vector was created")),
        };

        edges.push(step.add_edge_curve(vertices[edge.start], vertices[edge.end], curve, Logical::True));
    }

    // Surfaces. A layer boundary spans the width of the limb, and the sides of a layer are
    // ruled between the curves of its two boundaries on the same side.
    //
    // The normal of a B-Spline surface is the cross product of its derivatives along u and
    // along v, and v runs along the limb here. With u running from the left side to the
    // right one, the normal of a boundary points toward the belly, and with u running from
    // the back boundary to the belly one, the normal of a side points to the left. The plane
    // of a cross section is placed with its normal toward the root. These are the positive
    // sides that the topology expects the faces to be oriented against.
    let control = [&control_left, &control_right];

    let mut surfaces = Vec::with_capacity(topology.surfaces().len());
    for surface in topology.surfaces() {
        surfaces.push(match *surface {
            Surface::Boundary(boundary) => add_surface(&mut step, &control_left[boundary], &control_right[boundary], &multiplicities, &knots),
            Surface::Side { back, belly, side } => add_surface(&mut step, &control[side][back], &control[side][belly], &multiplicities, &knots),
            Surface::Section(section) => {
                let frame = &frames[&section];
                let origin = topology.vertices().iter().position(|&v| v == Vertex { section, boundary: 0, side: RIGHT })
                    .expect("The back boundary has a vertex wherever a layer is capped");

                let direction_x = step.add_direction(frame.unit_x);
                let placement = step.add_axis2_placement_3d(points[origin], direction_x, frame.direction_z.expect("The direction was created"));

                step.add_plane(placement)
            }
        });
    }

    // Faces, bounded by their loops of oriented edges
    let mut faces = Vec::with_capacity(topology.faces().len());
    for face in topology.faces() {
        let loop_edges: Vec<(Entity, Logical)> = face.edges.iter()
            .map(|oriented| (edges[oriented.edge], Logical::from(oriented.forward)))
            .collect();

        faces.push(add_face(&mut step, &loop_edges, surfaces[face.surface], Logical::from(face.positive)));
    }

    // One solid per layer
    let mut solids = Vec::with_capacity(topology.solids().len());
    let mut styled_items = Vec::with_capacity(topology.solids().len());

    for solid in topology.solids() {
        let layer = &limb.layers()[solid.layer];

        let shell_faces: Vec<Entity> = solid.faces.iter().map(|&face| faces[face]).collect();
        let shell = step.add_closed_shell(&shell_faces);
        let brep = step.add_manifold_solid_brep(&layer.name, shell);

        solids.push(brep);
        styled_items.push(step.add_styled_item(brep, layer.colour));
    }

    let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
    let contexts = step.add_application_context();

    // Each layer becomes a part of its own, held by an assembly that stands for the whole
    // limb, so that CAD systems show the layers as separately named components
    let assembly = step.add_assembly(name, contexts, context);
    for (i, (layer, &solid)) in limb.layers().iter().zip(&solids).enumerate() {
        let part = step.add_part(&layer.name, contexts, &[solid], context);
        step.add_next_assembly_usage_occurrence(&(i + 1).to_string(), assembly, part);
    }

    step.add_mechanical_design_geometric_presentation_representation(&styled_items, context);

    Ok(step)
}

// Creates the directions of every cross section that has straight edges or a plane, and
// only those that are actually used there
fn add_frames(step: &mut Step, limb: &SampledLimbGeometry, topology: &LimbTopology) -> Result<HashMap<usize, Frame>, ConversionError> {
    // The sections are visited in order, so that the output does not depend on the order of
    // iteration over a hash set
    let mut widths = BTreeSet::new();
    let mut heights = BTreeSet::new();
    let mut planes = BTreeSet::new();

    for edge in topology.edges() {
        let section = topology.vertices()[edge.start].section;
        match edge.kind {
            EdgeKind::Width => { widths.insert(section); }
            EdgeKind::Height => { heights.insert(section); }
            EdgeKind::Rail { .. } => {}
        }
    }

    for surface in topology.surfaces() {
        if let Surface::Section(section) = *surface {
            planes.insert(section);
        }
    }

    let sections: BTreeSet<usize> = widths.iter().chain(&heights).chain(&planes).copied().collect();
    let mut frames = HashMap::with_capacity(sections.len());

    for section in sections {
        let [unit_x, unit_y, unit_z] = axes(limb, section)?;

        let direction_z = (widths.contains(&section) || planes.contains(&section)).then(|| step.add_direction(unit_z));
        let width = widths.contains(&section).then(|| step.add_vector(direction_z.expect("The direction was created"), 1.0));
        let height = heights.contains(&section).then(|| {
            let direction_y = step.add_direction(unit_y);
            step.add_vector(direction_y, 1.0)
        });

        frames.insert(section, Frame { unit_x, direction_z, width, height });
    }

    Ok(frames)
}

// Directions of the cross section at the given index: normal to it, through its height from
// the back to the belly, and across its width from the right side to the left. In contrast
// to the prototype these are normalized, since consumers of the file expect unit directions.
fn axes(limb: &SampledLimbGeometry, section: usize) -> Result<[[f64; 3]; 3], ConversionError> {
    let bounds = &limb.sections()[section].bounds;

    let z = bounds[0][LEFT] - bounds[0][RIGHT];
    let y = bounds[bounds.len() - 1][LEFT] - bounds[0][LEFT];
    let x = y.cross(&z);

    let unit = |value| unit(value).ok_or(ConversionError::DegenerateSection(section));
    Ok([unit(x)?, unit(y)?, unit(z)?])
}

// Normalizes the given vector, or returns None if it is too short to be normalized
fn unit(value: Vector3) -> Option<[f64; 3]> {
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

// Face bounded by a loop of the given edges, each with the orientation it has within the
// loop, and pointing either to the side of the surface that its normal does or to the other
fn add_face(step: &mut Step, edges: &[(Entity, Logical)], surface: Entity, same_sense: Logical) -> Entity {
    let oriented: Vec<Entity> = edges.iter()
        .map(|&(edge, orientation)| step.add_oriented_edge(edge, orientation))
        .collect();

    let edge_loop = step.add_edge_loop(&oriented);
    let bound = step.add_face_outer_bound(edge_loop, Logical::True);

    step.add_advanced_face(&[bound], surface, same_sense)
}
