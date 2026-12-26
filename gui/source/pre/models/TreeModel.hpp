#pragma once
#include "pre/models/Document.hpp"
#include "pre/models/ItemType.hpp"
#include "solver/BowModel.hpp"
#include "solver/Defaults.hpp"
#include <QAbstractItemModel>
#include <QHash>
#include <QIcon>
#include <functional>
#include <optional>

// Tree of the bow data's items, used for selecting them and for structural edits (inserting, removing, moving, renaming).
// Reads the bow data from the document and performs its edits as undoable modifications.
// Changes that the tree didn't make itself, like undo/redo or loading a file, reset it.
class TreeModel: public QAbstractItemModel {
    Q_OBJECT

public:
    TreeModel(Document* document, QObject* parent = nullptr);

    // Insert a new item with default values at the given row
    void insertMaterial(int row);
    void insertLayer(int row);
    void insertSegment(int row, SegmentType type);

    // Remove one or more items, can be of different types
    bool canRemoveIndexes(const QModelIndexList& indexes) const;
    void removeIndexes(QModelIndexList indexes);

    // Move one or more items of the same type by one row, either up (offset = -1) or down (offset = 1)
    bool canMoveIndexes(const QModelIndexList& indexes, int offset) const;
    void moveIndexes(QModelIndexList indexes, int offset);

    // Abstract method implementations

    QModelIndex index(int row, int column, const QModelIndex& parent = QModelIndex()) const override;
    QModelIndex parent(const QModelIndex& index) const override;
    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    int columnCount(const QModelIndex& parent = QModelIndex()) const override;

    Qt::ItemFlags flags(const QModelIndex& index) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    bool setData(const QModelIndex& index, const QVariant& value, int role = Qt::EditRole) override;

signals:
    // Emitted when the tree structure of the bow model has been modified (including names)
    void contentModified();

private:
    Document* document;
    bool updating;    // Whether the tree is currently modifying the bow data itself
    mutable QHash<QString, QIcon> icons;    // Icons that were already loaded, by their path

    const BowModel& bow() const;

    // Returns the icon with the given path. Every icon is only loaded once, because rendering
    // the SVG files is slow and views ask for the icons each time they are laid out.
    QIcon loadIcon(const QString& path) const;

    // Modifies the bow data in a way that changes the structure of the tree.
    // The calling method is responsible for notifying the views (beginInsertRows, etc.)
    void modifyStructure(const QString& undoText, const std::function<void(BowModel&)>& change, MergeKey merge = {});

    // Resets the tree if something that it shows was changed by anything other than the tree itself
    void onBowChanged(const std::optional<BowModel>& previous);

    // Change a single item and notify the views
    void insertItem(ItemType type, int row, const std::function<void(BowModel&)>& insert);
    void removeItem(ItemType type, int row, const QString& undoText, MergeKey merge);
    void moveItem(ItemType type, int row, int offset, const QString& undoText, MergeKey merge);
};
