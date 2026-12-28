#pragma once

// Hidden from Qt's moc, because the one from Qt 6.4 (Linux build) fails if this is the first standard header it reads
#ifndef Q_MOC_RUN
#include <compare>
#endif

// Identifies an object of the bow data while the application is running, even if the object is renamed or moved.
// Every newly created object gets its own id while copies keep it, so that an object can be found again in other states
// of the bow, e.g. after undo/redo. The ids are not saved to files.
class ObjectId {
public:
    ObjectId(): value(nextValue++) {}
    auto operator<=>(const ObjectId&) const = default;

private:
    int value;
    inline static int nextValue = 0;
};
