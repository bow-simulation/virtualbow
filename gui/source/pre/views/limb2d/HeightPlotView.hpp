#pragma once
#include "pre/widgets/PlotWidget.hpp"

class Document;
class QCPGraph;

class HeightPlotView: public PlotWidget {
public:
    HeightPlotView(Document* document, QPersistentModelIndex index);

private:
    Document* document;
    QPersistentModelIndex index;

    QCPGraph* graphLine;
    QCPGraph* graphPoints;
    QCPGraph* graphSelected;

    void updatePlot();
    void setNodesVisible(bool visible);
};
