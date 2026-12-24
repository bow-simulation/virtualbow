#include "Selection.hpp"
#include <QItemSelectionModel>

Selection::Selection(QItemSelectionModel* selectionModel, QObject* parent):
    QObject(parent),
    selectionModel(selectionModel)
{
    const QAbstractItemModel* model = selectionModel->model();

    // The selection model has no signal for when only the rows of the selected items change, so the model has to be observed as well
    QObject::connect(selectionModel, &QItemSelectionModel::selectionChanged, this, &Selection::update);
    QObject::connect(model, &QAbstractItemModel::rowsInserted, this, &Selection::update);
    QObject::connect(model, &QAbstractItemModel::rowsRemoved, this, &Selection::update);
    QObject::connect(model, &QAbstractItemModel::rowsMoved, this, &Selection::update);

    // Keep the selection when the model is reset, e.g. by undo/redo of structural changes. It is cleared before the reset, closing any
    // editors of items that might no longer exist, since the reset itself would clear it without a selection changed signal.
    // Afterwards it is restored for the items that still exist.
    QObject::connect(model, &QAbstractItemModel::modelAboutToBeReset, this, [this] {
        itemsBeforeReset = currentItems;
        this->selectionModel->clearSelection();
    });
    QObject::connect(model, &QAbstractItemModel::modelReset, this, [this] {
        setSelectedItems(itemsBeforeReset);
    });

    update();
}

const QList<SelectedItem>& Selection::selectedItems() const {
    return currentItems;
}

void Selection::setSelectedItems(const QList<SelectedItem>& items) {
    QItemSelection selection;
    for(const SelectedItem& item: items) {
        QModelIndex index = modelIndex(item);
        if(index.isValid()) {
            selection.select(index, index);
        }
    }

    if(!selection.isEmpty()) {
        selectionModel->setCurrentIndex(selection.indexes().first(), QItemSelectionModel::NoUpdate);
    }
    selectionModel->select(selection, QItemSelectionModel::ClearAndSelect);
}

QModelIndex Selection::modelIndex(const SelectedItem& item) const {
    const QAbstractItemModel* model = selectionModel->model();
    QModelIndex parent = (item.type != ItemType::TOPLEVEL) ? model->index(item.type, 0) : QModelIndex();    // The type of a child item is the row of its parent
    return model->index(item.row, 0, parent);
}

void Selection::update() {
    QList<SelectedItem> items;
    for(const QModelIndex& index: selectionModel->selectedIndexes()) {
        items.append(SelectedItem {
            .type = static_cast<ItemType>(index.internalId()),
            .row = index.row()
        });
    }

    if(items != currentItems) {
        currentItems = items;
        emit selectionChanged();
    }
}
