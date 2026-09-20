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
//
// https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-6-4-4-3
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity(usize);

impl Display for Entity {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

// The contexts that every product in a file refers to, created by Step::add_application_context
//
// https://www.steptools.com/stds/stp_aim/html/t_product_context.html
// https://www.steptools.com/stds/stp_aim/html/t_product_definition_context.html
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductContexts {
    product: Entity,       // PRODUCT_CONTEXT
    definition: Entity,    // PRODUCT_DEFINITION_CONTEXT
}

// A part in the product structure, as created by Step::add_part and Step::add_assembly.
// Placing one part inside another takes more than the two products, which is why the
// shape representation and the coordinate system it is built on are carried along.
//
// https://www.steptools.com/stds/stp_aim/html/t_product_definition.html
// https://www.steptools.com/stds/stp_aim/html/t_shape_representation.html
// https://www.steptools.com/stds/stp_aim/html/t_axis2_placement_3d.html
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    definition: Entity,       // PRODUCT_DEFINITION
    representation: Entity,   // SHAPE_REPRESENTATION or a subtype of it, holding the geometry
    placement: Entity,        // AXIS2_PLACEMENT_3D that representation is built on
}

// The three-valued logic type of the STEP format
//
// https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-12-1-1-4
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logical {
    True,
    False,
    Unknown,
}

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

// SI units as used by the geometric representation context. Their names are values of
// a schema enumeration and are written between dots like any other enumeration value.
//
// https://www.steptools.com/stds/stp_aim/html/t_si_unit_name.html
// https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-6-4-5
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

// The values identifying an application protocol, which the header and the data section have to agree on
struct Schema {
    identifier: &'static str,    // For FILE_SCHEMA in the header
    description: &'static str,   // For FILE_DESCRIPTION in the header
    context: &'static str,       // Application context in the data section
    protocol: &'static str,      // Application protocol belonging to that context
    year: u32,
}

// Wrapper over a small subset of the STEP format.
// This only assembles entity instances and writes them out, it does not check that the result is a valid product model.
pub struct Step {
    name: String,
    preprocessor: String,
    timestamp: String,
    data: Vec<String>,
}

impl Step {
    // Application protocol that the written files conform to.
    //
    // This is AP214, which is the protocol that the entities used here belong to: the
    // product structure around an ADVANCED_BREP_SHAPE_REPRESENTATION, and colors by way of
    // a MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION. It is also the most widely
    // supported protocol for a solid model with colors.
    //
    // The header and the application context in the data section have to describe the same
    // protocol [1], otherwise the file claims to be something that it isn't. Keeping all
    // five values together is what makes moving to a successor such as AP242 a single edit.
    //
    // https://www.steptools.com/stds/stp_aim/html/t_application_protocol_definition.html
    // [1]: https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-8-2-4
    const SCHEMA: Schema = Schema {
        identifier: "AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }",
        description: "STEP AP214",
        context: "core data for automotive mechanical design processes",
        protocol: "automotive_design",
        year: 2000,
    };

    // Create a new Step instance.
    // The timestamp for the header is passed in rather than taken from the clock, so that the output is reproducible.
    pub fn new(name: &str, preprocessor: &str, timestamp: &str) -> Self {
        Self {
            name: name.to_string(),
            preprocessor: preprocessor.to_string(),
            timestamp: timestamp.to_string(),
            data: Vec::new(),
        }
    }

    // https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-11-2
    fn add_entity(&mut self, definition: &str) -> Entity {
        let entity = Entity(self.data.len() + 1);
        self.data.push(format!("{entity}={definition};"));

        entity
    }

