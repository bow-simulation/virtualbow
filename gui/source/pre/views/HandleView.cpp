#include "HandleView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"
#include <QComboBox>

HandleView::HandleView(Document* document) {
    auto handle = [](auto& bow) { return &bow.handle; };
    auto rigid = alternative<RigidHandle>(handle);

    auto selectionBox = createSelectionBox(Tooltips::HandleTypeDefinition, {
        {"Flexible", Tooltips::HandleTypeFlexible},
        {"Rigid", Tooltips::HandleTypeRigid}
    });

    // The editors keep their values while the handle is flexible, which are used when switching back to rigid
    auto lengthEdit = doubleEditor(document, field(rigid, &RigidHandle::length), "change handle length", Quantities::length, DoubleRange::nonNegative(1e-3), Tooltips::HandleLength);
    auto angleEdit = doubleEditor(document, field(rigid, &RigidHandle::angle), "change handle angle", Quantities::angle, DoubleRange::unrestricted(1e-2), Tooltips::HandleAngle);
    auto pivotEdit = doubleEditor(document, field(rigid, &RigidHandle::pivot), "change handle pivot", Quantities::length, DoubleRange::unrestricted(1e-3), Tooltips::HandlePivot);

    addProperty("Type", selectionBox);
    int lengthRow = addProperty("Length", lengthEdit);
    int angleRow = addProperty("Angle", angleEdit);
    int pivotRow = addProperty("Pivot", pivotEdit);
    addStretch();

    // Show the editors of the rigid handle only if selected
    auto updateVisibility = [=, this]() {
        bool visible = selectionBox->currentIndex() == 1;
        setVisible(lengthRow, visible);
        setVisible(angleRow, visible);
        setVisible(pivotRow, visible);
    };
    QObject::connect(selectionBox, &QComboBox::currentIndexChanged, this, updateVisibility);

    bindAlternative(selectionBox, document, handle, "change handle type", [=](int index) -> Handle {
        if(index == 1) {
            return RigidHandle{ .length = lengthEdit->value(), .angle = angleEdit->value(), .pivot = pivotEdit->value() };
        }
        return FlexibleHandle{};
    });

    updateVisibility();
}
