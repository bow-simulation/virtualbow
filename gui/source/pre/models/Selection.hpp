#pragma once
#include "pre/models/ItemType.hpp"
#include <QObject>
#include <QVariant>
#include <QList>

class QItemSelectionModel;
class QModelIndex;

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

signals:
    void selectionChanged();    // Emitted when the selected items have changed, including their rows (e.g. when a selected item was moved)

private:
    QItemSelectionModel* selectionModel;
    QList<SelectedItem> currentItems;
    QVariantList currentIds;        // Ids of the current items, for finding them again after the model was reset
    QVariantList idsBeforeReset;

    void update();
    QModelIndex modelIndex(const SelectedItem& item) const;    // Invalid if the item doesn't exist
};
