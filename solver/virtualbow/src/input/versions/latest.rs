// Bow file version 5
// Used in VirtualBow versions 0.11.*

use itertools::Itertools;
use serde::{Deserialize, Serialize};
use super::{version1, version4};

pub use version1::Width;
pub use version1::Height;
pub use version1::Damping;
pub use version4::Settings;
pub use version4::Draw;
pub use version4::DrawLength;
pub use version4::Handle;
pub use version4::RigidHandle;
pub use version4::Layer;
pub use version4::LayerAlignment;
pub use version4::Profile;
pub use version4::ProfileSegment;
pub use version4::Line;
pub use version4::Arc;
pub use version4::Spiral;
pub use version4::Spline;
pub use version4::ArrowMass;
pub use version4::BowString;
pub use version4::Masses;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BowModel {
    pub comment: String,
    pub settings: Settings,
    pub handle: Handle,
    pub draw: Draw,
    pub profile: Profile,
    pub section: Section,
    pub string: BowString,
    pub masses: Masses,
    pub damping: Damping,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Section {
    pub alignment: LayerAlignment,
    pub width: Width,
    pub materials: Vec<Material>,
    pub layers: Vec<Layer>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    pub color: Color,
    pub density: f64,
    pub youngs_modulus: f64,
    pub shear_modulus: f64,
    pub tensile_strength: f64,
    pub compressive_strength: f64,
    pub margin_of_safety: f64
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8
}

impl Default for Color {
    fn default() -> Self {
        Self { r: 208, g: 179, b: 145 }
    }
}

impl From<version4::BowModel> for BowModel {
    fn from(model: version4::BowModel) -> BowModel {
        let materials = model.section.materials.into_iter().map(|material| {
            Material {
                name: material.name,
                color: convert_color(&material.color),
                density: material.density,
                youngs_modulus: material.youngs_modulus,
                shear_modulus: material.shear_modulus,
                tensile_strength: material.tensile_strength,
                compressive_strength: material.compressive_strength,
                margin_of_safety: material.margin_of_safety
            }
        }).collect_vec();

        let section = Section {
            alignment: model.section.alignment,
            width: model.section.width,
            materials,
            layers: model.section.layers,
        };

        Self {
            comment: model.comment,
            settings: model.settings,
            handle: model.handle,
            draw: model.draw,
            profile: model.profile,
            section,
            string: model.string,
            masses: model.masses,
            damping: model.damping,
        }
    }
}

// Colors were previously stored as strings of the form "#rrggbb".
// Invalid strings are replaced by the default color.
fn convert_color(color: &str) -> Color {
    let digits = color.strip_prefix('#').filter(|digits| digits.len() == 6);
    let value = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());

    value.map_or(Color::default(), |value| {
        let [_, r, g, b] = value.to_be_bytes();
        Color { r, g, b }
    })
}