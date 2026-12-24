#pragma once
#include "pre/models/SnapshotCommand.hpp"
#include "solver/BowModel.hpp"
#include "solver/BowResult.hpp"
#include <QObject>
#include <QTimer>
#include <functional>
#include <optional>

// The document that is being edited, i.e. the bow model and everything related to it
//
// Owns the bow data and is the only place where it is modified: Every change goes through modify() and becomes an
// undoable command on the undo stack. Views read the data with getBow() and update themselves on bowChanged(),
// editors usually through the bindings in Bindings.hpp.
// Also manages loading/saving files and keeps track of unsaved changes (via the clean state of the undo stack).

class QUndoStack;

class Document: public QObject {
    Q_OBJECT

public:
    Document();

    // Current state

    const QString& currentFile() const;    // Currently loaded file path or empty, if no file is currently loaded
    bool hasCurrentFile() const;           // Whether the bow model is associated with a file
    bool hasUnsavedWork() const;           // Whether model content has been modified without saving
    bool hasBow() const;                   // Whether bow model data is currently present (does not have to be backed by a file)
    const BowModel& getBow() const;

    bool hasGeometry() const;
    const LimbInfo& getGeometry() const;
    bool isGeometryOutdated() const;       // Whether the bow has changed since the geometry was computed. If so, geometryChanged() will follow.

    bool hasError() const;
    const QString& getError() const;

    // Modification and undo/redo

    // Modifies the bow data by applying the given function to a copy of it. If the result differs from the current data,
    // it becomes the current data and is pushed onto the undo stack. The undo/redo actions show it as undoText (e.g. "Undo change density").
    void modify(const QString& undoText, const std::function<void(BowModel&)>& change, MergeKey merge = {});

    QUndoStack* getUndoStack();

    // File actions

    void newFile();                        // Creates a new default model that isn't connected to a file yet
    void loadFile(const QString& path);    // Loads a bow model from a file path
    void saveFile(const QString& path);    // Saves the bow model to a file path

signals:
    void currentFileChanged(const QString&);    // Emitted when the loaded file has changed
    void hasBowChanged(bool);                   // Emitted when the property hasBow() has changed
    void hasUnsavedWorkChanged(bool);           // Emitted when the property hasUnsavedWork() has changed

    void opened();                              // Emitted when another document was opened (a new one or a loaded file), before bowChanged()

    // Emitted after any change of the bow data, including undo/redo and new/loaded files. The new state is available from getBow().
    // The previous state is empty if there was no bow before. It is only valid during the signal and can be ignored by views that just show the current state.
    void bowChanged(const std::optional<BowModel>& previous);

    void geometryChanged();                     // Emitted when the model geometry has been recomputed due to modifications

private:
    friend class SnapshotCommand;

    // Top level state
    QString path;                               // Path of the currently loaded file (or empty if no file is loaded)
    bool converted;                             // Whether the loaded file had to be converted to the current model format

    std::optional<BowModel> bow;                // Bow data, which might not be present
    std::optional<LimbInfo> geometry;           // Geometry of the bow, which might not be present
    bool geometryOutdated;                      // Whether the bow data has changed since the geometry was computed
    std::optional<QString> error;               // Possible error string from computing the geometry

    QUndoStack* undoStack;                      // Modifications of the bow data, clean state marks the saved state
    QTimer* geometryTimer;                      // Delays recomputation of the geometry after modifications

    void setBow(const BowModel& state);         // Replaces the bow data with the given state. Called by the undo commands.
    void updateBowGeometry();                   // Recomputes the bow's geometry and emits geometryChanged when finished
};
