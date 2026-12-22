#include "SplineView.hpp"
#include "primitive/TableView.hpp"
#include "pre/models/TableModel.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

SplineView::SplineView(Document* document, int index) {
    auto segment = [index](auto& bow) { return elementAt(bow.profile.segments, index); };
    auto points = field(alternative<Spline>(segment), &Spline::points);

    auto tableView = new TableView();
    tableView->setToolTip(Tooltips::ProfileSplineInput);
    tableView->setModel(new TableModel(document, points, "change spline points", "X", "Y", Quantities::length, Quantities::length, false, tableView));
    tableView->setItemDelegateForColumn(0, new TableDelegate(Quantities::length, DoubleRange::unrestricted(1e-3)));
    tableView->setItemDelegateForColumn(1, new TableDelegate(Quantities::length, DoubleRange::unrestricted(1e-3)));

    addWidget(tableView);
}
