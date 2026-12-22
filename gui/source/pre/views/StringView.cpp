#include "StringView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/utils/IntegerRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

StringView::StringView(Document* document) {
    auto string = [](auto& bow) { return &bow.string; };

    addProperty("Strand stiffness", doubleEditor(document, field(string, &BowString::strand_stiffness), "change strand stiffness", Quantities::linear_stiffness, DoubleRange::positive(1.0), Tooltips::StringLinearStiffness));
    addProperty("Strand density", doubleEditor(document, field(string, &BowString::strand_density), "change strand density", Quantities::linear_density, DoubleRange::positive(1e-4), Tooltips::StringLinearDensity));
    addProperty("Num. Strands", integerEditor(document, field(string, &BowString::num_strands), "change number of strands", IntegerRange::positive(), Tooltips::StringNumStrands));
    addStretch();
}
