#pragma once
#include "pre/models/Document.hpp"
#include "solver/BowModel.hpp"
#include "solver/Defaults.hpp"
#include <QAbstractItemModel>
#include <QStringList>
#include <functional>
#include <optional>

// Types of items in the model tree, exposed via the id's of the model indices
enum ItemType {
    TOPLEVEL,    // Top level items, which can have other item types as children
    MATERIAL,    // Single material item under "Materials"
    LAYER,       // Single layer item under "Layers"
    SEGMENT      // Single profile segment under "Profile"
};

// The top-level items in the model tree and their row indices
enum TopLevelItem {
    COMMENTS = 0,
    SETTINGS = 1,
    HANDLE = 2,
    DRAW = 3,
    MATERIALS = 4,
    LAYERS = 5,
    PROFILE = 6,
    WIDTH = 7,
    STRING = 8,
    MASSES = 9,
    DAMPING = 10,

    LAST = DAMPING,
    COUNT = LAST + 1
};

// Tree of the bow data's items, used for selecting them and for structural edits (inserting, removing, moving, renaming).
// Reads the bow data from the main model and performs its edits as undoable modifications.
// Changes that the tree didn't make itself, like undo/redo or loading a file, reset it.
class TreeModel: public QAbstractItemModel {
    Q_OBJECT

public:
    TreeModel(Document* document, QObject* parent = nullptr);

    bool canInsertMaterial(const QModelIndexList& indexes);
    void insertMaterial(int row);
    void appendMaterial();

    bool canInsertLayer(const QModelIndexList& indexes);
    void insertLayer(int row);
    void appendLayer();

    bool canInsertSegment(const QModelIndexList& indexes);
    void insertSegment(int row, SegmentType type);
    void appendSegment(SegmentType type);

    bool canRemoveIndexes(QModelIndexList& indexes);
    void removeIndexes(QModelIndexList indexes);
    void removeMaterial(int row, const QString& undoText, MergeKey merge);
    void removeLayer(int row, const QString& undoText, MergeKey merge);
    void removeSegment(int row, const QString& undoText, MergeKey merge);

    bool canMoveIndexesUp(const QModelIndexList& indexes);
    void moveIndexesUp(QModelIndexList indexes);

    bool canMoveIndexesDown(const QModelIndexList& indexes);
    void moveIndexesDown(QModelIndexList indexes);

    void swapMaterials(int i, int j, const QString& undoText, MergeKey merge);
    void swapLayers(int i, int j, const QString& undoText, MergeKey merge);
    void swapSegments(int i, int j, const QString& undoText, MergeKey merge);

    // Abstract method implementations

    QModelIndex index(int row, int column, const QModelIndex &parent = QModelIndex()) const override;

    QModelIndex parent(const QModelIndex &index) const override;

    int rowCount(const QModelIndex &parent = QModelIndex()) const override;

    int columnCount(const QModelIndex &parent = QModelIndex()) const override;

    Qt::ItemFlags flags(const QModelIndex &index) const override;

    QVariant data(const QModelIndex &index, int role = Qt::DisplayRole) const override;

    bool setData(const QModelIndex &index, const QVariant &value, int role = Qt::EditRole) override;

signals:
    // Emitted when the tree structure of the bow model has been modified (including names)
    void contentModified();

private:
    Document* document;
    bool updating;    // Whether the tree is currently modifying the bow data itself

    const BowModel& bow() const;

    // Modifies the bow data in a way that changes the structure of the tree.
    // The calling method is responsible for notifying the views (beginInsertRows, etc.)
    void modifyStructure(const QString& undoText, const std::function<void(BowModel&)>& change, MergeKey merge = {});

    // Resets the tree if something that it shows was changed by anything other than the tree itself
    void onBowChanged(const std::optional<BowModel>& previous);

    QString topLevelItemName(int row) const;
    QString topLevelToolTip(int row) const;
    QIcon topLevelItemIcon(int row) const;

    QString segmentName(int row) const;
    QString segmentTooltip(int row) const;
    QIcon segmentIcon(int row) const;
};
