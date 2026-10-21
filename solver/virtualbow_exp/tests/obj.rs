// Checks the Wavefront OBJ export against the mesh it is written from. The output is
// compared as text, since producing the right text is the entire job of this layer.

use std::path::Path;

use virtualbow::geometry::LimbGeometry;
use virtualbow::input::{BowModel, Height, Layer, Material};
use virtualbow_exp::sampling::SampledLimbGeometry;
use virtualbow_exp::mesh::TriangleMesh;
use virtualbow_exp::obj::{save, write_mtl, write_obj};

// Deviation of the discretization from the true geometry
const TOLERANCE: f64 = 1e-5;

fn mesh_of(model: &BowModel) -> TriangleMesh {
    let geometry = LimbGeometry::new(model).expect("The example model is valid");
    TriangleMesh::new(&SampledLimbGeometry::new(&geometry, TOLERANCE))
}

fn simple() -> TriangleMesh {
    mesh_of(&virtualbow_exp::examples::simple_limb())
}

// The same limb, but with layer and material names that contain a space
fn tapered() -> TriangleMesh {
    mesh_of(&virtualbow_exp::examples::tapered_limb())
}

// The two files that the mesh is written to, as text
fn written(mesh: &TriangleMesh) -> (String, String) {
    let mut obj = Vec::new();
    let mut mtl = Vec::new();

    write_obj(mesh, "limb.mtl", &mut obj).expect("Writing to a vector can't fail");
    write_mtl(mesh, &mut mtl).expect("Writing to a vector can't fail");

    (
        String::from_utf8(obj).expect("Output is valid UTF-8"),
        String::from_utf8(mtl).expect("Output is valid UTF-8"),
    )
}

// The lines that start with the given keyword, without the keyword itself
fn entries<'a>(text: &'a str, keyword: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|line| line.strip_prefix(keyword))
        .filter(|rest| rest.starts_with(' '))
        .map(str::trim)
        .collect()
}

// The numbers of one line
fn numbers(entry: &str) -> Vec<f64> {
    entry.split_whitespace().map(|value| value.parse().expect("Entry is made of numbers")).collect()
}

#[test]
fn test_file_structure() {
    for mesh in [simple(), tapered()] {
        let (obj, mtl) = written(&mesh);

        assert!(obj.starts_with('#'), "The file does not begin with a comment");
        assert_eq!(entries(&obj, "mtllib"), ["limb.mtl"]);

        // One position and one normal per vertex, one face per triangle
        assert_eq!(entries(&obj, "v").len(), mesh.vertices().len());
        assert_eq!(entries(&obj, "vn").len(), mesh.vertices().len());
        assert_eq!(entries(&obj, "f").len(), mesh.triangles().len());

        // One object using one material per layer, and every material it names is declared
        assert_eq!(entries(&obj, "o").len(), mesh.groups().len());
        assert_eq!(entries(&obj, "usemtl").len(), mesh.groups().len());

        let declared = entries(&mtl, "newmtl");
        for material in entries(&obj, "usemtl") {
            assert!(declared.contains(&material), "Material {material} is used but not declared");
        }
    }
}

#[test]
fn test_objects_are_named_after_layers_and_materials_after_materials() {
    // The two are different things in the bow model and stay different here, which is
    // the reason for the second file in the first place
    let (obj, mtl) = written(&tapered());

    assert_eq!(entries(&obj, "o"), ["Back", "Fade_Out", "Lens", "Fade_In"]);
    assert_eq!(entries(&obj, "usemtl"), ["Glass_Fibre", "Maple", "Bamboo", "Horn"]);
    assert_eq!(entries(&mtl, "newmtl"), entries(&obj, "usemtl"));

    assert_ne!(entries(&obj, "o"), entries(&obj, "usemtl"), "The two names carry the same information");
}

#[test]
fn test_positions_and_normals_are_written_exactly() {
    // The default formatting of Rust is the shortest text that reads back as the same
    // number, so nothing is lost on the way into the file
    for mesh in [simple(), tapered()] {
        let (obj, _) = written(&mesh);

        let positions = entries(&obj, "v");
        let normals = entries(&obj, "vn");

        for (i, vertex) in mesh.vertices().iter().enumerate() {
            assert_eq!(numbers(positions[i]), vertex.position.as_slice(), "Position {i} differs");
            assert_eq!(numbers(normals[i]), vertex.normal.as_slice(), "Normal {i} differs");
        }
    }
}

