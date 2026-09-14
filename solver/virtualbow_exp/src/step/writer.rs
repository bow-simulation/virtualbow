use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

// Errors that can occur while writing a STEP file
#[derive(Debug)]
pub enum StepError {
    SaveFileError(PathBuf, std::io::Error),
}

impl Display for StepError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveFileError(path, e) => write!(f, "Failed to write STEP file {}: {e}", path.display()),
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

// Negating an orientation is how a loop traverses an edge the other way round
impl std::ops::Not for Logical {
    type Output = Self;

    fn not(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
        }
    }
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
// The header and the application context in the data section have to describe the same
// protocol, otherwise the file claims to be something that it isn't. Keeping all four
// values together is what makes moving to a successor such as AP242 a single edit.
struct Schema {
    identifier: &'static str,    // For FILE_SCHEMA in the header
    description: &'static str,   // For FILE_DESCRIPTION in the header
    context: &'static str,       // Application context in the data section
    protocol: &'static str,      // Application protocol belonging to that context
    year: u32,
}

const SCHEMA: Schema = Schema {
    identifier: "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }",
    description: "STEP AP214",
    context: "core data for automotive mechanical design processes",
    protocol: "automotive_design",
    year: 2000,
};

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
}

impl Step {
    pub fn new(name: &str, preprocessor: &str, timestamp: &str) -> Self {
        Self {
            name: name.to_string(),
            preprocessor: preprocessor.to_string(),
            timestamp: timestamp.to_string(),
            data: Vec::new(),
        }
    }

    // Adds an entity instance with the given definition and returns a reference to it
    pub fn add_entity(&mut self, definition: &str) -> Entity {
        let entity = Entity(self.data.len() + 1);
        self.data.push(format!("{entity}={definition};"));

        entity
    }

    pub fn add_cartesian_point(&mut self, coordinates: [f64; 3]) -> Entity {
        let coordinates = reals(&coordinates);
        self.add_entity(&format!("CARTESIAN_POINT('',({coordinates}))"))
    }

    pub fn add_vertex_point(&mut self, point: Entity) -> Entity {
        self.add_entity(&format!("VERTEX_POINT('',{point})"))
    }

    pub fn add_direction(&mut self, ratios: [f64; 3]) -> Entity {
        let ratios = reals(&ratios);
        self.add_entity(&format!("DIRECTION('',({ratios}))"))
    }

    pub fn add_vector(&mut self, orientation: Entity, magnitude: f64) -> Entity {
        let magnitude = format_real(magnitude);
        self.add_entity(&format!("VECTOR('',{orientation},{magnitude})"))
    }

    pub fn add_line(&mut self, point: Entity, direction: Entity) -> Entity {
        self.add_entity(&format!("LINE('',{point},{direction})"))
    }

