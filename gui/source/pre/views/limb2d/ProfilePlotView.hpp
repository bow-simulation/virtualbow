#pragma once
#include "pre/widgets/PlotWidget.hpp"

class Document;
class Selection;

class ProfilePlotView: public PlotWidget
{
public:
    ProfilePlotView(Document* document, Selection* selection);

private:
    Document* document;
    Selection* selection;

    QAction* action_show_curvature;
    QAction* action_show_nodes;

    QCPCurve* curveLine;
    QCPCurve* curveLineSelected;
    QCPCurve* curveNodes;
    QCPCurve* curveNodesSelected;
    QCPCurve* curvatureOutline;

    void updatePlot();
    void updateSelection();
    void updateVisibility();

    void setCurvatureVisible(bool visible);
    void setNodesVisible(bool visible);
};
