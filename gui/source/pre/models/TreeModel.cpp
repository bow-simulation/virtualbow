#include "TreeModel.hpp"
#include <QIcon>
#include <algorithm>
#include <stdexcept>

// What the tree shows for an item

struct ItemInfo {
    QString name;
    QString tooltip;
    QString icon;
};

static ItemInfo topLevelInfo(int row) {
    switch(row) {
        case TopLevelItem::COMMENTS:  return { "Comments",  "Comments about this bow",                      ":/icons/model-comments.svg" };
        case TopLevelItem::SETTINGS:  return { "Settings",  "Settings for the simulation",                  ":/icons/model-settings.svg" };
        case TopLevelItem::HANDLE:    return { "Handle",    "Handle geometry",                              ":/icons/model-handle.svg" };
        case TopLevelItem::DRAW:      return { "Draw",      "Brace height and draw length",                 ":/icons/model-draw.svg" };
        case TopLevelItem::MATERIALS: return { "Materials", "Materials that can be assigned to the layers", ":/icons/model-materials.svg" };
        case TopLevelItem::LAYERS:    return { "Layers",    "Layers that make up the bow limbs",            ":/icons/model-layers.svg" };
        case TopLevelItem::PROFILE:   return { "Profile",   "Initial profile shape of the bow",             ":/icons/model-profile.svg" };
        case TopLevelItem::WIDTH:     return { "Width",     "Width variation of the limbs",                 ":/icons/model-width.svg" };
        case TopLevelItem::STRING:    return { "String",    "Properties of the bowstring",                  ":/icons/model-string.svg" };
        case TopLevelItem::MASSES:    return { "Masses",    "Masses of the arrow and other components",     ":/icons/model-masses.svg" };
        case TopLevelItem::DAMPING:   return { "Damping",   "Damping properties of limbs and string",       ":/icons/model-damping.svg" };
        default: throw std::invalid_argument("Unknown top level item");
    }
}

static ItemInfo segmentInfo(const Line&)   { return { "Line",   "Line segment defined by a single length",                      ":/icons/segment-line.svg" }; }
static ItemInfo segmentInfo(const Arc&)    { return { "Arc",    "Arc segment defined by length and radius",                     ":/icons/segment-arc.svg" }; }
static ItemInfo segmentInfo(const Spiral&) { return { "Spiral", "Spiral segment defined by length, start-radius and end-radius", ":/icons/segment-spiral.svg" }; }
static ItemInfo segmentInfo(const Spline&) { return { "Spline", "Spline segment defined by a series of control points",         ":/icons/segment-spline.svg" }; }

static ItemInfo itemInfo(const ProfileSegment& segment) {
    return std::visit([](const auto& segment) { return segmentInfo(segment); }, segment);
}

static ItemInfo itemInfo(const Material& material) {
    QString name = QString::fromStdString(material.name);
    return { name, "User-defined material \"" + name + "\"", ":/icons/model-material.svg" };
}

static ItemInfo itemInfo(const Layer& layer) {
    QString name = QString::fromStdString(layer.name);
    return { name, "User-defined layer \"" + name + "\"", ":/icons/model-layer.svg" };
}

static ObjectId itemId(const ProfileSegment& segment) {
    return std::visit([](const auto& segment) { return segment.id; }, segment);
}

static ObjectId itemId(const Material& material) {
    return material.id;
}

static ObjectId itemId(const Layer& layer) {
    return layer.id;
}

// Name of an item type as used in the undo texts
static QString typeName(ItemType type) {
    switch(type) {
        case ItemType::MATERIAL: return "material";
        case ItemType::LAYER:    return "layer";
        case ItemType::SEGMENT:  return "segment";
        default: throw std::invalid_argument("Not a child item type");
    }
}

// Calls the function with the list of the bow data that contains the items of the given type.
// This way, everything that works the same for all types only has to be implemented once.
template<typename Bow, typename Function>
static auto withItems(Bow& bow, ItemType type, Function function) {
    switch(type) {
        case ItemType::MATERIAL: return function(bow.section.materials);
        case ItemType::LAYER:    return function(bow.section.layers);
        case ItemType::SEGMENT:  return function(bow.profile.segments);
        default: throw std::invalid_argument("Not a child item type");
    }
}

static ItemType itemType(const QModelIndex& index) {
    return static_cast<ItemType>(index.internalId());
}

// Whether two bows have the same items in the tree, shown with the same names
static bool hasSameStructure(const BowModel& a, const BowModel& b) {
    auto sameItem = [](const auto& a, const auto& b) { return itemId(a) == itemId(b) && itemInfo(a).name == itemInfo(b).name; };

    return std::ranges::equal(a.section.materials, b.section.materials, sameItem)
        && std::ranges::equal(a.section.layers, b.section.layers, sameItem)
        && std::ranges::equal(a.profile.segments, b.profile.segments, sameItem);
}

