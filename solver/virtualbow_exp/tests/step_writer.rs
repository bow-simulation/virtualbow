// Checks the STEP writer against expected output. The entity definitions are compared
// as text, since producing exactly the right text is the entire job of this layer.

use virtualbow_exp::step::writer::{format_real, format_string, Logical, SiUnit, Step};

// Builds a Step instance and returns the lines of the resulting file
fn write(build: impl FnOnce(&mut Step)) -> Vec<String> {
    let mut step = Step::new("Export", "VirtualBow 0.10", "2026-09-05T12:00:00");
    build(&mut step);

    let mut output = Vec::new();
    step.write(&mut output).expect("Writing to a vector can't fail");

    String::from_utf8(output).expect("Output is valid UTF-8").lines().map(String::from).collect()
}

// Returns only the entity definitions, without the header and the surrounding sections
fn data(build: impl FnOnce(&mut Step)) -> Vec<String> {
    let lines = write(build);
    let begin = lines.iter().position(|l| l == "DATA;").expect("File has a data section") + 1;
    let end = lines.iter().rposition(|l| l == "ENDSEC;").expect("File has a data section");

    lines[begin..end].to_vec()
}

#[test]
fn test_file_structure() {
    let lines = write(|step| {
        step.add_cartesian_point([0.0, 1.0, 2.0]);
    });

    assert_eq!(lines, [
        "ISO-10303-21;",
        "HEADER;",
        "FILE_DESCRIPTION(('STEP AP214'),'1');",
        "FILE_NAME('Export','2026-09-05T12:00:00',(' '),(' '),'VirtualBow 0.10',' ',' ');",
        "FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));",
        "ENDSEC;",
        "DATA;",
        "#1=CARTESIAN_POINT('',(0.,1.,2.));",
        "ENDSEC;",
        "END-ISO-10303-21;",
    ]);
}

#[test]
fn test_header_agrees_with_the_application_protocol() {
    // The schema declared in the header and the application protocol in the data
    // section describe the same thing and must not drift apart
    let lines = write(|step| {
        let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
        let contexts = step.add_application_context();
        step.add_assembly("Limb", contexts, context);
    });

    let schema = lines.iter().find(|l| l.starts_with("FILE_SCHEMA")).expect("File has a schema");
    let protocol = lines.iter().find(|l| l.contains("APPLICATION_PROTOCOL_DEFINITION")).expect("File has a protocol definition");

    assert!(schema.contains("AUTOMOTIVE_DESIGN"), "Unexpected schema: {schema}");
    assert!(protocol.contains("'automotive_design'"), "Unexpected protocol: {protocol}");
}

#[test]
fn test_entity_numbering() {
    // Entities are numbered consecutively, starting at one
    let lines = data(|step| {
        for i in 0..4 {
            step.add_cartesian_point([i as f64, 0.0, 0.0]);
        }
    });

    assert_eq!(lines, [
        "#1=CARTESIAN_POINT('',(0.,0.,0.));",
        "#2=CARTESIAN_POINT('',(1.,0.,0.));",
        "#3=CARTESIAN_POINT('',(2.,0.,0.));",
        "#4=CARTESIAN_POINT('',(3.,0.,0.));",
    ]);
}

#[test]
fn test_geometry_entities() {
    let lines = data(|step| {
        let point = step.add_cartesian_point([1.0, 2.0, 3.0]);
        let vertex = step.add_vertex_point(point);
        let direction = step.add_direction([0.0, 0.0, 1.0]);
        let vector = step.add_vector(direction, 1.0);
        let line = step.add_line(point, vector);
        let edge = step.add_edge_curve(vertex, vertex, line, Logical::True);
        let oriented = step.add_oriented_edge(edge, Logical::False);
        let edge_loop = step.add_edge_loop(&[oriented, oriented]);
        let bound = step.add_face_outer_bound(edge_loop, Logical::True);
        let placement = step.add_axis2_placement_3d(point, direction, direction);
        let plane = step.add_plane(placement);
        let face = step.add_advanced_face(&[bound], plane, Logical::True);
        let shell = step.add_closed_shell(&[face]);
        step.add_manifold_solid_brep("Layer 1", shell);
    });

    assert_eq!(lines, [
        "#1=CARTESIAN_POINT('',(1.,2.,3.));",
        "#2=VERTEX_POINT('',#1);",
        "#3=DIRECTION('',(0.,0.,1.));",
        "#4=VECTOR('',#3,1.);",
        "#5=LINE('',#1,#4);",
        "#6=EDGE_CURVE('',#2,#2,#5,.T.);",
        "#7=ORIENTED_EDGE('',*,*,#6,.F.);",
        "#8=EDGE_LOOP('',(#7,#7));",
        "#9=FACE_OUTER_BOUND('',#8,.T.);",
        "#10=AXIS2_PLACEMENT_3D('',#1,#3,#3);",
        "#11=PLANE('',#10);",
        "#12=ADVANCED_FACE('',(#9),#11,.T.);",
        "#13=CLOSED_SHELL('',(#12));",
        "#14=MANIFOLD_SOLID_BREP('Layer 1',#13);",
    ]);
}

