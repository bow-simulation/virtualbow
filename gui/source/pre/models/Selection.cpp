#include "Selection.hpp"
#include "Document.hpp"
#include <algorithm>

// Finds an item of the previous bow in the current one by its id, since its row might have changed. Empty if it no longer exists.
static std::optional<SelectedItem> findItem(const SelectedItem& item, const BowModel& previous, const BowModel& current) {
    if(item.type == ItemType::TOPLEVEL) {
        return item;    // Always in the same place
    }

    ObjectId id = withItems(previous, item.type, [&](const auto& items) { return itemId(items[item.row]); });

    return withItems(current, item.type, [&](const auto& items) -> std::optional<SelectedItem> {
        for(int row = 0; row < static_cast<int>(items.size()); ++row) {
            if(itemId(items[row]) == id) {
                return SelectedItem{ .type = item.type, .row = row };
            }
        }
        return std::nullopt;
    });
}

Selection::Selection(Document* document, QObject* parent):
    QObject(parent),
    document(document)
{
    // A newly opened document starts without selected items
    QObject::connect(document, &Document::opened, this, [this] { setSelectedItems({}); });

    QObject::connect(document, &Document::bowChanged, this, &Selection::onBowChanged);
}

const QList<SelectedItem>& Selection::selectedItems() const {
    return currentItems;
}

QList<int> Selection::selectedRows(ItemType type) const {
    QList<int> rows;
    for(const SelectedItem& item: currentItems) {
        if(item.type == type) {
            rows.append(item.row);
        }
    }

    return rows;
}

void Selection::setSelectedItems(const QList<SelectedItem>& items) {
    QList<SelectedItem> newItems;
    for(const SelectedItem& item: items) {
        if(itemExists(item) && !newItems.contains(item)) {
            newItems.append(item);
        }
    }
    std::ranges::sort(newItems);

    if(newItems != currentItems) {
        currentItems = newItems;
        emit itemsSelected();
        emit selectionChanged();
    }
}

bool Selection::itemExists(const SelectedItem& item) const {
    if(!document->hasBow()) {
        return false;
    }

    int count = (item.type == ItemType::TOPLEVEL)
        ? TopLevelItem::COUNT
        : withItems(document->getBow(), item.type, [](const auto& items) { return static_cast<int>(items.size()); });

    return item.row >= 0 && item.row < count;
}

void Selection::onBowChanged(const std::optional<BowModel>& previous) {
    QList<SelectedItem> newItems;
    for(const SelectedItem& item: currentItems) {    // Empty if there was no bow before
        if(auto found = findItem(item, *previous, document->getBow())) {
            newItems.append(*found);
        }
    }
    std::ranges::sort(newItems);

    if(newItems != currentItems) {
        currentItems = newItems;
        emit selectionChanged();
    }
}
