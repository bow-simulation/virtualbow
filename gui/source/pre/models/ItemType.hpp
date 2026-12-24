#pragma once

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