    // The knots must be strictly increasing, their repetition is expressed by the
    // multiplicities. Use bspline::compress_knots to convert a knot vector with repeated values.
    pub fn add_b_spline_curve_with_knots(
        &mut self,
        degree: usize,
        control_points: &[Entity],
        closed_curve: Logical,
        self_intersect: Logical,
        knot_multiplicities: &[usize],
        knots: &[f64],
    ) -> Entity {
        let control_points = join(control_points);
        let knot_multiplicities = join(knot_multiplicities);
        let knots = reals(knots);

        self.add_entity(&format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{degree},({control_points}),.UNSPECIFIED.,{closed_curve},{self_intersect},({knot_multiplicities}),({knots}),.UNSPECIFIED.)"
        ))
    }

    // The control points are given as rows in the u direction
    pub fn add_b_spline_surface_with_knots(
        &mut self,
        u_degree: usize,
        v_degree: usize,
        control_points: &[&[Entity]],
        u_closed: Logical,
        v_closed: Logical,
        self_intersect: Logical,
        u_multiplicities: &[usize],
        v_multiplicities: &[usize],
        u_knots: &[f64],
        v_knots: &[f64],
    ) -> Entity {
        let control_points = control_points.iter().map(|row| format!("({})", join(row))).collect::<Vec<_>>().join(",");
        let u_multiplicities = join(u_multiplicities);
        let v_multiplicities = join(v_multiplicities);
        let u_knots = reals(u_knots);
        let v_knots = reals(v_knots);

        self.add_entity(&format!(
            "B_SPLINE_SURFACE_WITH_KNOTS('',{u_degree},{v_degree},({control_points}),.UNSPECIFIED.,{u_closed},{v_closed},{self_intersect},({u_multiplicities}),({v_multiplicities}),({u_knots}),({v_knots}),.UNSPECIFIED.)"
        ))
    }

    pub fn add_edge_curve(&mut self, edge_start: Entity, edge_end: Entity, edge_geometry: Entity, same_sense: Logical) -> Entity {
        self.add_entity(&format!("EDGE_CURVE('',{edge_start},{edge_end},{edge_geometry},{same_sense})"))
    }

    // The two vertices are derived from the edge and are written as an asterisk
    pub fn add_oriented_edge(&mut self, edge_element: Entity, orientation: Logical) -> Entity {
        self.add_entity(&format!("ORIENTED_EDGE('',*,*,{edge_element},{orientation})"))
    }

    // axis is the local z direction, ref_direction the local x direction
    pub fn add_axis2_placement_3d(&mut self, location: Entity, axis: Entity, ref_direction: Entity) -> Entity {
        self.add_entity(&format!("AXIS2_PLACEMENT_3D('',{location},{axis},{ref_direction})"))
    }

    pub fn add_plane(&mut self, position: Entity) -> Entity {
        self.add_entity(&format!("PLANE('',{position})"))
    }

    pub fn add_edge_loop(&mut self, edge_list: &[Entity]) -> Entity {
        let edge_list = join(edge_list);
        self.add_entity(&format!("EDGE_LOOP('',({edge_list}))"))
    }

    pub fn add_face_outer_bound(&mut self, bound: Entity, orientation: Logical) -> Entity {
        self.add_entity(&format!("FACE_OUTER_BOUND('',{bound},{orientation})"))
    }

    pub fn add_advanced_face(&mut self, bounds: &[Entity], face_geometry: Entity, same_sense: Logical) -> Entity {
        let bounds = join(bounds);
        self.add_entity(&format!("ADVANCED_FACE('',({bounds}),{face_geometry},{same_sense})"))
    }

    pub fn add_closed_shell(&mut self, cfs_faces: &[Entity]) -> Entity {
        let cfs_faces = join(cfs_faces);
        self.add_entity(&format!("CLOSED_SHELL('',({cfs_faces}))"))
    }

    pub fn add_manifold_solid_brep(&mut self, name: &str, outer: Entity) -> Entity {
        let name = format_string(name);
        self.add_entity(&format!("MANIFOLD_SOLID_BREP({name},{outer})"))
    }

    // Assigns a surface color to the given item, by way of the chain of presentation
    // style entities that the STEP format requires for it
    pub fn add_styled_item(&mut self, item: Entity, colour: [f64; 3]) -> Entity {
        let colour = reals(&colour);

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
        let schema_context = format_string(SCHEMA.context);
        let application_context = self.add_entity(&format!("APPLICATION_CONTEXT({schema_context})"));

        let protocol = format_string(SCHEMA.protocol);
        self.add_entity(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard',{protocol},{},{application_context})", SCHEMA.year));

        let product_definition_context = self.add_entity(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',{application_context},'design')"));
        let product_context = self.add_entity(&format!("PRODUCT_CONTEXT('',{application_context},'mechanical')"));

        let name = format_string(name);
        let product = self.add_entity(&format!("PRODUCT({name},'','PART--DESC',({product_context}))"));
        let product_definition_formation = self.add_entity(&format!("PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE(' ','NONE',{product},.NOT_KNOWN.)"));
        let product_definition = self.add_entity(&format!("PRODUCT_DEFINITION('','NONE',{product_definition_formation},{product_definition_context})"));
        let product_definition_shape = self.add_entity(&format!("PRODUCT_DEFINITION_SHAPE('NONE','NONE',{product_definition})"));

        let items = join(items);
        let advanced_brep_shape = self.add_entity(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION({name},({items}),{context})"));

        self.add_entity(&format!("SHAPE_DEFINITION_REPRESENTATION({product_definition_shape},{advanced_brep_shape})"))
    }

    pub fn add_mechanical_design_geometric_presentation_representation(&mut self, items: &[Entity], context: Entity) -> Entity {
        let items = join(items);
        self.add_entity(&format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION(' ',({items}),{context})"))
    }

    // Writes the exchange structure to the given writer
    pub fn write<W: Write>(&self, writer: &mut W) -> std::io::Result<()> {
        writeln!(writer, "ISO-10303-21;")?;

        writeln!(writer, "HEADER;")?;
        writeln!(writer, "FILE_DESCRIPTION(({}),'1');", format_string(SCHEMA.description))?;
        writeln!(writer, "FILE_NAME({},{},(' '),(' '),{},' ',' ');", format_string(&self.name), format_string(&self.timestamp), format_string(&self.preprocessor))?;
        writeln!(writer, "FILE_SCHEMA(({}));", format_string(SCHEMA.identifier))?;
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
        let path = path.as_ref();
        let file = File::create(path).map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))?;
        let mut writer = BufWriter::new(file);

        self.write(&mut writer).map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))?;
        writer.flush().map_err(|e| StepError::SaveFileError(path.to_path_buf(), e))
    }

    // Formats a real value and keeps track of values that can't be represented, so that
    // saving can fail later on instead of silently writing a broken file
}

