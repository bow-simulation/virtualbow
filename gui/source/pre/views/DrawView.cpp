#include "DrawView.hpp"
#include "DrawLengthView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

DrawView::DrawView(Document* document) {
    addProperty("Brace height", doubleEditor(document, [](auto& bow) { return &bow.draw.brace_height; }, "change brace height", Quantities::length, DoubleRange::positive(1e-3), Tooltips::BraceHeight));
    addProperty("Draw length", new DrawLengthView(document));
    addStretch();
}
