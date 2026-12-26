#pragma once
#include <QDockWidget>
#include <QTreeWidgetItem>

class Document;
class Selection;
class TreeModel;
class QTreeView;
class QToolButton;
class QAction;
class QMenu;

class TreeDock: public QDockWidget {
public:
    TreeDock(Document* document, Selection* selection);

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
