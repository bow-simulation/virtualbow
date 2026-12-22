#include "LayerView.hpp"
#include "Bindings.hpp"
#include "primitive/TableView.hpp"
#include "pre/models/TableModel.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/Language.hpp"
#include <QComboBox>

LayerView::LayerView(Document* document, int index) {
    auto layer = [index](auto& bow) { return elementAt(bow.section.layers, index); };

    // Selection of the layer's material from the available materials
    auto materialBox = new QComboBox();
    materialBox->setToolTip(Tooltips::LayerMaterialSelection);

    // Keep the available materials up to date. Connected before the binding, so that the selection is updated afterwards.
    auto updateMaterials = [=] {
        QStringList names;
        for(const Material& material: document->getBow().section.materials) {
            names.append(QString::fromStdString(material.name));
        }

        QStringList items;
        for(int i = 0; i < materialBox->count(); ++i) {
            items.append(materialBox->itemText(i));
        }

        if(names != items) {
            QSignalBlocker blocker(materialBox);
            materialBox->clear();
            for(const QString& name: names) {
                materialBox->addItem(name);
                materialBox->setItemData(materialBox->count() - 1, Tooltips::LayerMaterialItem.arg(name), Qt::ToolTipRole);
            }
        }
    };

    updateMaterials();
    QObject::connect(document, &Document::bowChanged, materialBox, updateMaterials);
    bindSelection(materialBox, document, field(layer, &Layer::material), "change layer material");

    addProperty("Material", materialBox);

    // Table of the layer's height
    auto tableView = new TableView();
    tableView->setToolTip(Tooltips::LayerHeightInput);
    tableView->setModel(new TableModel(document, field(layer, &Layer::height), "change layer height", "Length", "Thickness", Quantities::ratio, Quantities::length, true, tableView));
    tableView->setItemDelegateForColumn(0, new TableDelegate(Quantities::ratio, DoubleRange::inclusive(0.0, 1.0, 1e-4)));
    tableView->setItemDelegateForColumn(1, new TableDelegate(Quantities::length, DoubleRange::nonNegative(1e-4)));

    addWidget(tableView);
}
