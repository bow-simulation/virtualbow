#include "ArcView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

ArcView::ArcView(Document* document, int index) {
    auto segment = [index](auto& bow) { return elementAt(bow.profile.segments, index); };
    auto arc = alternative<Arc>(segment);

    addProperty("Length", doubleEditor(document, field(arc, &Arc::length), "change segment length", Quantities::length, DoubleRange::positive(1e-3), Tooltips::ArcSegmentLength));
    addProperty("Radius", doubleEditor(document, field(arc, &Arc::radius), "change segment radius", Quantities::length, DoubleRange::unrestricted(1e-3), Tooltips::ArcSegmentRadius));
    addStretch();
}