    // https://www.steptools.com/stds/stp_aim/html/t_cartesian_point.html
    pub fn add_cartesian_point(&mut self, coordinates: [f64; 3]) -> Entity {
        let coordinates = reals(&coordinates);
        self.add_entity(&format!("CARTESIAN_POINT('',({coordinates}))"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_vertex_point.html
    pub fn add_vertex_point(&mut self, vertex_geometry: Entity) -> Entity {
        self.add_entity(&format!("VERTEX_POINT('',{vertex_geometry})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_direction.html
    pub fn add_direction(&mut self, direction_ratios: [f64; 3]) -> Entity {
        let direction_ratios = reals(&direction_ratios);
        self.add_entity(&format!("DIRECTION('',({direction_ratios}))"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_vector.html
    pub fn add_vector(&mut self, orientation: Entity, magnitude: f64) -> Entity {
        let magnitude = format_real(magnitude);
        self.add_entity(&format!("VECTOR('',{orientation},{magnitude})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_line.html
    pub fn add_line(&mut self, pnt: Entity, dir: Entity) -> Entity {
        self.add_entity(&format!("LINE('',{pnt},{dir})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_b_spline_curve_with_knots.html
    pub fn add_b_spline_curve_with_knots(
        &mut self,
        degree: usize,
        control_points_list: &[Entity],
        closed_curve: Logical,
        self_intersect: Logical,
        knot_multiplicities: &[usize],
        knots: &[f64],
    ) -> Entity {
        let control_points_list = join(control_points_list);
        let knot_multiplicities = join(knot_multiplicities);
        let knots = reals(knots);

        self.add_entity(&format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{degree},({control_points_list}),.UNSPECIFIED.,{closed_curve},{self_intersect},({knot_multiplicities}),({knots}),.UNSPECIFIED.)"
        ))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_b_spline_surface_with_knots.html
    pub fn add_b_spline_surface_with_knots(
        &mut self,
        u_degree: usize,
        v_degree: usize,
        control_points_list: &[&[Entity]],
        u_closed: Logical,
        v_closed: Logical,
        self_intersect: Logical,
        u_multiplicities: &[usize],
        v_multiplicities: &[usize],
        u_knots: &[f64],
        v_knots: &[f64],
    ) -> Entity {
        let control_points_list = control_points_list.iter().map(|row| format!("({})", join(row))).collect::<Vec<_>>().join(",");
        let u_multiplicities = join(u_multiplicities);
        let v_multiplicities = join(v_multiplicities);
        let u_knots = reals(u_knots);
        let v_knots = reals(v_knots);

        self.add_entity(&format!(
            "B_SPLINE_SURFACE_WITH_KNOTS('',{u_degree},{v_degree},({control_points_list}),.UNSPECIFIED.,{u_closed},{v_closed},{self_intersect},({u_multiplicities}),({v_multiplicities}),({u_knots}),({v_knots}),.UNSPECIFIED.)"
        ))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_edge_curve.html
    pub fn add_edge_curve(&mut self, edge_start: Entity, edge_end: Entity, edge_geometry: Entity, same_sense: Logical) -> Entity {
        self.add_entity(&format!("EDGE_CURVE('',{edge_start},{edge_end},{edge_geometry},{same_sense})"))
    }

    // The two vertices are derived from the edge and are written as an asterisk [1]
    //
    // https://www.steptools.com/stds/stp_aim/html/t_oriented_edge.html
    // [1]: https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-12-2-3
    pub fn add_oriented_edge(&mut self, edge_element: Entity, orientation: Logical) -> Entity {
        self.add_entity(&format!("ORIENTED_EDGE('',*,*,{edge_element},{orientation})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_axis2_placement_3d.html
    pub fn add_axis2_placement_3d(&mut self, location: Entity, axis: Entity, ref_direction: Entity) -> Entity {
        self.add_entity(&format!("AXIS2_PLACEMENT_3D('',{location},{axis},{ref_direction})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_plane.html
    pub fn add_plane(&mut self, position: Entity) -> Entity {
        self.add_entity(&format!("PLANE('',{position})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_edge_loop.html
    pub fn add_edge_loop(&mut self, edge_list: &[Entity]) -> Entity {
        let edge_list = join(edge_list);
        self.add_entity(&format!("EDGE_LOOP('',({edge_list}))"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_face_outer_bound.html
    pub fn add_face_outer_bound(&mut self, bound: Entity, orientation: Logical) -> Entity {
        self.add_entity(&format!("FACE_OUTER_BOUND('',{bound},{orientation})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_advanced_face.html
    pub fn add_advanced_face(&mut self, bounds: &[Entity], face_geometry: Entity, same_sense: Logical) -> Entity {
        let bounds = join(bounds);
        self.add_entity(&format!("ADVANCED_FACE('',({bounds}),{face_geometry},{same_sense})"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_closed_shell.html
    pub fn add_closed_shell(&mut self, cfs_faces: &[Entity]) -> Entity {
        let cfs_faces = join(cfs_faces);
        self.add_entity(&format!("CLOSED_SHELL('',({cfs_faces}))"))
    }

    // https://www.steptools.com/stds/stp_aim/html/t_manifold_solid_brep.html
    pub fn add_manifold_solid_brep(&mut self, name: &str, outer: Entity) -> Entity {
        let name = format_string(name);
        self.add_entity(&format!("MANIFOLD_SOLID_BREP({name},{outer})"))
    }

    // Assigns a surface color to the given item, by way of the chain of presentation
    // style entities that the STEP format requires for it
    //
    // https://www.steptools.com/stds/stp_aim/html/t_styled_item.html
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

    // Creates the representation context together with the units it refers to. Most of
    // them are complex entity instances, which name each of their supertypes in turn [1].
    //
    // https://www.steptools.com/stds/stp_aim/html/t_geometric_representation_context.html
    // [1]: https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-12-2-5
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

    // Creates the application context that every product in the file refers to, along
    // with the protocol definition that identifies the schema they follow
    //
    // https://www.steptools.com/stds/stp_aim/html/t_application_context.html
    pub fn add_application_context(&mut self) -> ProductContexts {
        let schema_context = format_string(Self::SCHEMA.context);
        let application_context = self.add_entity(&format!("APPLICATION_CONTEXT({schema_context})"));

        let protocol = format_string(Self::SCHEMA.protocol);
        self.add_entity(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard',{protocol},{},{application_context})", Self::SCHEMA.year));

        let definition = self.add_entity(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',{application_context},'design')"));
        let product = self.add_entity(&format!("PRODUCT_CONTEXT('',{application_context},'mechanical')"));

        ProductContexts { product, definition }
    }

    // Creates a part holding the given shape representation items, which CAD systems
    // show as a separately named component
    //
    // https://www.steptools.com/stds/stp_aim/html/t_advanced_brep_shape_representation.html
    pub fn add_part(&mut self, name: &str, contexts: ProductContexts, items: &[Entity], context_of_items: Entity) -> Part {
        let placement = self.add_origin_placement();

        // The coordinate system is a representation item like the geometry itself
        let mut contents = vec![placement];
        contents.extend_from_slice(items);

        let items = join(&contents);
        let quoted = format_string(name);
        let representation = self.add_entity(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION({quoted},({items}),{context_of_items})"));

        self.add_product(name, contexts, representation, placement)
    }

    // Creates a part without geometry of its own, to hold other parts
    //
    // https://www.steptools.com/stds/stp_aim/html/t_shape_representation.html
    pub fn add_assembly(&mut self, name: &str, contexts: ProductContexts, context_of_items: Entity) -> Part {
        let placement = self.add_origin_placement();

        let quoted = format_string(name);
        let representation = self.add_entity(&format!("SHAPE_REPRESENTATION({quoted},({placement}),{context_of_items})"));

        self.add_product(name, contexts, representation, placement)
    }

    // Places the child part inside the parent, with their coordinate systems identified with each other.
    // The id tells apart the occurrences of a part that an assembly contains more than once.
    //
    // https://www.steptools.com/stds/stp_aim/html/t_next_assembly_usage_occurrence.html
    // https://www.steptools.com/stds/stp_aim/html/t_context_dependent_shape_representation.html
    pub fn add_next_assembly_usage_occurrence(&mut self, id: &str, parent: Part, child: Part) -> Entity {
        let id = format_string(id);
        let occurrence = self.add_entity(&format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE({id},'','',{},{},$)", parent.definition, child.definition));
        let occurrence_shape = self.add_entity(&format!("PRODUCT_DEFINITION_SHAPE('','',{occurrence})"));

        let transformation = self.add_entity(&format!("ITEM_DEFINED_TRANSFORMATION('','',{},{})", parent.placement, child.placement));
        let relationship = self.add_entity(&format!(
            "(REPRESENTATION_RELATIONSHIP('','',{},{})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION({transformation})SHAPE_REPRESENTATION_RELATIONSHIP())",
            child.representation, parent.representation
        ));

        self.add_entity(&format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION({relationship},{occurrence_shape})"))
    }

    // Creates the product around a shape representation: the product itself, its single version and definition,
    // and the link from that definition to the representation. The name is used as both the identifier and the name of the product,
    // since importers differ in which of the two they show.
    //
    // https://www.steptools.com/stds/stp_aim/html/t_product_definition.html
    fn add_product(&mut self, name: &str, contexts: ProductContexts, representation: Entity, placement: Entity) -> Part {
        let ProductContexts { product: product_context, definition: definition_context } = contexts;

        let name = format_string(name);
        let product = self.add_entity(&format!("PRODUCT({name},{name},'',({product_context}))"));
        let formation = self.add_entity(&format!("PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE(' ','NONE',{product},.NOT_KNOWN.)"));
        let definition = self.add_entity(&format!("PRODUCT_DEFINITION('','NONE',{formation},{definition_context})"));

        let definition_shape = self.add_entity(&format!("PRODUCT_DEFINITION_SHAPE('NONE','NONE',{definition})"));
        self.add_entity(&format!("SHAPE_DEFINITION_REPRESENTATION({definition_shape},{representation})"));

        Part { definition, representation, placement }
    }

    // The global coordinate system, which a shape representation is built on
    fn add_origin_placement(&mut self) -> Entity {
        let location = self.add_cartesian_point([0.0, 0.0, 0.0]);
        let axis = self.add_direction([0.0, 0.0, 1.0]);
        let ref_direction = self.add_direction([1.0, 0.0, 0.0]);

        self.add_axis2_placement_3d(location, axis, ref_direction)
    }

    // https://www.steptools.com/stds/stp_aim/html/t_mechanical_design_geometric_presentation_representation.html
    pub fn add_mechanical_design_geometric_presentation_representation(&mut self, items: &[Entity], context_of_items: Entity) -> Entity {
        let items = join(items);
        self.add_entity(&format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION(' ',({items}),{context_of_items})"))
    }

    // Writes the exchange structure to the given writer
    //
    // https://www.steptools.com/stds/step/IS_final_p21e3.html#clause-5-3
    pub fn write<W: Write>(&self, writer: &mut W) -> std::io::Result<()> {
        writeln!(writer, "ISO-10303-21;")?;

        writeln!(writer, "HEADER;")?;
        writeln!(writer, "FILE_DESCRIPTION(({}),'1');", format_string(Self::SCHEMA.description))?;
        writeln!(writer, "FILE_NAME({},{},(' '),(' '),{},' ',' ');", format_string(&self.name), format_string(&self.timestamp), format_string(&self.preprocessor))?;
        writeln!(writer, "FILE_SCHEMA(({}));", format_string(Self::SCHEMA.identifier))?;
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
fn format_real(value: f64) -> String {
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
fn format_string(value: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_real() {
        // A real must always contain a decimal point, which the default formatting of Rust does not provide
        assert_eq!(format_real(0.0), "0.");
        assert_eq!(format_real(1.0), "1.");
        assert_eq!(format_real(-1.0), "-1.");
        assert_eq!(format_real(-0.0), "-0.");
        assert_eq!(format_real(42.0), "42.");

        // Values that already have a fractional part are written as they are
        assert_eq!(format_real(0.25), "0.25");
        assert_eq!(format_real(-1.5), "-1.5");
        assert_eq!(format_real(0.0001), "0.0001");
        assert_eq!(format_real(0.1 + 0.2), "0.30000000000000004");

        // Exponent notation is never used in our implementation
        assert_eq!(format_real(1e-8), "0.00000001");
        assert_eq!(format_real(0.00001), "0.00001");
        assert_eq!(format_real(-2.5e-7), "-0.00000025");
        assert_eq!(format_real(1e16), "10000000000000000.");
        assert_eq!(format_real(1.5e20), "150000000000000000000.");

        // Every result must round-trip
        for value in [0.0, 1.0, -1.0, 0.25, 1e-8, 1e16, 1.5e20, f64::MIN_POSITIVE, f64::MAX, f64::MIN, 0.1 + 0.2] {
            let formatted = format_real(value);
            let parsed: f64 = formatted.parse().expect("Result is a valid number");
            assert_eq!(parsed, value);
        }
    }

    #[test]
    fn test_format_string() {
        assert_eq!(format_string(""), "''");
        assert_eq!(format_string("Layer 1"), "'Layer 1'");

        // Apostrophes and backslashes are escaped by doubling them
        assert_eq!(format_string("Bob's Bow"), "'Bob''s Bow'");
        assert_eq!(format_string("a\\b"), "'a\\\\b'");

        // Characters outside of the basic alphabet are encoded as code points, four hexadecimal digits each, using \X2\
        assert_eq!(format_string("Rücken"), "'R\\X2\\00FC\\X0\\cken'");
        assert_eq!(format_string("äöü"), "'\\X2\\00E400F600FC\\X0\\'");

        // Beyond the basic multilingual plane a code point needs \X4\ with eight digits
        assert_eq!(format_string("a😀b"), "'a\\X4\\0001F600\\X0\\b'");

        // Mixing the two ends the one run before starting the other
        assert_eq!(format_string("ä😀"), "'\\X2\\00E4\\X0\\\\X4\\0001F600\\X0\\'");
        assert_eq!(format_string("😀ä"), "'\\X4\\0001F600\\X0\\\\X2\\00E4\\X0\\'");

        // Control characters are not part of the basic alphabet either
        assert_eq!(format_string("a\nb"), "'a\\X2\\000A\\X0\\b'");
    }
}