#[test]
fn test_b_spline_entities() {
    let lines = data(|step| {
        let p = [
            step.add_cartesian_point([0.0, 0.0, 0.0]),
            step.add_cartesian_point([1.0, 0.0, 0.0]),
            step.add_cartesian_point([2.0, 0.0, 0.0]),
            step.add_cartesian_point([3.0, 0.0, 0.0]),
        ];

        step.add_b_spline_curve_with_knots(3, &p, Logical::False, Logical::False, &[4, 4], &[0.0, 1.0]);

        step.add_b_spline_surface_with_knots(
            1, 3, &[&p, &p],
            Logical::False, Logical::False, Logical::False,
            &[2, 2], &[4, 4], &[0.0, 1.0], &[0.0, 1.0],
        );
    });

    assert_eq!(lines[4], "#5=B_SPLINE_CURVE_WITH_KNOTS('',3,(#1,#2,#3,#4),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);");
    assert_eq!(lines[5], "#6=B_SPLINE_SURFACE_WITH_KNOTS('',1,3,((#1,#2,#3,#4),(#1,#2,#3,#4)),.UNSPECIFIED.,.F.,.F.,.F.,(2,2),(4,4),(0.,1.),(0.,1.),.UNSPECIFIED.);");
}

#[test]
fn test_styled_item() {
    let lines = data(|step| {
        let shell = step.add_closed_shell(&[]);
        let brep = step.add_manifold_solid_brep("Layer", shell);
        step.add_styled_item(brep, [1.0, 0.0, 0.5]);
    });

    assert_eq!(&lines[2..], [
        "#3=COLOUR_RGB('',1.,0.,0.5);",
        "#4=FILL_AREA_STYLE_COLOUR('',#3);",
        "#5=FILL_AREA_STYLE('',(#4));",
        "#6=SURFACE_STYLE_FILL_AREA(#5);",
        "#7=SURFACE_SIDE_STYLE('',(#6));",
        "#8=SURFACE_STYLE_USAGE(.BOTH.,#7);",
        "#9=PRESENTATION_STYLE_ASSIGNMENT((#8));",
        "#10=STYLED_ITEM('',(#9),#2);",
    ]);
}

#[test]
fn test_representation_context() {
    let lines = data(|step| {
        step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);
    });

    assert_eq!(lines, [
        "#1=DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.);",
        "#2=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);",
        "#3=(NAMED_UNIT(#1)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));",
        "#4=(NAMED_UNIT(#1)SOLID_ANGLE_UNIT()SI_UNIT($,.STERADIAN.));",
        "#5=(NAMED_UNIT(#2)LENGTH_UNIT()SI_UNIT($,.METRE.));",
        "#6=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.),#5);",
        "#7=(CONVERSION_BASED_UNIT('METRE',#6)LENGTH_UNIT()NAMED_UNIT(#2));",
        "#8=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-8),#7,'','');",
        "#9=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#8))GLOBAL_UNIT_ASSIGNED_CONTEXT((#7,#3,#4))REPRESENTATION_CONTEXT('NONE','WORKSPACE'));",
    ]);
}

