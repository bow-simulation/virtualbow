#include "SnapshotCommand.hpp"
#include "Document.hpp"

// Qt id of snapshot commands that can be merged. Qt only passes commands with the same id to mergeWith(), so no other
// command class may use this id. Whether two snapshot commands are actually merged is decided by their merge keys.
const int SNAPSHOT_COMMAND_ID = 1;

quint64 MergeKey::newGroup() {
    static quint64 next = 0;
    return ++next;
}

SnapshotCommand::SnapshotCommand(Document* document, const QString& undoText, const BowModel& before, const BowModel& after, MergeKey merge):
    QUndoCommand(undoText),
    document(document),
    before(before),
    after(after),
    merge(merge),
    time(std::chrono::steady_clock::now())
{

}

void SnapshotCommand::undo() {
    document->setBow(before);
}

void SnapshotCommand::redo() {
    document->setBow(after);
}

// From Qt docs: A command ID is used in command compression. It must be an integer unique to this
// command's class, or -1 if the command doesn't support compression.
int SnapshotCommand::id() const {
    return (merge.group != 0) ? SNAPSHOT_COMMAND_ID : -1;
}

bool SnapshotCommand::mergeWith(const QUndoCommand* other) {
    auto next = static_cast<const SnapshotCommand*>(other);    // Safe, since only snapshot commands use this id

    // Don't merge if the merge keys belong to different groups
    if(next->merge.group != merge.group) {
        return false;
    }

    // Don't merge if too much time has elapsed since the first command
    if(merge.windowMs > 0 && next->time - time > std::chrono::milliseconds(merge.windowMs)) {
        return false;
    }

    // Actual merge: Take over the data from the other command
    after = next->after;
    time = next->time;
    setObsolete(after == before);    // Merged modifications that cancel each other out leave no undo step behind

    return true;
}