TreeModel::TreeModel(Document* document, QObject* parent):
    QAbstractItemModel(parent),
    document(document),
    updating(false)
{
    // Emit modification signals on changes to data and tree structure
    QObject::connect(this, &QAbstractItemModel::dataChanged, this, &TreeModel::contentModified);
    QObject::connect(this, &QAbstractItemModel::rowsInserted, this, &TreeModel::contentModified);
    QObject::connect(this, &QAbstractItemModel::rowsRemoved, this, &TreeModel::contentModified);
    QObject::connect(this, &QAbstractItemModel::rowsMoved, this, &TreeModel::contentModified);
    QObject::connect(this, &QAbstractItemModel::modelReset, this, &TreeModel::contentModified);

    // Follow changes of the bow data
    QObject::connect(document, &Document::bowChanged, this, &TreeModel::onBowChanged);
}

const BowModel& TreeModel::bow() const {
    return document->getBow();
}

void TreeModel::modifyStructure(const QString& undoText, const std::function<void(BowModel&)>& change, MergeKey merge) {
    updating = true;
    document->modify(undoText, change, merge);
    updating = false;
}

void TreeModel::onBowChanged(const std::optional<BowModel>& previous) {
    if(updating) {
        return;    // The tree's own modifications notify the views already
    }

    if(!previous || !hasSameStructure(*previous, bow())) {
        beginResetModel();
        endResetModel();
    }
}

void TreeModel::insertMaterial(int row) {
    Material material {
        .name = bow().generateMaterialName(),
        .color = "#d0b391",
        .density = 675.0,
        .youngs_modulus = 12e9,
        .shear_modulus = 6e9
    };

    insertItem(ItemType::MATERIAL, row, [&](BowModel& bow) {
        bow.section.materials.insert(bow.section.materials.begin() + row, material);
    });
}

void TreeModel::insertLayer(int row) {
    Layer layer {
        .name = bow().generateLayerName(),
        .material = bow().section.materials.empty() ? "" : bow().section.materials.front().name,
        .height = {{0.0, 0.01}, {1.0, 0.01}}
    };

    insertItem(ItemType::LAYER, row, [&](BowModel& bow) {
        bow.section.layers.insert(bow.section.layers.begin() + row, layer);
    });
}

void TreeModel::insertSegment(int row, SegmentType type) {
    insertItem(ItemType::SEGMENT, row, [&](BowModel& bow) {
        bow.profile.segments.insert(bow.profile.segments.begin() + row, createDefaultSegment(type));
    });
}

// Indexes as a whole can be removed if none of them refers to a top-level item
bool TreeModel::canRemoveIndexes(const QModelIndexList& indexes) const {
    return std::ranges::none_of(indexes, [](const QModelIndex& index) {
        return itemType(index) == ItemType::TOPLEVEL;
    });
}

void TreeModel::removeIndexes(QModelIndexList indexes) {
    // Sort in reverse order by row, because the ones further down need to be removed first
    std::ranges::sort(indexes, std::ranges::greater(), &QModelIndex::row);

    // Removing several items is a single undo step
    MergeKey merge{ .group = MergeKey::newGroup(), .windowMs = 0 };

    for(const QModelIndex& index: indexes) {
        QString name = (indexes.size() > 1) ? "items" : typeName(itemType(index));
        removeItem(itemType(index), index.row(), "remove " + name, merge);
    }
}

// Indexes can be moved if they are sub-level items of the same category and none of them is already at the end of the list
bool TreeModel::canMoveIndexes(const QModelIndexList& indexes, int offset) const {
    return !indexes.isEmpty() && std::ranges::all_of(indexes, [&](const QModelIndex& index) {
        return itemType(index) != ItemType::TOPLEVEL
            && itemType(index) == itemType(indexes.first())
            && index.siblingAtRow(index.row() + offset).isValid();
    });
}

void TreeModel::moveIndexes(QModelIndexList indexes, int offset) {
    // Sort by row, because the first item in the direction of the movement needs to be moved first to make room for the others
    std::ranges::sort(indexes, std::ranges::less(), &QModelIndex::row);
    if(offset > 0) {
        std::ranges::reverse(indexes);
    }

    // Moving several items is a single undo step
    MergeKey merge{ .group = MergeKey::newGroup(), .windowMs = 0 };

    for(const QModelIndex& index: indexes) {
        QString name = (indexes.size() > 1) ? "items" : typeName(itemType(index));
        moveItem(itemType(index), index.row(), offset, "move " + name, merge);
    }
}

void TreeModel::insertItem(ItemType type, int row, const std::function<void(BowModel&)>& insert) {
    QModelIndex parent = index(type, 0);
    if(row < 0 || row > rowCount(parent)) {
        throw std::invalid_argument("Invalid row for insertion");
    }

    beginInsertRows(parent, row, row);
    modifyStructure("add " + typeName(type), insert);
    endInsertRows();
}

