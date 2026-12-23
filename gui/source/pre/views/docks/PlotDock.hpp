#pragma once
#include <QDockWidget>
#include <QPersistentModelIndex>
#include <QMap>

class QLabel;
class Document;
class ProfilePlotView;
class WidthPlotView;
class HeightPlotView;
class QItemSelectionModel;

class PlotDock: public QDockWidget {
public:
    PlotDock(Document* document, QItemSelectionModel* selectionModel);

private:
    Document* document;
    QLabel* placeholder;

    // The plots are created when they are first needed and then kept, so that they don't lose their settings (zoom, visible nodes, etc.)
    // The profile and the width have a single plot, no matter which item it is shown for. The layers have one plot each.
    ProfilePlotView* profilePlot;
    WidthPlotView* widthPlot;
    QMap<QPersistentModelIndex, HeightPlotView*> layerPlots;

    void showPlaceholder();
    void showProfilePlot();
    void showWidthPlot();
    void showLayerPlot(QPersistentModelIndex index);

    void removePlots();
};
