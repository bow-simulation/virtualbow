#pragma once
#include "pre/widgets/PlotWidget.hpp"

class Document;

class ProfilePlotView: public PlotWidget
{
public:
    ProfilePlotView(Document* document);
    /*
    void setData(const Profile& data);
    void setSelection(const QList<int>& indices);
    */

private:
    Document* document;

    QAction* action_show_curvature;
    QAction* action_show_nodes;

    QCPCurve* curveLine;
    QCPCurve* curveNodes;
    QCPCurve* curvatureOutline;

    void updatePlot();
    void updateSelection();
    void updateVisibility();

    void setCurvatureVisible(bool visible);
    void setNodesVisible(bool visible);
};
