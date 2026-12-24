#include "Document.hpp"
#include "solver/API.hpp"
#include <QUndoStack>
#include <QTimer>
#include <utility>

// Delay time before recomputing the bow's geometry after changes to the model were made
// This avoids frequent recomputations when many changes happen quickly (e.g. when scrolling in a spinbox)
const int GEOMETRY_UPDATE_DELAY_MS = 100;

Document::Document():
    path(""),
    converted(false),
    bow(std::nullopt),
    geometryOutdated(false),
    undoStack(new QUndoStack(this)),
    geometryTimer(new QTimer(this))
{
    // Unsaved work is equivalent to the undo stack not being clean (= state different from what's on disk)
    QObject::connect(undoStack, &QUndoStack::cleanChanged, this, [this](bool clean) {
        emit hasUnsavedWorkChanged(!clean);
    });

    // Timer for recomputation of the bow geometry
    geometryTimer->setSingleShot(true);
    geometryTimer->setInterval(GEOMETRY_UPDATE_DELAY_MS);

    // When the bow data changes, start the timer if not already running
    QObject::connect(this, &Document::bowChanged, this, [this]{
        if(!geometryTimer->isActive()) {
            geometryTimer->start();
        }
    });

    // When the timer is completed, recompute the bow geometry and emit change signal when done
    QObject::connect(geometryTimer, &QTimer::timeout, this, &Document::updateBowGeometry);
}

const QString& Document::currentFile() const {
    return path;
}

bool Document::hasCurrentFile() const {
    return !path.isEmpty();
}

bool Document::hasUnsavedWork() const {
    return !undoStack->isClean();
}

bool Document::hasBow() const {
    return bow.has_value();
}

const BowModel& Document::getBow() const {
    return *bow;
}

bool Document::hasGeometry() const {
    return geometry.has_value();
}

const LimbInfo& Document::getGeometry() const {
    return *geometry;
}

bool Document::isGeometryOutdated() const {
    return geometryOutdated;
}

bool Document::hasError() const {
    return error.has_value();
}

const QString& Document::getError() const {
    return *error;
}

void Document::modify(const QString& undoText, const std::function<void(BowModel&)>& change, MergeKey merge) {
    // Cannot modify the document if there is no bow present
    if(!bow.has_value()) {
        return;
    }

    // Make a copy and run the lambda on it
    BowModel modified = *bow;
    change(modified);

    // If there was an actual modification, push the new bow onto the undo stack.
    // This calls the command's redo() implementation, which in turn sets the document's bow to the modified one.
    if(modified != *bow) {
        undoStack->push(new SnapshotCommand(this, undoText, *bow, modified, merge));
    }
}

QUndoStack* Document::getUndoStack() {
    return undoStack;
}

void Document::setBow(const BowModel& state) {
    std::optional<BowModel> previous = std::exchange(bow, state);
    geometryOutdated = true;

    emit bowChanged(previous);
}

void Document::newFile() {
    // Create a default bow, which is not linked to any file yet
    std::optional<BowModel> previous = std::exchange(this->bow, BowModel::example());
    this->geometryOutdated = true;
    this->path = "";
    this->converted = false;
    this->undoStack->clear();    // New data starts without history and without unsaved work

    emit currentFileChanged(path);
    emit hasBowChanged(true);
    emit opened();
    emit bowChanged(previous);

    updateBowGeometry();
}

void Document::loadFile(const QString& path) {
    // Load bow data from file, which becomes the current path.
    // Loading throws on failure, leaving the current state untouched.
    bool converted = false;
    BowModel loaded = load_model(path.toStdString(), converted);

    std::optional<BowModel> previous = std::exchange(this->bow, std::move(loaded));
    this->geometryOutdated = true;
    this->path = path;
    this->converted = converted;
    this->undoStack->clear();    // Loaded data starts without history and without unsaved work

    emit currentFileChanged(path);
    emit hasBowChanged(true);
    emit opened();
    emit bowChanged(previous);

    updateBowGeometry();
}

void Document::saveFile(const QString& path) {
    // If bow data is available, save it to the file, which becomes the current path.
    if(bow.has_value()) {
        save_model(bow.value(), path.toStdString(), this->converted);    // If the model data was converted from an older format, create a backup file when saving
        this->path = path;
        this->converted = false;
        this->undoStack->setClean();    // The current state is now the saved one

        emit currentFileChanged(path);
    }
}

void Document::updateBowGeometry() {
    geometryTimer->stop();    // In case this was called directly while a delayed update was pending

    if(bow.has_value()) {
        try {
            geometry = compute_geometry(*bow);
            error = std::nullopt;
        }
        catch(const std::exception& e) {
            geometry = std::nullopt;
            error = QString(e.what());
        }
    }
    else {
        geometry = std::nullopt;
        error = std::nullopt;
    }

    geometryOutdated = false;
    emit geometryChanged();
}
