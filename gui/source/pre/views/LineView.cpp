#include "LineView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

LineView::LineView(Document* document, int index) {
    auto segment = [index](auto& bow) { return elementAt(bow.profile.segments, index); };
    auto line = alternative<Line>(segment);

    addProperty("Length", doubleEditor(document, field(line, &Line::length), "change segment length", Quantities::length, DoubleRange::positive(1e-3), Tooltips::LineSegmentLength));
    addStretch();
}
