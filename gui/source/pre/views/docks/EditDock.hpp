#pragma once
#include <QDockWidget>

class Document;
class QItemSelectionModel;

class EditDock: public QDockWidget {
public:
    EditDock(Document* document, QItemSelectionModel* selectionModel);

private:
    Document* document;
    QItemSelectionModel* selectionModel;
    QWidget* placeholder;

    void updateEditor();
    QWidget* createEditor();
    void showEditor(QWidget* editor);
};
