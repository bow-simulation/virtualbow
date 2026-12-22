#include "DrawLengthView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"
#include <QVBoxLayout>
#include <QComboBox>

DrawLengthView::DrawLengthView(Document* document) {
    auto drawLength = [](auto& bow) { return &bow.draw.draw_length; };

    // Both kinds of draw length consist of a single value, which is edited by the same editor
    auto value = [](auto& bow) {
        return std::visit([](auto& length) { return &length.value; }, bow.draw.draw_length);
    };

    auto selectionBox = createSelectionBox(Tooltips::DrawLengthDefinition, {
        {"Standard", Tooltips::DrawLengthStandard},
        {"AMO", Tooltips::DrawLengthAMO}
    });

    auto lengthEdit = new DoubleSpinBox(Quantities::length, DoubleRange::nonNegative(1e-3));
    bindDouble(lengthEdit, document, value, "change draw length");

    auto vbox = new QVBoxLayout();
    vbox->setContentsMargins(0, 0, 0, 0);
    vbox->addWidget(selectionBox);
    vbox->addWidget(lengthEdit);
    setLayout(vbox);

    // Set the tooltip of the editor according to the selection
    auto updateTooltip = [=]() {
        lengthEdit->setToolTip((selectionBox->currentIndex() == 0) ? Tooltips::DrawLengthStandard : Tooltips::DrawLengthAMO);
    };
    QObject::connect(selectionBox, &QComboBox::currentIndexChanged, this, updateTooltip);

    // Switching the kind of draw length keeps the value
    bindAlternative(selectionBox, document, drawLength, "change draw length definition", [=](int index) -> DrawLength {
        if(index == 1) {
            return AMODrawLength{ .value = lengthEdit->value() };
        }
        return StandardDrawLength{ .value = lengthEdit->value() };
    });

    updateTooltip();
}
