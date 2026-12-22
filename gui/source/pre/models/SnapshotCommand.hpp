#pragma once
#include "solver/BowModel.hpp"
#include <QUndoCommand>
#include <chrono>

class Document;

// Consecutive modifications of the same group are combined into a single undo step (e.g. while scrolling
// a spin box), as long as they follow each other within the given time window.
struct MergeKey {
    quint64 group = 0;      // Zero: No group, never merged
    int windowMs = 1000;    // Maximum time between merged modifications. Zero: No limit.

    static quint64 newGroup();    // Returns a new, unique group
};

// Undo command that switches the bow data of a document between the states before and after a modification.
// Storing complete copies is cheap compared to recomputing the geometry and makes every modification undoable,
// no matter how many parts of the bow data it touches.
// Consecutive commands are merged into a single one if their merge keys allow it.
class SnapshotCommand: public QUndoCommand {
public:
    SnapshotCommand(Document* document, const QString& undoText, const BowModel& before, const BowModel& after, MergeKey merge);

    void undo() override;
    void redo() override;

    int id() const override;
    bool mergeWith(const QUndoCommand* other) override;

private:
    Document* document;
    BowModel before;
    BowModel after;
    MergeKey merge;
    std::chrono::steady_clock::time_point time;    // Time of the last merged modification
};
