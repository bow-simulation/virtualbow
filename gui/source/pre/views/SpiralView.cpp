#include "SpiralView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

SpiralView::SpiralView(Document* document, int index) {
    auto segment = [index](auto& bow) { return elementAt(bow.profile.segments, index); };
    auto spiral = alternative<Spiral>(segment);

    addProperty("Length", doubleEditor(document, field(spiral, &Spiral::length), "change segment length", Quantities::length, DoubleRange::positive(1e-3), Tooltips::SpiralSegmentLength));
    addProperty("Radius (start)", doubleEditor(document, field(spiral, &Spiral::radius_start), "change segment start radius", Quantities::length, DoubleRange::unrestricted(1e-3), Tooltips::SpiralSegmentRadiusStart));
    addProperty("Radius (end)", doubleEditor(document, field(spiral, &Spiral::radius_end), "change segment end radius", Quantities::length, DoubleRange::unrestricted(1e-3), Tooltips::SpiralSegmentRadiusEnd));
    addStretch();
}
