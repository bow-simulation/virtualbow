#include "MassesView.hpp"
#include "ArrowMassView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

MassesView::MassesView(Document* document) {
    auto masses = [](auto& bow) { return &bow.masses; };

    addProperty("Arrow", new ArrowMassView(document));
    addProperty("String center", doubleEditor(document, field(masses, &Masses::string_center), "change string center mass", Quantities::mass, DoubleRange::nonNegative(1e-3), Tooltips::MassStringCenter));
    addProperty("String end", doubleEditor(document, field(masses, &Masses::string_end), "change string end mass", Quantities::mass, DoubleRange::nonNegative(1e-3), Tooltips::MassStringEnd));
    addProperty("Limb tip", doubleEditor(document, field(masses, &Masses::limb_tip), "change limb tip mass", Quantities::mass, DoubleRange::nonNegative(1e-3), Tooltips::MassLimbTip));
    addStretch();
}
