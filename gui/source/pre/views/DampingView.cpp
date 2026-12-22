#include "DampingView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

DampingView::DampingView(Document* document) {
    auto damping = [](auto& bow) { return &bow.damping; };

    addProperty("Limb damping ratio", doubleEditor(document, field(damping, &Damping::damping_ratio_limbs), "change limb damping ratio", Quantities::ratio, DoubleRange::inclusive(0.0, 1.0, 1e-2), Tooltips::DampingRatioLimbs));
    addProperty("String damping ratio", doubleEditor(document, field(damping, &Damping::damping_ratio_string), "change string damping ratio", Quantities::ratio, DoubleRange::inclusive(0.0, 1.0, 1e-2), Tooltips::DampingRatioString));
    addStretch();
}
