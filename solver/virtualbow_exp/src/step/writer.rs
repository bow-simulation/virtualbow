use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

// Errors that can occur while writing a STEP file
#[derive(Debug)]
pub enum StepError {
    SaveFileError(PathBuf, std::io::Error),
    NonFiniteValues(usize),    // Number of values that could not be represented
}

impl Display for StepError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveFileError(path, e) => write!(f, "Failed to write STEP file {}: {e}", path.display()),
            Self::NonFiniteValues(n) => write!(f, "The geometry contains {n} values that are not finite"),
        }
    }
}

impl std::error::Error for StepError {}

// Reference to an entity instance in the data section, written as #<number>
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity(usize);

impl Display for Entity {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

// The three-valued logic type of the STEP format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logical {
    True,
    False,
    Unknown,
}

impl Display for Logical {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::True => ".T.",
            Self::False => ".F.",
            Self::Unknown => ".U.",
        };

        write!(f, "{s}")
    }
}

// Hint about the shape of a B-Spline curve, Unspecified is always valid
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveForm {
    PolylineForm,
    CircularArc,
    EllipticArc,
    ParabolicArc,
    HyperbolicArc,
    Unspecified,
}

impl Display for CurveForm {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::PolylineForm => ".POLYLINE_FORM.",
            Self::CircularArc => ".CIRCULAR_ARC.",
            Self::EllipticArc => ".ELLIPTIC_ARC.",
            Self::ParabolicArc => ".PARABOLIC_ARC.",
            Self::HyperbolicArc => ".HYPERBOLIC_ARC.",
            Self::Unspecified => ".UNSPECIFIED.",
        };

        write!(f, "{s}")
    }
}

// Hint about the shape of a B-Spline surface, Unspecified is always valid
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceForm {
    PlaneSurf,
    CylindricalSurf,
    ConicalSurf,
    SphericalSurf,
    ToroidalSurf,
    SurfOfRevolution,
    RuledSurf,
    GeneralisedCone,
    QuadricSurf,
    SurfOfLinearExtrusion,
    Unspecified,
}

impl Display for SurfaceForm {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::PlaneSurf => ".PLANE_SURF.",
            Self::CylindricalSurf => ".CYLINDRICAL_SURF.",
            Self::ConicalSurf => ".CONICAL_SURF.",
            Self::SphericalSurf => ".SPHERICAL_SURF.",
            Self::ToroidalSurf => ".TOROIDAL_SURF.",
            Self::SurfOfRevolution => ".SURF_OF_REVOLUTION.",
            Self::RuledSurf => ".RULED_SURF.",
            Self::GeneralisedCone => ".GENERALISED_CONE.",
            Self::QuadricSurf => ".QUADRIC_SURF.",
            Self::SurfOfLinearExtrusion => ".SURF_OF_LINEAR_EXTRUSION.",
            Self::Unspecified => ".UNSPECIFIED.",
        };

        write!(f, "{s}")
    }
}

// Hint about the distribution of the knots, Unspecified is always valid
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnotType {
    UniformKnots,
    QuasiUniformKnots,
    PiecewiseBezierKnots,
    Unspecified,
}

impl Display for KnotType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::UniformKnots => ".UNIFORM_KNOTS.",
            Self::QuasiUniformKnots => ".QUASI_UNIFORM_KNOTS.",
            Self::PiecewiseBezierKnots => ".PIECEWISE_BEZIER_KNOTS.",
            Self::Unspecified => ".UNSPECIFIED.",
        };

        write!(f, "{s}")
    }
}

// The SI units used by the geometric representation context
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiUnit {
    Metre,
    Radian,
    Steradian,
}

impl Display for SiUnit {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Metre => ".METRE.",
            Self::Radian => ".RADIAN.",
            Self::Steradian => ".STERADIAN.",
        };

        write!(f, "{s}")
    }
}

