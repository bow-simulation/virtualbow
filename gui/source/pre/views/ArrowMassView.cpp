#include "ArrowMassView.hpp"
#include "Bindings.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"
#include <QVBoxLayout>
#include <QStackedLayout>
#include <QComboBox>

ArrowMassView::ArrowMassView(Document* document) {
    auto arrow = [](auto& bow) { return &bow.masses.arrow; };

    auto selectionBox = createSelectionBox(Tooltips::ArrowMassDefinition, {
        {"Mass", Tooltips::ArrowMassAbsolute},
        {"Mass per force", Tooltips::ArrowMassPerForce},
        {"Mass per energy", Tooltips::ArrowMassPerEnergy}
    });

    // Each kind of arrow mass has its own editor. The initial values are defaults in case the bow uses another kind of arrow mass.
    auto massEdit = new DoubleSpinBox(Quantities::mass, DoubleRange::positive(1e-3));
    massEdit->setToolTip(Tooltips::ArrowMassAbsolute);
    massEdit->setValue(Units::Gram.toBase(20.0));
    bindDouble(massEdit, document, field(alternative<Mass>(arrow), &Mass::value), "change arrow mass");

    auto massPerForceEdit = new DoubleSpinBox(Quantities::mass_per_force, DoubleRange::positive(1e-6));
    massPerForceEdit->setToolTip(Tooltips::ArrowMassPerForce);
    massPerForceEdit->setValue(Units::Grain_Per_PoundForce.toBase(10.0));
    bindDouble(massPerForceEdit, document, field(alternative<MassPerForce>(arrow), &MassPerForce::value), "change arrow mass");

    auto massPerEnergyEdit = new DoubleSpinBox(Quantities::mass_per_energy, DoubleRange::positive(1e-4));
    massPerEnergyEdit->setToolTip(Tooltips::ArrowMassPerEnergy);
    massPerEnergyEdit->setValue(Units::Grain_Per_Joule.toBase(8.0));    // Equivalent to 10gpp for 22" linear powerstroke
    bindDouble(massPerEnergyEdit, document, field(alternative<MassPerEnergy>(arrow), &MassPerEnergy::value), "change arrow mass");

    auto stack = new QStackedLayout();
    stack->addWidget(massEdit);
    stack->addWidget(massPerForceEdit);
    stack->addWidget(massPerEnergyEdit);

    auto vbox = new QVBoxLayout();
    vbox->setContentsMargins(0, 0, 0, 0);
    vbox->addWidget(selectionBox);
    vbox->addLayout(stack);
    setLayout(vbox);

    // Show the editor of the selected kind of arrow mass
    QObject::connect(selectionBox, &QComboBox::currentIndexChanged, stack, &QStackedLayout::setCurrentIndex);

    bindAlternative(selectionBox, document, arrow, "change arrow mass definition", [=](int index) -> ArrowMass {
        switch(index) {
            case 1: return MassPerForce{ .value = massPerForceEdit->value() };
            case 2: return MassPerEnergy{ .value = massPerEnergyEdit->value() };
            default: return Mass{ .value = massEdit->value() };
        }
    });
}
