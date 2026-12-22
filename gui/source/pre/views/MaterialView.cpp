#include "MaterialView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

MaterialView::MaterialView(Document* document, int index) {
    auto material = [index](auto& bow) { return elementAt(bow.section.materials, index); };

    addHeading("General");
    addProperty("Color", colorEditor(document, field(material, &Material::color), "change material color", Tooltips::MaterialColor));
    addProperty("Density", doubleEditor(document, field(material, &Material::density), "change density", Quantities::density, DoubleRange::positive(1.0), Tooltips::MaterialDensity));

    addHeading("Elasticity");
    addProperty("Young's modulus", doubleEditor(document, field(material, &Material::youngs_modulus), "change Young's modulus", Quantities::elastic_modulus, DoubleRange::positive(0.1e9), Tooltips::MaterialYoungsModulus));
    addProperty("Shear modulus", doubleEditor(document, field(material, &Material::shear_modulus), "change shear modulus", Quantities::elastic_modulus, DoubleRange::positive(0.1e9), Tooltips::MaterialShearModulus));

    addHeading("Strength");
    addProperty("Tensile strength", doubleEditor(document, field(material, &Material::tensile_strength), "change tensile strength", Quantities::stress, DoubleRange::nonNegative(0.1e6), Tooltips::MaterialTensileStrength));
    addProperty("Compressive strength", doubleEditor(document, field(material, &Material::compressive_strength), "change compressive strength", Quantities::stress, DoubleRange::nonNegative(0.1e6), Tooltips::MaterialCompressiveStrength));
    addProperty("Margin of safety", doubleEditor(document, field(material, &Material::margin_of_safety), "change margin of safety", Quantities::ratio, DoubleRange::nonNegative(1e-2), Tooltips::MaterialMarginOfSafety));

    addStretch();
}