// Application protocol that the written files conform to.
//
// This is AP214, which is the protocol that the entities used here belong to: the
// product structure around an ADVANCED_BREP_SHAPE_REPRESENTATION, and colors by way of
// a MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION. It is also the most widely
// supported protocol for a solid model with colors.
//
// Moving to its successor AP242 would mean replacing the application context and the
// protocol definition in add_shape_definition_representation as well, not just the
// declaration here. The two must agree, otherwise the file claims to be something that
// it isn't.
const SCHEMA_IDENTIFIER: &str = "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }";
const SCHEMA_DESCRIPTION: &str = "STEP AP214";

// Wrapper over a tiny subset of the STEP format.
//
// This only assembles entity instances and writes them out, it does not check that the
// result is a valid product model. The timestamp for the header is passed in rather
// than taken from the clock, so that the output is reproducible.
pub struct Step {
    name: String,
    preprocessor: String,
    timestamp: String,
    data: Vec<String>,
    non_finite: usize,
}

impl Step {
    pub fn new(name: &str, preprocessor: &str, timestamp: &str) -> Self {
        Self {
            name: name.to_string(),
            preprocessor: preprocessor.to_string(),
            timestamp: timestamp.to_string(),
            data: Vec::new(),
            non_finite: 0,
        }
    }

    // Adds an entity instance with the given definition and returns a reference to it
    pub fn add_entity(&mut self, definition: &str) -> Entity {
        let entity = Entity(self.data.len() + 1);
        self.data.push(format!("{entity}={definition};"));

        entity
    }

    pub fn add_cartesian_point(&mut self, coordinates: [f64; 3]) -> Entity {
        let coordinates = self.reals(&coordinates);
        self.add_entity(&format!("CARTESIAN_POINT('',({coordinates}))"))
    }

    pub fn add_vertex_point(&mut self, point: Entity) -> Entity {
        self.add_entity(&format!("VERTEX_POINT('',{point})"))
    }

    pub fn add_direction(&mut self, ratios: [f64; 3]) -> Entity {
        let ratios = self.reals(&ratios);
        self.add_entity(&format!("DIRECTION('',({ratios}))"))
    }

    pub fn add_vector(&mut self, orientation: Entity, magnitude: f64) -> Entity {
        let magnitude = self.real(magnitude);
        self.add_entity(&format!("VECTOR('',{orientation},{magnitude})"))
    }

    pub fn add_line(&mut self, point: Entity, direction: Entity) -> Entity {
        self.add_entity(&format!("LINE('',{point},{direction})"))
    }