#[test]
fn test_faces_reference_the_triangles_one_based() {
    for mesh in [simple(), tapered()] {
        let (obj, _) = written(&mesh);

        for (entry, &corners) in entries(&obj, "f").iter().zip(mesh.triangles()) {
            let indices: Vec<u32> = entry.split_whitespace().map(|corner| {
                // A corner is written as vertex//normal, with the texture coordinate in
                // between left out. Both indices address the same vertex.
                let (vertex, normal) = corner.split_once("//").expect("A corner has two fields");
                assert_eq!(vertex, normal, "Corner {corner} uses different indices");

                vertex.parse().expect("An index is a number")
            }).collect();

            assert_eq!(indices, corners.map(|i| i + 1), "Unexpected face {entry}");
        }
    }
}

#[test]
fn test_objects_hold_the_triangles_of_their_layer() {
    // The faces between two object statements are the ones of the corresponding group,
    // which is what makes the layers separate objects in a viewer
    for mesh in [simple(), tapered()] {
        let (obj, _) = written(&mesh);

        let mut group = 0;
        let mut count = 0;

        for line in obj.lines().chain(["o end"]) {
            if line.starts_with("o ") {
                if group > 0 {
                    assert_eq!(count, mesh.groups()[group - 1].triangles.len(), "Object {group} has the wrong number of faces");
                }

                group += 1;
                count = 0;
            }
            else if line.starts_with("f ") {
                count += 1;
            }
        }

        assert_eq!(group, mesh.groups().len() + 1, "Not every group became an object");
    }
}

#[test]
fn test_materials_carry_their_colour() {
    for mesh in [simple(), tapered()] {
        let (_, mtl) = written(&mesh);
        let colours = entries(&mtl, "Kd");

        assert_eq!(colours.len(), mesh.groups().len());
        for (entry, group) in colours.iter().zip(mesh.groups()) {
            assert_eq!(numbers(entry), group.colour, "Unexpected colour for material {}", group.material);
        }
    }
}

#[test]
fn test_layers_of_one_material_share_its_entry() {
    // A material is declared once no matter how many layers are cut from it, which is
    // what the format is built for and what naming materials after layers would lose
    let mut model = virtualbow_exp::examples::simple_limb();
    model.section.layers = vec![
        Layer::new("Back", "Maple", Height::constant(0.004)),
        Layer::new("Belly", "Maple", Height::constant(0.004)),
    ];

    let (obj, mtl) = written(&mesh_of(&model));

    assert_eq!(entries(&obj, "o"), ["Back", "Belly"]);
    assert_eq!(entries(&obj, "usemtl"), ["Maple", "Maple"]);
    assert_eq!(entries(&mtl, "newmtl"), ["Maple"]);
}

#[test]
fn test_names_with_spaces_are_made_safe() {
    // Fields are separated by whitespace, so a name like "Fade Out" would be read as two
    let mesh = tapered();
    let (obj, mtl) = written(&mesh);

    assert!(mesh.groups().iter().any(|group| group.name.contains(' ')), "The example has no layer name to fix");
    assert!(mesh.groups().iter().any(|group| group.material.contains(' ')), "The example has no material name to fix");

    for name in entries(&obj, "o").iter().chain(&entries(&obj, "usemtl")).chain(&entries(&mtl, "newmtl")) {
        assert!(!name.contains(char::is_whitespace), "Name {name} is not a single field");
    }
}

#[test]
fn test_names_that_collide_when_fixed_are_kept_apart() {
    // The bow model keeps layer names apart and material names apart, but two names that
    // differ only in a space become the same once the space is replaced
    let mut model = virtualbow_exp::examples::simple_limb();
    model.section.materials.push(Material::new("Glass_Fibre", "#123456", 1900.0, 40e9, 4e9));
    model.section.layers = vec![
        Layer::new("Core Left", "Glass Fibre", Height::constant(0.004)),
        Layer::new("Core_Left", "Glass_Fibre", Height::constant(0.004)),
    ];

    let (obj, mtl) = written(&mesh_of(&model));

    assert_eq!(entries(&obj, "o"), ["Core_Left", "Core_Left_2"]);
    assert_eq!(entries(&obj, "usemtl"), ["Glass_Fibre", "Glass_Fibre_2"]);
    assert_eq!(entries(&mtl, "newmtl"), ["Glass_Fibre", "Glass_Fibre_2"]);

    // The two materials keep the colour of their own definition
    let colours = entries(&mtl, "Kd");
    assert_ne!(colours[0], colours[1], "Both materials ended up the same colour");
}

#[test]
fn test_saved_files_find_each_other() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = directory.join("limb_export_test.obj");
    let materials = directory.join("limb_export_test.mtl");

    save(&simple(), &path).expect("The files are written");

    let obj = std::fs::read_to_string(&path).expect("The geometry file exists");
    let mtl = std::fs::read_to_string(&materials).expect("The material file exists");

    // The library is named without a directory, so that the pair can be moved together
    assert_eq!(entries(&obj, "mtllib"), ["limb_export_test.mtl"]);
    assert_eq!(entries(&mtl, "newmtl").len(), 3);
}
