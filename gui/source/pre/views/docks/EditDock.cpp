#include "EditDock.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/TreeModel.hpp"
#include "pre/views/CommentsView.hpp"
#include "pre/views/SettingsView.hpp"
#include "pre/views/HandleView.hpp"
#include "pre/views/DrawView.hpp"
#include "pre/views/MaterialView.hpp"
#include "pre/views/LayerView.hpp"
#include "pre/views/WidthView.hpp"
#include "pre/views/StringView.hpp"
#include "pre/views/MassesView.hpp"
#include "pre/views/DampingView.hpp"
#include "pre/views/LineView.hpp"
#include "pre/views/ArcView.hpp"
#include "pre/views/SpiralView.hpp"
#include "pre/views/SplineView.hpp"
#include "pre/widgets/ScrollArea.hpp"
#include <QItemSelectionModel>
#include <QTableView>

EditDock::EditDock(Document* document, QItemSelectionModel* selectionModel):
    document(document),
    selectionModel(selectionModel),
    placeholder(new QTableView())    // Show an empty table view by default
{
    setObjectName("EditDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    setFeatures(QDockWidget::NoDockWidgetFeatures);
    setWindowTitle("Properties");

    // Show the editor for the selected item of the model tree.
    // The editors update themselves on changes of the bow data, so they only need to be replaced when the selection changes
    // or when items are moved: The selection follows a moved item without a signal, but the editors refer to their item by row.
    QObject::connect(selectionModel, &QItemSelectionModel::selectionChanged, this, &EditDock::updateEditor);
    QObject::connect(selectionModel->model(), &QAbstractItemModel::rowsMoved, this, &EditDock::updateEditor);
    showEditor(nullptr);
}

void EditDock::updateEditor() {
    showEditor(createEditor());
}

QWidget* EditDock::createEditor() {
    QModelIndexList selection = selectionModel->selectedIndexes();
    if(selection.size() != 1 || !document->hasBow()) {
        return nullptr;
    }

    QModelIndex index = selection.first();
    int row = index.row();

    switch(index.internalId()) {
        case ItemType::TOPLEVEL:
            switch(row) {
                case TopLevelItem::COMMENTS: return new CommentsView(document);
                case TopLevelItem::SETTINGS: return new SettingsView(document);
                case TopLevelItem::HANDLE: return new HandleView(document);
                case TopLevelItem::DRAW: return new DrawView(document);
                case TopLevelItem::WIDTH: return new WidthView(document);
                case TopLevelItem::STRING: return new StringView(document);
                case TopLevelItem::MASSES: return new MassesView(document);
                case TopLevelItem::DAMPING: return new DampingView(document);
                default: return nullptr;
            }

        case ItemType::MATERIAL:
            return new MaterialView(document, row);

        case ItemType::LAYER:
            return new LayerView(document, row);

        case ItemType::SEGMENT: {
            const ProfileSegment& segment = document->getBow().profile.segments[row];
            if(std::holds_alternative<Line>(segment)) {
                return new LineView(document, row);
            }
            if(std::holds_alternative<Arc>(segment)) {
                return new ArcView(document, row);
            }
            if(std::holds_alternative<Spiral>(segment)) {
                return new SpiralView(document, row);
            }
            if(std::holds_alternative<Spline>(segment)) {
                return new SplineView(document, row);
            }
            return nullptr;
        }

        default:
            return nullptr;
    }
}

void EditDock::showEditor(QWidget* editor) {
    // Replacing the dock's widget doesn't delete the previous one, so that is done here (except for the placeholder).
    QWidget* previous = widget();
    setWidget((editor != nullptr) ? scrollArea(editor) : placeholder);

    if(previous != nullptr && previous != placeholder) {
        previous->deleteLater();
    }
}
