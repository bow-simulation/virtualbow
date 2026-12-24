#pragma once
#include <QDockWidget>

class Document;
class Selection;

class EditDock: public QDockWidget {
public:
    EditDock(Document* document, Selection* selection);

private:
    Document* document;
    Selection* selection;
    QWidget* placeholder;

    void updateEditor();
    QWidget* createEditor();
    void showEditor(QWidget* editor);
};
