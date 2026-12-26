#include "TreeSelectionModel.hpp"
#include "TreeModel.hpp"
#include <algorithm>

TreeSelectionModel::TreeSelectionModel(TreeModel* model, Selection* selection, QObject* parent):
    QItemSelectionModel(model, parent),
    selection(selection)
{
    // Items were selected in the tree
    QObject::connect(this, &QItemSelectionModel::selectionChanged, selection, [this, selection] {
        selection->setSelectedItems(treeItems());
    });

    // Items were selected by another view
    QObject::connect(selection, &Selection::itemsSelected, this, &TreeSelectionModel::updateTree);

    // The tree loses its selection when the model is reset, e.g. by undo/redo of structural changes
    QObject::connect(model, &QAbstractItemModel::modelReset, this, &TreeSelectionModel::updateTree);

    updateTree();
}

QList<SelectedItem> TreeSelectionModel::treeItems() const {
    QList<SelectedItem> items;
    for(const QModelIndex& index: selectedIndexes()) {
        items.append(SelectedItem {
            .type = static_cast<ItemType>(index.internalId()),
            .row = index.row()
        });
    }

    return items;
}

void TreeSelectionModel::updateTree() {
    // Leave the tree alone if it is already up to date, especially if the items were selected there.
    // Otherwise the current index would change while the user is selecting several items.
    if(std::ranges::is_permutation(treeItems(), selection->selectedItems())) {
        return;
    }

    QItemSelection indexes;
    for(const SelectedItem& item: selection->selectedItems()) {
        QModelIndex parent = (item.type != ItemType::TOPLEVEL) ? model()->index(item.type, 0) : QModelIndex();    // The type of a child item is the row of its parent
        QModelIndex index = model()->index(item.row, 0, parent);
        indexes.select(index, index);
    }

    if(!indexes.isEmpty()) {
        setCurrentIndex(indexes.indexes().first(), QItemSelectionModel::NoUpdate);
    }
    select(indexes, QItemSelectionModel::ClearAndSelect);
}
