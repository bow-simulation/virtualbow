#pragma once
#include <QDockWidget>
#include <QPersistentModelIndex>
#include <QHash>

class QLabel;
class Document;
class ProfilePlotView;
class WidthPlotView;
class HeightPlotView;
class Selection;

class PlotDock: public QDockWidget {
public:
    PlotDock(Document* document, Selection* selection);

private:
    Document* document;
    QLabel* placeholder;

    // The plots are created when they are first needed and then kept, so that they don't lose their settings (zoom, visible nodes, etc.)
    // The profile and the width have a single plot, no matter which item it is shown for. The layers have one plot each, which is
    // found by a persistent index that follows the layer when it is moved (not in a QMap, because moving changes the order of the indexes).
    ProfilePlotView* profilePlot;
    WidthPlotView* widthPlot;
    QHash<QPersistentModelIndex, HeightPlotView*> layerPlots;

    void showPlot(QWidget* plot);
    void showPlaceholder();
    void showProfilePlot();
    void showWidthPlot();
    void showLayerPlot(QPersistentModelIndex index);

    void removePlots();
};