// Formats a real value as required by the STEP format, which is stricter than the default formatting of Rust:
// the value must always contain a decimal point, and an exponent must be written with an uppercase E.
//
// ISO 10303-21, clause 5.4 "Definition of tokens" [1], gives the production as
//
//     REAL = [ SIGN ] DIGIT { DIGIT } "." { DIGIT } [ "E" [ SIGN ] DIGIT { DIGIT } ]
//
// so the decimal point is mandatory even when no digits follow it, and it has to be
// present in the mantissa of an exponential value as well.
// 
// [1]: https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-5-4
pub fn format_real(value: f64) -> String {
    assert!(value.is_finite(), "The STEP format has no representation for {value}");

    // Default formatting using the Display implementation
    let formatted = format!("{value}");

    // Display never falls back to exponent notation, whatever the magnitude, so a decimal point is the only thing that can be missing.
    if formatted.contains('.') {
        formatted
    }
    else {
        formatted + "."
    }
}

// Formats a string as required by the STEP format.
//
// ISO 10303-21, clause 6.4.3.1 [1], requires an apostrophe and a reverse solidus inside a string to be written twice.
// Characters outside the basic alphabet are encoded with the control directives of clause 6.4.3.3: \X2\ introduces groups of four
// hexadecimal digits and \X4\ groups of eight, each group giving a position in the UCS codespace, and \X0\ ends the sequence.
//
// [1] https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-6-4-3
pub fn format_string(value: &str) -> String {
    let mut result = String::from("'");        // Resulting string, starts with opening apostrophe
    let mut directive: Option<&str> = None;    // Currently open directive, can be \X2\ or \X4\

    for c in value.chars() {
        if c.is_ascii_graphic() || c == ' ' {
            // The current character is ascii or whitespace
            // Close the directive, if currently open, before plain text resumes
            if directive.take().is_some() {
                result.push_str(r"\X0\");
            }

            // Append the character, with special treatment for apostrophes and reverse solidus
            match c {
                '\'' => result.push_str("''"),
                '\\' => result.push_str(r"\\"),
                _ => result.push(c),
            }
        }
        else {
            // The current character is non-ascii.
            // Choose whether an X2 or X4 directive is needed for the character and encode it with the appropriate number of bytes.
            // Anything beyond the basic multilingual plane needs the eight digits of \X4\ rather than a surrogate pair under \X2\.
            let code = c as u32;
            let (needed, encoded) = if code <= 0xFFFF {
                (r"\X2\", format!("{code:04X}"))
            }
            else {
                (r"\X4\", format!("{code:08X}"))
            };

            // Skip if the right run is already open. Nothing happens and the encoded bytes just extend it
            if directive != Some(needed) {
                // If the wrong run is open, close it before a new one of the needed type is opened
                if directive.is_some() {
                    result.push_str(r"\X0\");
                }

                // Open a new run of the needed type
                directive = Some(needed);
                result.push_str(needed);
            }

            result.push_str(&encoded);
        }
    }

    // Close any directive that is still open
    if directive.is_some() {
        result.push_str(r"\X0\");
    }

    // Add the closing apostroph
    result.push('\'');
    result
}

// Comma separated list of reals
fn reals(values: &[f64]) -> String {
    values.iter()
        .map(|&value| format_real(value))
        .collect::<Vec<_>>()
        .join(",")
}

// Comma separated list of generic values
fn join<T: Display>(values: &[T]) -> String {
    values.iter()
        .map(T::to_string)
        .collect::<Vec<_>>()
        .join(",")
}