#pragma once
#include "solver/ObjectId.hpp"
#include <QDockWidget>
#include <QMap>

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
    Selection* selection;
    QLabel* placeholder;

    // The plots are created when they are first needed and then kept, so that they don't lose their settings (zoom, visible nodes, etc.)
    // The profile and the width have a single plot, no matter which item it is shown for. The layers have one plot each, which is found by
    // the id of the layer. The plots of removed layers are kept as well, because the layers might come back by undo/redo.
    ProfilePlotView* profilePlot;
    WidthPlotView* widthPlot;
    QMap<ObjectId, HeightPlotView*> layerPlots;

    void showPlot(QWidget* plot);
    void showPlaceholder();
    void showProfilePlot();
    void showWidthPlot();
    void showLayerPlot(ObjectId layerId);

    void removePlots();
};