#[test]
fn test_assembly_structure() {
    // One layer solid, wrapped in a part of its own and placed in an assembly
    let lines = data(|step| {
        let shell = step.add_closed_shell(&[]);
        let brep = step.add_manifold_solid_brep("Layer", shell);
        let context = step.add_geometric_representation_context(SiUnit::Radian, SiUnit::Steradian, SiUnit::Metre);

        let contexts = step.add_application_context();
        let assembly = step.add_assembly("Limb", contexts, context);
        let part = step.add_part("Layer", contexts, &[brep], context);

        step.add_next_assembly_usage_occurrence("1", assembly, part);
        step.add_mechanical_design_geometric_presentation_representation(&[brep], context);
    });

    assert_eq!(&lines[11..], [
        // The contexts that both products refer to
        "#12=APPLICATION_CONTEXT('core data for automotive mechanical design processes');",
        "#13=APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#12);",
        "#14=PRODUCT_DEFINITION_CONTEXT('part definition',#12,'design');",
        "#15=PRODUCT_CONTEXT('',#12,'mechanical');",

        // The assembly, whose representation holds a coordinate system but no geometry
        "#16=CARTESIAN_POINT('',(0.,0.,0.));",
        "#17=DIRECTION('',(0.,0.,1.));",
        "#18=DIRECTION('',(1.,0.,0.));",
        "#19=AXIS2_PLACEMENT_3D('',#16,#17,#18);",
        "#20=SHAPE_REPRESENTATION('Limb',(#19),#11);",
        "#21=PRODUCT('Limb','Limb','',(#15));",
        "#22=PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE(' ','NONE',#21,.NOT_KNOWN.);",
        "#23=PRODUCT_DEFINITION('','NONE',#22,#14);",
        "#24=PRODUCT_DEFINITION_SHAPE('NONE','NONE',#23);",
        "#25=SHAPE_DEFINITION_REPRESENTATION(#24,#20);",

        // The part, whose representation holds the solid alongside its coordinate system
        "#26=CARTESIAN_POINT('',(0.,0.,0.));",
        "#27=DIRECTION('',(0.,0.,1.));",
        "#28=DIRECTION('',(1.,0.,0.));",
        "#29=AXIS2_PLACEMENT_3D('',#26,#27,#28);",
        "#30=ADVANCED_BREP_SHAPE_REPRESENTATION('Layer',(#29,#2),#11);",
        "#31=PRODUCT('Layer','Layer','',(#15));",
        "#32=PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE(' ','NONE',#31,.NOT_KNOWN.);",
        "#33=PRODUCT_DEFINITION('','NONE',#32,#14);",
        "#34=PRODUCT_DEFINITION_SHAPE('NONE','NONE',#33);",
        "#35=SHAPE_DEFINITION_REPRESENTATION(#34,#30);",

        // The occurrence of the part within the assembly, which identifies the two
        // coordinate systems with each other
        "#36=NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','','',#23,#33,$);",
        "#37=PRODUCT_DEFINITION_SHAPE('','',#36);",
        "#38=ITEM_DEFINED_TRANSFORMATION('','',#19,#29);",
        "#39=(REPRESENTATION_RELATIONSHIP('','',#30,#20)REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#38)SHAPE_REPRESENTATION_RELATIONSHIP());",
        "#40=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#39,#37);",

        "#41=MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION(' ',(#2),#11);",
    ]);
}

#[test]
fn test_format_real() {
    // A real must always contain a decimal point, which the default formatting of Rust
    // does not provide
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

    // Exponent notation is never used, so small and large magnitudes are spelled out
    assert_eq!(format_real(1e-8), "0.00000001");
    assert_eq!(format_real(0.00001), "0.00001");
    assert_eq!(format_real(-2.5e-7), "-0.00000025");
    assert_eq!(format_real(1e16), "10000000000000000.");
    assert_eq!(format_real(1.5e20), "150000000000000000000.");

    // Every result must round-trip and be a syntactically valid real
    for value in [0.0, 1.0, -1.0, 0.25, 1e-8, 1e16, 1.5e20, f64::MIN_POSITIVE, f64::MAX, f64::MIN, 0.1 + 0.2] {
        let formatted = format_real(value);
        assert!(formatted.contains('.'), "{formatted} has no decimal point");
        assert!(!formatted.contains(['e', 'E']), "{formatted} uses exponent notation");

        let parsed: f64 = formatted.parse().expect("Result is a valid number");
        assert_eq!(parsed, value, "{formatted} does not round-trip");
    }
}

#[test]
fn test_format_string() {
    assert_eq!(format_string(""), "''");
    assert_eq!(format_string("Layer 1"), "'Layer 1'");

    // Apostrophes and backslashes are escaped by doubling them
    assert_eq!(format_string("Bob's Bow"), "'Bob''s Bow'");
    assert_eq!(format_string("a\\b"), "'a\\\\b'");

    // Characters outside of the basic alphabet are encoded as code points, four
    // hexadecimal digits each, and consecutive ones share a single run
    assert_eq!(format_string("Rücken"), "'R\\X2\\00FC\\X0\\cken'");
    assert_eq!(format_string("äöü"), "'\\X2\\00E400F600FC\\X0\\'");

    // Beyond the basic multilingual plane a code point needs \X4\ with eight digits,
    // since a group encodes a code point rather than a UTF-16 code unit
    assert_eq!(format_string("a😀b"), "'a\\X4\\0001F600\\X0\\b'");

    // Mixing the two ends the one run before starting the other
    assert_eq!(format_string("ä😀"), "'\\X2\\00E4\\X0\\\\X4\\0001F600\\X0\\'");
    assert_eq!(format_string("😀ä"), "'\\X4\\0001F600\\X0\\\\X2\\00E4\\X0\\'");

    // Control characters are not part of the basic alphabet either
    assert_eq!(format_string("a\nb"), "'a\\X2\\000A\\X0\\b'");
}
