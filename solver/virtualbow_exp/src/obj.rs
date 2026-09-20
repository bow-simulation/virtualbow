use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::mesh::TriangleMesh;

// Errors that can occur while writing a Wavefront OBJ file
#[derive(Debug)]
pub enum ObjError {
    SaveFileError(PathBuf, std::io::Error),
}

impl Display for ObjError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveFileError(path, e) => write!(f, "Failed to write OBJ file {}: {e}", path.display()),
        }
    }
}

impl std::error::Error for ObjError {}

// Writes the mesh as a pair of Wavefront files: the geometry under the given path and
// the materials in a library beside it, named the same but ending in mtl.
//
// The format has no notion of units and the mesh is in metres, so whoever reads the file
// decides what a coordinate means. Importers that assume millimetres show a limb a
// thousand times too small.
pub fn save<P: AsRef<Path>>(mesh: &TriangleMesh, path: P) -> Result<(), ObjError> {
    let path = path.as_ref();
    let materials = path.with_extension("mtl");

    // The library is referenced by file name alone, so that the two files keep finding
    // each other when they are moved or renamed together
    let Some(reference) = materials.file_name() else {
        let error = std::io::Error::new(ErrorKind::InvalidInput, "The path does not name a file");
        return Err(ObjError::SaveFileError(path.to_path_buf(), error));
    };

    let reference = reference.to_string_lossy().into_owned();

    save_file(path, |writer| write_obj(mesh, &reference, writer))?;
    save_file(&materials, |writer| write_mtl(mesh, writer))
}

// Writes the geometry of the mesh, referring to the material library under the given name.
//
// A layer becomes an object of its own, named after the layer, and refers to the
// material it is made of. The two names are different things in the bow model and stay
// different here: several layers may be cut from the same material, and it is the
// material that carries the colour.
pub fn write_obj<W: Write>(mesh: &TriangleMesh, material_library: &str, writer: &mut W) -> std::io::Result<()> {
    let objects = safe_names(mesh.groups().iter().map(|group| group.name.as_str()), "layer");
    let (materials, used) = materials(mesh);

    writeln!(writer, "# Limb geometry exported by VirtualBow")?;
    writeln!(writer, "# {} vertices, {} triangles", mesh.vertices().len(), mesh.triangles().len())?;
    writeln!(writer)?;
    writeln!(writer, "mtllib {material_library}")?;

    // Positions and normals in the same order, so that a face refers to a vertex and to
    // its normal by one and the same index
    writeln!(writer)?;
    for vertex in mesh.vertices() {
        let position = vertex.position;
        writeln!(writer, "v {} {} {}", position.x, position.y, position.z)?;
    }

    writeln!(writer)?;
    for vertex in mesh.vertices() {
        let normal = vertex.normal;
        writeln!(writer, "vn {} {} {}", normal.x, normal.y, normal.z)?;
    }

    for ((group, object), &material) in mesh.groups().iter().zip(&objects).zip(&used) {
        writeln!(writer)?;
        writeln!(writer, "o {object}")?;
        writeln!(writer, "usemtl {}", materials[material].0)?;

        for &[a, b, c] in &mesh.triangles()[group.triangles.clone()] {
            // Indices are one based, and the empty field between the two slashes is the
            // texture coordinate that this mesh does not have
            writeln!(writer, "f {0}//{0} {1}//{1} {2}//{2}", a + 1, b + 1, c + 1)?;
        }
    }

    Ok(())
}

// Writes the materials that the layers are made of, one entry per material rather than
// one per layer
pub fn write_mtl<W: Write>(mesh: &TriangleMesh, writer: &mut W) -> std::io::Result<()> {
    writeln!(writer, "# Limb materials exported by VirtualBow")?;

    let (materials, _) = materials(mesh);
    for (name, [red, green, blue]) in materials {
        writeln!(writer)?;
        writeln!(writer, "newmtl {name}")?;
        writeln!(writer, "Kd {red} {green} {blue}")?;    // The material colour, which is what a viewer shows
        writeln!(writer, "Ka 0 0 0")?;                   // No ambient term, which would only wash the colour out
        writeln!(writer, "Ks 0 0 0")?;                   // No specular highlight
        writeln!(writer, "d 1")?;                        // Fully opaque
        writeln!(writer, "illum 1")?;                    // Lit by the diffuse colour alone
    }

    Ok(())
}

// The distinct materials of the mesh with their colours, in the order in which the
// layers first call for them, together with the material that each layer uses
fn materials(mesh: &TriangleMesh) -> (Vec<(String, [f64; 3])>, Vec<usize>) {
    let mut distinct: Vec<(&str, [f64; 3])> = Vec::new();
    let mut used: Vec<usize> = Vec::with_capacity(mesh.groups().len());

    for group in mesh.groups() {
        let index = distinct.iter().position(|(name, _)| *name == group.material).unwrap_or_else(|| {
            distinct.push((&group.material, group.colour));
            distinct.len() - 1
        });

        used.push(index);
    }

    let names = safe_names(distinct.iter().map(|(name, _)| *name), "material");
    let materials = names.into_iter().zip(distinct.iter().map(|(_, colour)| *colour)).collect();

    (materials, used)
}

// Turns the given names into fields that the format can carry and that still tell their
// subjects apart.
//
// Fields are separated by whitespace, so a space inside a name would split it into two,
// and an empty name would leave a statement without its argument. Replacing the spaces
// can make two names that were distinct end up the same, which is what the counting is
// for. The bow model requires layer names and material names to be unique among
// themselves, so nothing but this can bring two of them together.
fn safe_names<'a>(names: impl Iterator<Item = &'a str>, fallback: &str) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();

    for name in names {
        let base: String = name.chars()
            .map(|c| if c.is_whitespace() { '_' } else { c })
            .collect();

        let base = if base.is_empty() { String::from(fallback) } else { base };

        // Count up until the name is free
        let mut name = base.clone();
        for i in 2.. {
            if !result.contains(&name) {
                break;
            }

            name = format!("{base}_{i}");
        }

        result.push(name);
    }

    result
}

// Writes a file through a buffer, turning any failure into an error that names the path
fn save_file(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>) -> Result<(), ObjError> {
    let error = |e: std::io::Error| ObjError::SaveFileError(path.to_path_buf(), e);

    let file = File::create(path).map_err(error)?;
    let mut writer = BufWriter::new(file);

    write(&mut writer).map_err(error)?;
    writer.flush().map_err(error)
}
