// The limb sampled along its length, together with the topology of its layers, as the common
// source for the export formats and for drawing the limb in the user interface

use nalgebra::SVector;

mod geometry;
mod sections;
mod topology;

pub use geometry::{Layer, SampledLimbGeometry};
pub use sections::Section;
pub use topology::{Edge, EdgeKind, Face, OrientedEdge, Surface, Vertex};

pub type Vector3 = SVector<f64, 3>;    // TODO: Define common small vector types somewhere central

// Indices into the pair of points at a layer boundary
pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;
