#pragma once
#include <QDockWidget>
#include <QPersistentModelIndex>
#include <QMap>
#include <functional>

class QLabel;
class Document;
class QItemSelectionModel;

class PlotDock: public QDockWidget {
public:
    PlotDock(Document* document, QItemSelectionModel* selectionModel);

    void showPlaceholder();
    void showPlot(QPersistentModelIndex index, const std::function<QWidget*()>& create);

private:
    QLabel* placeholder;
    QMap<QPersistentModelIndex, QWidget*> plots;
};