// Removing an item can make the bow invalid, for example if it is the last layer or a material that is still used
void TreeModel::removeItem(ItemType type, int row, const QString& undoText, MergeKey merge) {
    QModelIndex parent = index(type, 0);
    if(!hasIndex(row, 0, parent)) {
        throw std::invalid_argument("Invalid row for removal");
    }

    beginRemoveRows(parent, row, row);
    modifyStructure(undoText, [&](BowModel& bow) {
        withItems(bow, type, [&](auto& items) { items.erase(items.begin() + row); });
    }, merge);
    endRemoveRows();
}

// Moves an item by one row, i.e. swaps it with its neighbour
void TreeModel::moveItem(ItemType type, int row, int offset, const QString& undoText, MergeKey merge) {
    QModelIndex parent = index(type, 0);
    int target = row + offset;
    if(std::abs(offset) != 1 || !hasIndex(row, 0, parent) || !hasIndex(target, 0, parent)) {
        throw std::invalid_argument("Invalid row or offset for moving");
    }

    // Qt expects the row in front of which the item is placed, which is one further when moving down
    beginMoveRows(parent, row, row, parent, (offset > 0) ? target + 1 : target);
    modifyStructure(undoText, [&](BowModel& bow) {
        withItems(bow, type, [&](auto& items) { std::swap(items[row], items[target]); });
    }, merge);
    endMoveRows();
}

QModelIndex TreeModel::index(int row, int column, const QModelIndex& parent) const {
    if(!hasIndex(row, column, parent)) {
        return QModelIndex();
    }

    // The type of a child item is the row of its parent
    return createIndex(row, column, parent.isValid() ? parent.row() : ItemType::TOPLEVEL);
}

QModelIndex TreeModel::parent(const QModelIndex& index) const {
    if(!index.isValid() || itemType(index) == ItemType::TOPLEVEL) {
        return QModelIndex();
    }

    // The type of a child item is the row of its parent
    return createIndex(itemType(index), 0, ItemType::TOPLEVEL);
}

int TreeModel::rowCount(const QModelIndex& parent) const {
    // No rows if there is no bow
    if(!document->hasBow()) {
        return 0;
    }

    // An invalid parent is the root of the tree
    if(!parent.isValid()) {
        return TopLevelItem::COUNT;
    }

    // Only some of the top level items have children
    if(itemType(parent) == ItemType::TOPLEVEL) {
        switch(parent.row()) {
            case TopLevelItem::MATERIALS:
            case TopLevelItem::LAYERS:
            case TopLevelItem::PROFILE:
                return withItems(bow(), static_cast<ItemType>(parent.row()), [](auto& items) { return static_cast<int>(items.size()); });
        }
    }

    return 0;
}

int TreeModel::columnCount(const QModelIndex& parent) const {
    return 1;
}

Qt::ItemFlags TreeModel::flags(const QModelIndex& index) const {
    Qt::ItemFlags flags = QAbstractItemModel::flags(index);

    // Materials and layers can be renamed
    if(itemType(index) == ItemType::MATERIAL || itemType(index) == ItemType::LAYER) {
        flags |= Qt::ItemIsEditable;
    }

    return flags;
}

QVariant TreeModel::data(const QModelIndex& index, int role) const {
    if(!index.isValid() || !document->hasBow()) {
        return QVariant();
    }

    ItemType type = itemType(index);
    int row = index.row();

    if(role == IdRole) {
        return (type == ItemType::TOPLEVEL)
            ? QVariant(row)
            : withItems(bow(), type, [&](auto& items) { return QVariant::fromValue(itemId(items[row])); });
    }

    ItemInfo info = (type == ItemType::TOPLEVEL)
        ? topLevelInfo(row)
        : withItems(bow(), type, [&](auto& items) { return itemInfo(items[row]); });

    switch(role) {
        case Qt::DisplayRole:    return (type == ItemType::SEGMENT) ? QString::number(row) + ": " + info.name : info.name;
        case Qt::EditRole:       return (flags(index) & Qt::ItemIsEditable) ? info.name : QVariant();
        case Qt::ToolTipRole:    return info.tooltip;
        case Qt::DecorationRole: return QIcon(info.icon);
        default:                 return QVariant();
    }
}

// Renames a material or layer
bool TreeModel::setData(const QModelIndex& index, const QVariant& value, int role) {
    if(role != Qt::EditRole) {
        return false;
    }

    std::string name = value.toString().toStdString();
    int row = index.row();

    if(itemType(index) == ItemType::MATERIAL && bow().isValidMaterialName(name)) {
        // Also change the name in the layers that use the material
        modifyStructure("rename material", [&](BowModel& bow) {
            Material& material = bow.section.materials[row];
            for(Layer& layer: bow.section.layers) {
                if(layer.material == material.name) {
                    layer.material = name;
                }
            }
            material.name = name;
        });
    }
    else if(itemType(index) == ItemType::LAYER && bow().isValidLayerName(name)) {
        modifyStructure("rename layer", [&](BowModel& bow) {
            bow.section.layers[row].name = name;
        });
    }
    else {
        return false;
    }

    emit dataChanged(index, index);
    return true;
}
