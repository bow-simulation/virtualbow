#pragma once
#include "pre/models/ItemType.hpp"
#include <QObject>
#include <QList>
#include <compare>
#include <optional>

class Document;

// An item of the bow, identified by its type and its row among the items of that type
struct SelectedItem {
    ItemType type;
    int row;

    auto operator<=>(const SelectedItem&) const = default;
};

// The currently selected items of the bow, shared by all views
//
// Follows the changes of the bow: The selected items stay selected when their rows change, until they no longer exist.
// Has to be created before the views, because it must know about a change of the bow before they do.
class Selection: public QObject {
    Q_OBJECT

public:
    Selection(Document* document, QObject* parent = nullptr);

    const QList<SelectedItem>& selectedItems() const;           // Sorted by type and row
    QList<int> selectedRows(ItemType type) const;               // Rows of the selected items of the given type, sorted
    void setSelectedItems(const QList<SelectedItem>& items);    // Items that don't exist are ignored

signals:
    void selectionChanged();    // Emitted when the selected items have changed, including their rows (e.g. when a selected item was moved)

    // Emitted before selectionChanged(), but only if the change was made with setSelectedItems() and not by a change of the bow.
    // Only needed by TreeSelectionModel, because the tree doesn't show the changed bow yet when selectionChanged() is emitted.
    void itemsSelected();

private:
    Document* document;
    QList<SelectedItem> currentItems;

    bool itemExists(const SelectedItem& item) const;
    void onBowChanged(const std::optional<BowModel>& previous);
};
