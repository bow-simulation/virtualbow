#pragma once
#include "pre/models/Selection.hpp"
#include <QItemSelectionModel>

class TreeModel;

// Selection model for a view of the TreeModel, which connects it to the common selection of all views:
// Items that are selected in the tree are also selected there and vice versa.
//
// When items are inserted, removed or moved, both follow the change on their own and nothing has to be done here.
// Must be created after the model was assigned to the view, so that the view has already reset itself when the selection is restored.
class TreeSelectionModel: public QItemSelectionModel {
public:
    TreeSelectionModel(TreeModel* model, Selection* selection, QObject* parent = nullptr);

private:
    Selection* selection;

    QList<SelectedItem> treeItems() const;    // Items that are selected in the tree
    void updateTree();                        // Selects the items of the common selection in the tree
};
