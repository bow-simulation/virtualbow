#include "TreeDock.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/TreeModel.hpp"
#include <QTreeWidget>
#include <QTreeWidgetItem>
#include <QToolButton>
#include <QAction>
#include <QVBoxLayout>
#include <QHBoxLayout>
#include <QMenu>
#include <QLabel>
#include <QScrollBar>
#include <QStringListModel>

#include <QDebug>

TreeDock::TreeDock(Document* document)
    : model(new TreeModel(document, this)),
      tree(new QTreeView()),
      menuAddMaterial(createMaterialMenu()),
      menuAddLayer(createLayerMenu()),
      menuAddSegment(createSegmentMenu())
{
    this->setObjectName("TreeDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    this->setFeatures(QDockWidget::NoDockWidgetFeatures);
    this->setWindowTitle("Model");
    this->setWidget(tree);

    tree->setModel(model);    // Also creates the selection model of the tree view
    auto selectionModel = tree->selectionModel();

    // Actions that can be triggered by the tool buttons, shortcuts or context menus

    actionRemove = new QAction(QIcon(":/icons/list-remove.svg"), "Delete", tree);
    actionRemove->setShortcut(QKeySequence::Delete);
    actionRemove->setShortcutContext(Qt::WidgetShortcut);
    QObject::connect(actionRemove, &QAction::triggered, this, [=, this] {
        QModelIndexList selection = selectionModel->selectedIndexes();
        model->removeIndexes(selection);
    });

    actionMoveUp = new QAction(QIcon(":/icons/list-move-up.svg"), "Move up", tree);
    QObject::connect(actionMoveUp, &QAction::triggered, this, [=, this] {
        QModelIndexList selection = selectionModel->selectedIndexes();
        model->moveIndexesUp(selection);
    });

    actionMoveDown = new QAction(QIcon(":/icons/list-move-down.svg"), "Move down", tree);
    QObject::connect(actionMoveDown, &QAction::triggered, this, [=, this] {
        QModelIndexList selection = selectionModel->selectedIndexes();
        model->moveIndexesDown(selection);
    });

    actionRename = new QAction("Rename...", tree);
    QObject::connect(actionRename, &QAction::triggered, this, [=, this] {
        QModelIndex index = tree->currentIndex();
        if(index.isValid()) {
            tree->edit(index);
        }
    });

    buttonAdd = new QToolButton();
    buttonAdd->setIcon(QIcon(":/icons/list-add.svg"));
    buttonAdd->setPopupMode(QToolButton::InstantPopup);

    auto buttonRemove = new QToolButton();
    buttonRemove->setDefaultAction(actionRemove);

    auto buttonUp = new QToolButton();
    buttonUp->setDefaultAction(actionMoveUp);

    auto buttonDown = new QToolButton();
    buttonDown->setDefaultAction(actionMoveDown);

    auto hbox = new QHBoxLayout();
    hbox->setAlignment(Qt::AlignTop);
    hbox->setContentsMargins(2, 2, 2, 2);
    hbox->setSpacing(2);
    hbox->addStretch();
    hbox->addWidget(buttonAdd);
    hbox->addWidget(buttonRemove);
    hbox->addWidget(buttonUp);
    hbox->addWidget(buttonDown);

    tree->setSelectionMode(QAbstractItemView::ExtendedSelection);
    tree->setContextMenuPolicy(Qt::ActionsContextMenu);
    tree->setLayout(hbox);
    tree->setHeaderHidden(true);

    // Update the button states if either the model data/layout or the item selection changed
    QObject::connect(model, &TreeModel::contentModified, this, &TreeDock::updateActions);
    QObject::connect(selectionModel, &QItemSelectionModel::selectionChanged, this, &TreeDock::updateActions);

    // Keep the expanded top level items and the selection when the model is reset, e.g. by undo/redo of structural changes.
    // The selection is cleared before the reset, closing any editors of items that might no longer exist, since the reset itself
    // would clear it without a selection changed signal. Afterwards it is restored for the items that still exist.
    // These handlers are connected after setModel(), so the restoring happens after the tree view has reset itself.
    auto expanded = std::make_shared<QList<int>>();
    auto selected = std::make_shared<QList<std::pair<int, int>>>();    // Rows of the parent (-1 for top level items) and the item
    QObject::connect(model, &QAbstractItemModel::modelAboutToBeReset, this, [=, this] {
        expanded->clear();
        for(int row = 0; row < model->rowCount(); ++row) {
            if(tree->isExpanded(model->index(row, 0))) {
                expanded->append(row);
            }
        }

        selected->clear();
        for(const QModelIndex& index: selectionModel->selectedIndexes()) {
            selected->append({index.parent().row(), index.row()});
        }
        selectionModel->clearSelection();
    });
    QObject::connect(model, &QAbstractItemModel::modelReset, this, [=, this] {
        for(int row: *expanded) {
            tree->expand(model->index(row, 0));
        }

        QItemSelection selection;
        for(auto [parentRow, row]: *selected) {
            QModelIndex parent = (parentRow >= 0) ? model->index(parentRow, 0) : QModelIndex();
            if(model->hasIndex(row, 0, parent)) {
                QModelIndex index = model->index(row, 0, parent);
                selection.select(index, index);
            }
        }

        if(!selection.isEmpty()) {
            selectionModel->setCurrentIndex(selection.indexes().first(), QItemSelectionModel::NoUpdate);
            selectionModel->select(selection, QItemSelectionModel::Select);
        }
    });

    // A newly opened document starts without selected items
    QObject::connect(document, &Document::opened, selectionModel, &QItemSelectionModel::clearSelection);

    updateActions();
}

QItemSelectionModel* TreeDock::selectionModel() const {
    return tree->selectionModel();
}

QMenu* TreeDock::createMaterialMenu() {
    auto menu = new QMenu();
    menu->addAction(QIcon(":/icons/model-material.svg"), "New Material", this, [=, this]{
        QModelIndex index = tree->selectionModel()->currentIndex();
        if(index.internalId() == ItemType::TOPLEVEL) {
            model->appendMaterial();    // If the top level item is selected, add the new material at the end
        }
        else {
            model->insertMaterial(index.row() + 1);    // If a material is selected, insert the new material below
        }
    });

    return menu;
}

QMenu* TreeDock::createLayerMenu() {
    auto menu = new QMenu();
    menu->addAction(QIcon(":/icons/model-layer.svg"), "New Layer", this, [=, this]{
        QModelIndex index = tree->selectionModel()->currentIndex();
        if(index.internalId() == ItemType::TOPLEVEL) {
            model->appendLayer();    // If the top level item is selected, add the new layer at the end
        }
        else {
            model->insertLayer(index.row() + 1);    // If a layer is selected, insert the new layer below
        }
    });

    return menu;
}

QMenu* TreeDock::createSegmentMenu() {
    auto add_segment_of_type = [=, this](SegmentType type) {
        QModelIndex index = tree->selectionModel()->currentIndex();
        if(index.internalId() == ItemType::TOPLEVEL) {
            model->appendSegment(type);    // If the top level item is selected, add the new segment at the end
        }
        else {
            model->insertSegment(index.row() + 1, type);    // If a layer is selected, insert the new segment below
        }
    };

    auto menu = new QMenu();
    menu->addAction(QIcon(":/icons/segment-line.svg"), "New Line", this, [=]{ add_segment_of_type(SegmentType::Line); });
    menu->addAction(QIcon(":/icons/segment-arc.svg"), "New Arc", this, [=]{ add_segment_of_type(SegmentType::Arc); });
    menu->addAction(QIcon(":/icons/segment-spiral.svg"), "New Spiral", this, [=]{ add_segment_of_type(SegmentType::Spiral); });
    menu->addAction(QIcon(":/icons/segment-spline.svg"), "New Spline", this, [=]{ add_segment_of_type(SegmentType::Spline); });
    return menu;
}

// Sets the enabled/disabled state of the buttons as well as the drop down menu of the add button according to
// what can be done with the selected tree items
void TreeDock::updateActions() {
    QModelIndexList selection = tree->selectionModel()->selectedIndexes();

    // Remove all existing actions from the tree view
    for(auto action: tree->actions()) {
        tree->removeAction(action);
    }

    // If adding something is possible, the add button gets assigned the respective menu with the selection of things to add
    // and the tree view gets assigned the same menu actions in order to show them in its context menu in a flattened way.
    if(model->canInsertMaterial(selection)) {
        tree->addActions(menuAddMaterial->actions());
        buttonAdd->setMenu(menuAddMaterial);
        buttonAdd->setEnabled(true);
    }
    else if(model->canInsertLayer(selection)) {
        tree->addActions(menuAddLayer->actions());
        buttonAdd->setMenu(menuAddLayer);
        buttonAdd->setEnabled(true);
    }
    else if(model->canInsertSegment(selection)) {
        tree->addActions(menuAddSegment->actions());
        buttonAdd->setMenu(menuAddSegment);
        buttonAdd->setEnabled(true);
    }
    else {
        buttonAdd->setMenu(nullptr);
        buttonAdd->setEnabled(false);
    }

    // Other actions just get enabled/disbled based on the selection, which also affects all associated buttons and menu items
    actionMoveUp->setEnabled(model->canMoveIndexesUp(selection));
    actionMoveDown->setEnabled(model->canMoveIndexesDown(selection));
    actionRename->setEnabled(selection.size() == 1 && (selection[0].flags() & Qt::ItemIsEditable));
    actionRemove->setEnabled(model->canRemoveIndexes(selection));

    // Add back standard actions of the tree view

    auto sep1 = new QAction(tree);
    sep1->setSeparator(true);

    auto sep2 = new QAction(tree);
    sep2->setSeparator(true);

    tree->addAction(sep1);
    tree->addAction(actionMoveUp);
    tree->addAction(actionMoveDown);
    tree->addAction(actionRename);
    tree->addAction(sep2);
    tree->addAction(actionRemove);
}