    // The knots must be strictly increasing, their repetition is expressed by the
    // multiplicities. Use compress_knots to convert a knot vector with repeated values.
    pub fn add_b_spline_curve_with_knots(
        &mut self,
        degree: usize,
        control_points: &[Entity],
        curve_form: CurveForm,
        closed_curve: Logical,
        self_intersect: Logical,
        knot_multiplicities: &[usize],
        knots: &[f64],
        knot_spec: KnotType,
    ) -> Entity {
        let control_points = entities(control_points);
        let knot_multiplicities = integers(knot_multiplicities);
        let knots = self.reals(knots);

        self.add_entity(&format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{degree},({control_points}),{curve_form},{closed_curve},{self_intersect},({knot_multiplicities}),({knots}),{knot_spec})"
        ))
    }

    // The control points are given as rows in the u direction
    pub fn add_b_spline_surface_with_knots(
        &mut self,
        u_degree: usize,
        v_degree: usize,
        control_points: &[&[Entity]],
        surface_form: SurfaceForm,
        u_closed: Logical,
        v_closed: Logical,
        self_intersect: Logical,
        u_multiplicities: &[usize],
        v_multiplicities: &[usize],
        u_knots: &[f64],
        v_knots: &[f64],
        knot_spec: KnotType,
    ) -> Entity {
        let control_points = control_points.iter().map(|row| format!("({})", entities(row))).collect::<Vec<_>>().join(",");
        let u_multiplicities = integers(u_multiplicities);
        let v_multiplicities = integers(v_multiplicities);
        let u_knots = self.reals(u_knots);
        let v_knots = self.reals(v_knots);

        self.add_entity(&format!(
            "B_SPLINE_SURFACE_WITH_KNOTS('',{u_degree},{v_degree},({control_points}),{surface_form},{u_closed},{v_closed},{self_intersect},({u_multiplicities}),({v_multiplicities}),({u_knots}),({v_knots}),{knot_spec})"
        ))
    }

    pub fn add_edge_curve(&mut self, edge_start: Entity, edge_end: Entity, edge_geometry: Entity, same_sense: Logical) -> Entity {
        self.add_entity(&format!("EDGE_CURVE('',{edge_start},{edge_end},{edge_geometry},{same_sense})"))
    }

    // The vertices are derived attributes and are usually left unset, which is written
    // as an asterisk and expressed by None here.
    pub fn add_oriented_edge(&mut self, edge_start: Option<Entity>, edge_end: Option<Entity>, edge_element: Entity, orientation: Logical) -> Entity {
        let edge_start = derived(edge_start);
        let edge_end = derived(edge_end);

        self.add_entity(&format!("ORIENTED_EDGE('',{edge_start},{edge_end},{edge_element},{orientation})"))
    }

    // axis is the local z direction, ref_direction the local x direction
    pub fn add_axis2_placement_3d(&mut self, location: Entity, axis: Entity, ref_direction: Entity) -> Entity {
        self.add_entity(&format!("AXIS2_PLACEMENT_3D('',{location},{axis},{ref_direction})"))
    }

    pub fn add_plane(&mut self, position: Entity) -> Entity {
        self.add_entity(&format!("PLANE('',{position})"))
    }

    pub fn add_edge_loop(&mut self, edge_list: &[Entity]) -> Entity {
        let edge_list = entities(edge_list);
        self.add_entity(&format!("EDGE_LOOP('',({edge_list}))"))
    }

    pub fn add_face_outer_bound(&mut self, bound: Entity, orientation: Logical) -> Entity {
        self.add_entity(&format!("FACE_OUTER_BOUND('',{bound},{orientation})"))
    }

    pub fn add_advanced_face(&mut self, bounds: &[Entity], face_geometry: Entity, same_sense: Logical) -> Entity {
        let bounds = entities(bounds);
        self.add_entity(&format!("ADVANCED_FACE('',({bounds}),{face_geometry},{same_sense})"))
    }

    pub fn add_closed_shell(&mut self, cfs_faces: &[Entity]) -> Entity {
        let cfs_faces = entities(cfs_faces);
        self.add_entity(&format!("CLOSED_SHELL('',({cfs_faces}))"))
    }

    pub fn add_manifold_solid_brep(&mut self, name: &str, outer: Entity) -> Entity {
        let name = format_string(name);
        self.add_entity(&format!("MANIFOLD_SOLID_BREP({name},{outer})"))
    }

    // Assigns a surface color to the given item, by way of the chain of presentation
    // style entities that the STEP format requires for it
    pub fn add_styled_item(&mut self, item: Entity, colour: [f64; 3]) -> Entity {
        let colour = self.reals(&colour);

        let entity = self.add_entity(&format!("COLOUR_RGB('',{colour})"));
        let entity = self.add_entity(&format!("FILL_AREA_STYLE_COLOUR('',{entity})"));
        let entity = self.add_entity(&format!("FILL_AREA_STYLE('',({entity}))"));
        let entity = self.add_entity(&format!("SURFACE_STYLE_FILL_AREA({entity})"));
        let entity = self.add_entity(&format!("SURFACE_SIDE_STYLE('',({entity}))"));
        let entity = self.add_entity(&format!("SURFACE_STYLE_USAGE(.BOTH.,{entity})"));
        let entity = self.add_entity(&format!("PRESENTATION_STYLE_ASSIGNMENT(({entity}))"));

        self.add_entity(&format!("STYLED_ITEM('',({entity}),{item})"))
    }

    // Creates the representation context together with the units it refers to
    pub fn add_geometric_representation_context(&mut self, plane_angle_unit: SiUnit, solid_angle_unit: SiUnit, length_unit: SiUnit) -> Entity {
        let exponents_none = self.add_entity("DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.)");
        let exponents_length = self.add_entity("DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.)");

        let named_unit_plane_angle = self.add_entity(&format!("(NAMED_UNIT({exponents_none})PLANE_ANGLE_UNIT()SI_UNIT($,{plane_angle_unit}))"));
        let named_unit_solid_angle = self.add_entity(&format!("(NAMED_UNIT({exponents_none})SOLID_ANGLE_UNIT()SI_UNIT($,{solid_angle_unit}))"));
        let named_unit_length = self.add_entity(&format!("(NAMED_UNIT({exponents_length})LENGTH_UNIT()SI_UNIT($,{length_unit}))"));

        let length_measure = self.add_entity(&format!("LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.),{named_unit_length})"));
        let conversion_based_unit = self.add_entity(&format!("(CONVERSION_BASED_UNIT('METRE',{length_measure})LENGTH_UNIT()NAMED_UNIT({exponents_length}))"));
        let uncertainty_measure = self.add_entity(&format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-8),{conversion_based_unit},'','')"));

        self.add_entity(&format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT(({uncertainty_measure}))GLOBAL_UNIT_ASSIGNED_CONTEXT(({conversion_based_unit},{named_unit_plane_angle},{named_unit_solid_angle}))REPRESENTATION_CONTEXT('NONE','WORKSPACE'))"
        ))
    }

    // Creates the product structure around the given shape representation items
    pub fn add_shape_definition_representation(&mut self, name: &str, items: &[Entity], context: Entity) -> Entity {
        let application_context = self.add_entity("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
        self.add_entity(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,{application_context})"));

        let product_definition_context = self.add_entity(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',{application_context},'design')"));
        let product_context = self.add_entity(&format!("PRODUCT_CONTEXT('',{application_context},'mechanical')"));

        let name = format_string(name);
        let product = self.add_entity(&format!("PRODUCT({name},'','PART--DESC',({product_context}))"));
        let product_definition_formation = self.add_entity(&format!("PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE(' ','NONE',{product},.NOT_KNOWN.)"));
        let product_definition = self.add_entity(&format!("PRODUCT_DEFINITION('','NONE',{product_definition_formation},{product_definition_context})"));
        let product_definition_shape = self.add_entity(&format!("PRODUCT_DEFINITION_SHAPE('NONE','NONE',{product_definition})"));

        let items = entities(items);
        let advanced_brep_shape = self.add_entity(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION({name},({items}),{context})"));

        self.add_entity(&format!("SHAPE_DEFINITION_REPRESENTATION({product_definition_shape},{advanced_brep_shape})"))
    }

    pub fn add_mechanical_design_geometric_presentation_representation(&mut self, items: &[Entity], context: Entity) -> Entity {
        let items = entities(items);
        self.add_entity(&format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION(' ',({items}),{context})"))
    }

    // Writes the exchange structure to the given writer
    pub fn write<W: Write>(&self, writer: &mut W) -> std::io::Result<()> {
        writeln!(writer, "ISO-10303-21;")?;

        writeln!(writer, "HEADER;")?;
        writeln!(writer, "FILE_DESCRIPTION(({}),'1');", format_string(SCHEMA_DESCRIPTION))?;
        writeln!(writer, "FILE_NAME({},{},(' '),(' '),{},' ',' ');", format_string(&self.name), format_string(&self.timestamp), format_string(&self.preprocessor))?;
        writeln!(writer, "FILE_SCHEMA(({}));", format_string(SCHEMA_IDENTIFIER))?;
        writeln!(writer, "ENDSEC;")?;

        writeln!(writer, "DATA;")?;
        for line in &self.data {
            writeln!(writer, "{line}")?;
        }
        writeln!(writer, "ENDSEC;")?;

        writeln!(writer, "END-ISO-10303-21;")
    }

    // Writes the exchange structure to the given file
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), StepError> {
        if self.non_finite != 0 {
            return Err(StepError::NonFiniteValues(self.non_finite));
        }

        let path = path.as_ref();
        let file = File::create(path).map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))?;
        let mut writer = BufWriter::new(file);

        self.write(&mut writer).map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))?;
        writer.flush().map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))
    }

    // Formats a real value and keeps track of values that can't be represented, so that
    // saving can fail later on instead of silently writing a broken file
    fn real(&mut self, value: f64) -> String {
        if !value.is_finite() {
            self.non_finite += 1;
        }

        format_real(value)
    }

    fn reals(&mut self, values: &[f64]) -> String {
        values.iter().map(|&value| self.real(value)).collect::<Vec<_>>().join(",")
    }
}

