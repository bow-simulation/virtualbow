use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::mesh::TriangleMesh;

// Errors that can occur while writing an STL file
#[derive(Debug)]
pub enum StlError {
    SaveFileError(PathBuf, std::io::Error),
}

impl Display for StlError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveFileError(path, e) => write!(f, "Failed to write STL file {}: {e}", path.display()),
        }
    }
}

impl std::error::Error for StlError {}

// Writes the mesh as an STL file under the given name.
//
// The format is a bare list of triangles: no colours, no shared vertices, no units, the
// mesh being in metres, and one name for the whole file rather than one per part. Groups
// are therefore lost, which makes TriangleMesh::shell_from_loft the mesh to write here.
// Writing the layered mesh gives a file whose layers cannot be told apart and whose
// interfaces belong to two solids at once, which is what a slicer complains about.
pub fn save<P: AsRef<Path>>(mesh: &TriangleMesh, name: &str, path: P) -> Result<(), StlError> {
    let path = path.as_ref();
    let error = |e: std::io::Error| StlError::SaveFileError(path.to_path_buf(), e);

    let file = File::create(path).map_err(error)?;
    let mut writer = BufWriter::new(file);

    write_stl(mesh, name, &mut writer).map_err(error)?;
    writer.flush().map_err(error)
}

// Writes the triangles of the mesh in the text form of the STL format.
//
// The binary form is a fifth of the size but has nowhere to put the name, since its
// header is free text that readers skip over, so the text form is what gets the solid
// named in a viewer.
pub fn write_stl<W: Write>(mesh: &TriangleMesh, name: &str, writer: &mut W) -> std::io::Result<()> {
    // The name runs to the end of the line, so anything that would end the line early
    // has to go. Spaces are no problem here, unlike in the OBJ format.
    let name: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();

    writeln!(writer, "solid {name}")?;

    for corners in mesh.triangles() {
        let [a, b, c] = corners.map(|i| mesh.vertices()[i as usize].position);

        // The format keeps one normal per triangle rather than per vertex, so the smooth
        // normals of the mesh have no place here and the facet normal is used. Many
        // readers ignore it and take the winding as the truth, which agrees with it.
        let normal = (b - a).cross(&(c - a)).normalize();

        writeln!(writer, "  facet normal {} {} {}", normal.x, normal.y, normal.z)?;
        writeln!(writer, "    outer loop")?;

        for corner in [a, b, c] {
            writeln!(writer, "      vertex {} {} {}", corner.x, corner.y, corner.z)?;
        }

        writeln!(writer, "    endloop")?;
        writeln!(writer, "  endfacet")?;
    }

    writeln!(writer, "endsolid {name}")
}
