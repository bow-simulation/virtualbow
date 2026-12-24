#pragma once
#include "pre/models/ItemType.hpp"
#include <QObject>
#include <QModelIndex>
#include <QList>

class QItemSelectionModel;

// An item of the model tree, identified by its type and its row among the items of that type
struct SelectedItem {
    ItemType type;
    int row;

    bool operator==(const SelectedItem&) const = default;
};

// The currently selected items of the bow, shared by all views
//
// The selection itself is stored in the selection model of the tree view, which already keeps track of the selected items when
// rows are inserted, removed or moved. This class makes it available to the other views without them having to know about the tree.
class Selection: public QObject {
    Q_OBJECT

public:
    Selection(QItemSelectionModel* selectionModel, QObject* parent = nullptr);

    const QList<SelectedItem>& selectedItems() const;
    void setSelectedItems(const QList<SelectedItem>& items);    // Items that don't exist are ignored

    // Model index of an item or an invalid one if it doesn't exist. Only needed for keeping track of an
    // item independently of the selection, by storing the index as a QPersistentModelIndex.
    QModelIndex modelIndex(const SelectedItem& item) const;

signals:
    void selectionChanged();    // Emitted when the selected items have changed, including their rows (e.g. when a selected item was moved)

private:
    QItemSelectionModel* selectionModel;
    QList<SelectedItem> currentItems;
    QList<SelectedItem> itemsBeforeReset;

    void update();
};
