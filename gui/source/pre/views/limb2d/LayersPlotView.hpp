#pragma once
#include "pre/widgets/PlotWidget.hpp"

class Document;

// Shows the arrangement of all layers along the limb, including their alignment with the profile curve
class LayersPlotView: public PlotWidget {
public:
    LayersPlotView(Document* document);

private:
    Document* document;
    QAction* action_draw_to_scale;

    void updatePlot();
};
