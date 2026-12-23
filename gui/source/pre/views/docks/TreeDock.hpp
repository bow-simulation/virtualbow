#pragma once
#include <QDockWidget>
#include <QTreeWidgetItem>

class Document;
class TreeModel;
class QTreeView;
class QToolButton;
class QAction;
class QMenu;
class QItemSelectionModel;

class TreeDock: public QDockWidget {
public:
    TreeDock(Document* document);

    // Selection of the tree items. Other views can follow it to show what belongs to the selected items.
    QItemSelectionModel* selectionModel() const;

private:
    TreeModel* model;
    QTreeView* tree;

    QToolButton* buttonAdd;
    QAction* actionRemove;
    QAction* actionMoveUp;
    QAction* actionMoveDown;
    QAction* actionRename;

    QMenu* menuAddMaterial;
    QMenu* menuAddLayer;
    QMenu* menuAddSegment;

    QMenu* createMaterialMenu();
    QMenu* createLayerMenu();
    QMenu* createSegmentMenu();

    int insertionRow() const;
    void updateActions();
};
