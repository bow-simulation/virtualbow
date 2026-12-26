#pragma once
#include "solver/BowModel.hpp"
#include <stdexcept>
#include <variant>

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

// Types of items in the model tree, exposed via the id's of the model indices.
// The type of a child item is also the row of the top-level item that it belongs to.
enum ItemType {
    MATERIAL = TopLevelItem::MATERIALS,    // Single material item under "Materials"
    LAYER = TopLevelItem::LAYERS,          // Single layer item under "Layers"
    SEGMENT = TopLevelItem::PROFILE,       // Single profile segment under "Profile"
    TOPLEVEL = TopLevelItem::COUNT         // Top level items, which can have other item types as children
};

// Calls the function with the list of the bow data that contains the items of the given type.
// This way, everything that works the same for all types only has to be implemented once.
template<typename Bow, typename Function>
auto withItems(Bow& bow, ItemType type, Function function) {
    switch(type) {
        case ItemType::MATERIAL: return function(bow.section.materials);
        case ItemType::LAYER:    return function(bow.section.layers);
        case ItemType::SEGMENT:  return function(bow.profile.segments);
        default: throw std::invalid_argument("Not a child item type");
    }
}

// Id of a child item
inline ObjectId itemId(const ProfileSegment& segment) {
    return std::visit([](const auto& segment) { return segment.id; }, segment);
}

inline ObjectId itemId(const Material& material) {
    return material.id;
}

inline ObjectId itemId(const Layer& layer) {
    return layer.id;
}
