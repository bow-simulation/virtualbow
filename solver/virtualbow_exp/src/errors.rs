use std::fmt::{Display, Formatter};
use std::path::PathBuf;

// Errors that can occur while writing an export file.
//
// The formats differ in what they can carry but not in how they can fail at this point,
// so they share one error. The path names the file and its extension the format.
#[derive(Debug)]
pub enum ExportError {
    SaveFileError(PathBuf, std::io::Error),
}

impl Display for ExportError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveFileError(path, e) => write!(f, "Failed to write file {}: {e}", path.display()),
        }
    }
}

impl std::error::Error for ExportError {}
