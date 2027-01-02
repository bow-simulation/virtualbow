#pragma once
#include "pre/widgets/PlotWidget.hpp"
#include "solver/ObjectId.hpp"

class Document;
class QCPGraph;

class HeightPlotView: public PlotWidget {
public:
    HeightPlotView(Document* document, ObjectId layerId);

private:
    Document* document;
    ObjectId layerId;

    QCPGraph* graphLine;
    QCPGraph* graphPoints;
    QCPGraph* graphSelected;

    QAction* action_draw_to_scale;

    void updatePlot();
    void setNodesVisible(bool visible);
};
