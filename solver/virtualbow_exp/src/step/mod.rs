// Export of the limb in the STEP format, as exact geometry with one solid per layer.
//
// The writer knows the entities of the format but nothing about bows, and the conversion
// uses it to build the limb out of them.

mod conversion;
mod writer;

pub use conversion::{convert_to_step, ConversionError};
pub use writer::{Entity, Logical, Part, ProductContexts, SiUnit, Step};
