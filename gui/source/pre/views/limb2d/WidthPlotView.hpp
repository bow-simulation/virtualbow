#pragma once
#include "pre/widgets/PlotWidget.hpp"

class Document;
class QCPGraph;

class WidthPlotView: public PlotWidget {
public:
    WidthPlotView(Document* document);

private:
    Document* document;
    QCPGraph* graphLine;
    QCPGraph* graphPoints;
    QCPGraph* graphSelected;

    void updatePlot();
    void setNodesVisible(bool visible);
};