// Formats a real value as required by the STEP format, which is stricter than the
// default formatting of Rust: the value must always contain a decimal point, and an
// exponent must be written with an uppercase E.
pub fn format_real(value: f64) -> String {
    if !value.is_finite() {
        // Not representable, deliberately written in a way that fails to parse
        return format!("{value}");
    }

    // Same thresholds at which Python switches to the exponential notation
    let magnitude = value.abs();
    if magnitude != 0.0 && (magnitude < 1e-4 || magnitude >= 1e16) {
        let formatted = format!("{value:E}");
        let (mantissa, exponent) = formatted.split_once('E').expect("Exponential format contains an E");

        if mantissa.contains('.') {
            format!("{mantissa}E{exponent}")
        } else {
            format!("{mantissa}.E{exponent}")
        }
    } else {
        let formatted = format!("{value}");

        if formatted.contains('.') {
            formatted
        } else {
            formatted + "."
        }
    }
}

// Formats a string as required by the STEP format. Apostrophes and backslashes are
// escaped by doubling them, characters outside of the basic alphabet are encoded as
// UTF-16 code units within a \X2\ ... \X0\ sequence.
pub fn format_string(value: &str) -> String {
    let mut result = String::from("'");
    let mut extended = false;

    for c in value.chars() {
        if c.is_ascii_graphic() || c == ' ' {
            if extended {
                result.push_str("\\X0\\");
                extended = false;
            }

            match c {
                '\'' => result.push_str("''"),
                '\\' => result.push_str("\\\\"),
                _ => result.push(c),
            }
        } else {
            if !extended {
                result.push_str("\\X2\\");
                extended = true;
            }

            let mut buffer = [0u16; 2];
            for unit in c.encode_utf16(&mut buffer) {
                result.push_str(&format!("{unit:04X}"));
            }
        }
    }

    if extended {
        result.push_str("\\X0\\");
    }

    result.push('\'');
    result
}

// Splits a knot vector with repeated values into distinct knots and their
// multiplicities, which is the form that the STEP format requires.
pub fn compress_knots(knots: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut values: Vec<f64> = Vec::new();
    let mut multiplicities: Vec<usize> = Vec::new();

    for &knot in knots {
        if values.last() == Some(&knot) {
            *multiplicities.last_mut().expect("Values and multiplicities have equal length") += 1;
        } else {
            values.push(knot);
            multiplicities.push(1);
        }
    }

    (values, multiplicities)
}

fn entities(entities: &[Entity]) -> String {
    entities.iter().map(Entity::to_string).collect::<Vec<_>>().join(",")
}

fn integers(values: &[usize]) -> String {
    values.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

fn derived(entity: Option<Entity>) -> String {
    match entity {
        Some(entity) => entity.to_string(),
        None => String::from("*"),
    }
}
