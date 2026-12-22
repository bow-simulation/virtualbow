#include "WidthView.hpp"
#include "primitive/TableView.hpp"
#include "pre/models/TableModel.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

WidthView::WidthView(Document* document) {
    auto tableView = new TableView();
    tableView->setToolTip(Tooltips::WidthInput);
    tableView->setModel(new TableModel(document, [](auto& bow) { return &bow.section.width; }, "change width", "Length", "Width", Quantities::ratio, Quantities::length, true, tableView));
    tableView->setItemDelegateForColumn(0, new TableDelegate(Quantities::ratio, DoubleRange::inclusive(0.0, 1.0, 0.1e-3)));
    tableView->setItemDelegateForColumn(1, new TableDelegate(Quantities::length, DoubleRange::positive(0.1e-3)));

    addWidget(tableView);
}
