#include "HeightPlotView.hpp"
#include "Colors.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/utils/ColorConversion.hpp"
#include <algorithm>

HeightPlotView::HeightPlotView(Document* document, ObjectId layerId):
    document(document),
    layerId(layerId)
{
    // Line
    graphLine = addGraph();
    graphLine->setName("Line");
    graphLine->setPen({OUTLINE_COLOR, 2});

    // Control points
    graphPoints = addGraph();
    graphPoints->setName("Points");
    graphPoints->setScatterStyle({QCPScatterStyle::ssSquare, OUTLINE_COLOR, 8});
    graphPoints->setLineStyle(QCPGraph::lsNone);

    // Selected points
    graphSelected = addGraph();
    graphSelected->setName("Selected");
    graphSelected->setScatterStyle({QCPScatterStyle::ssSquare, SELECTION_COLOR, SELECTION_COLOR, 8});
    graphSelected->setLineStyle(QCPGraph::lsNone);

    auto action_show_nodes = new QAction("Show nodes", this);
    action_show_nodes->setCheckable(true);
    action_show_nodes->setChecked(true);
    QObject::connect(action_show_nodes, &QAction::triggered, [&](bool checked) {
        setNodesVisible(checked);
        replot();
    });

    action_draw_to_scale = new QAction("Draw to scale", this);
    action_draw_to_scale->setCheckable(true);
    action_draw_to_scale->setChecked(false);
    QObject::connect(action_draw_to_scale, &QAction::triggered, this, &HeightPlotView::updatePlot);

    QAction* before = contextMenu()->actions().isEmpty() ? nullptr : contextMenu()->actions().front();
    contextMenu()->insertAction(before, action_show_nodes);
    contextMenu()->insertAction(before, action_draw_to_scale);
    contextMenu()->insertSeparator(before);

    // Update on unit and geometry changes
    QObject::connect(&Quantities::ratio, &Quantity::unitChanged, this, &HeightPlotView::updatePlot);
    QObject::connect(&Quantities::length, &Quantity::unitChanged, this, &HeightPlotView::updatePlot);
    QObject::connect(document, &Document::geometryChanged, this, &HeightPlotView::updatePlot);

    // Initial update
    updatePlot();
}

void HeightPlotView::updatePlot() {
    if(!document->hasBow()) {
        return;
    }

    // Find the current position of the layer and do nothing if it doesn't exist, e.g. because it was removed
    const auto& layers = document->getBow().section.layers;
    auto layer = std::ranges::find(layers, layerId, &Layer::id);
    if(layer == layers.end()) {
        return;
    }
    int iLayer = static_cast<int>(layer - layers.begin());

    // Y axis always shows the width in length units
    yAxis->setLabel("Thickness " + Quantities::length.getUnit().getLabel());

    graphLine->data()->clear();
    graphPoints->data()->clear();
    graphSelected->data()->clear();

    // Fill the area below the line with the color of the layer's material, if it exists
    const auto& materials = document->getBow().section.materials;
    auto material = std::ranges::find(materials, layer->material, &Material::name);
    if(material != materials.end()) {
        QColor color = toQColor(material->color);
        color.setAlpha(MATERIAL_OPACITY);
        graphLine->setBrush(color);
    }
    else {
        graphLine->setBrush(Qt::NoBrush);
    }

    if(document->hasGeometry()) {
        // If the geometry is valid, the x axis shows the length in length units
        xAxis->setLabel("Length " + Quantities::length.getUnit().getLabel());

        // Line
        // The geometry is recomputed with a delay after changes and might not contain a newly added layer yet.
        // The line is left out in this case, the plot is updated again when the new geometry is available.
        for(size_t i = 0; i < document->getGeometry().ratio.size(); ++i) {
            const auto& heights = document->getGeometry().heights[i];
            if(iLayer < static_cast<int>(heights.size())) {
                graphLine->addData(
                    Quantities::length.getUnit().fromBase(document->getGeometry().length[i]),
                    Quantities::length.getUnit().fromBase(heights[iLayer])
                );
            }
        }

        // Points
        double length = document->getGeometry().length.back();     // Total length for scaling of the control points
        for(auto& point: layer->height) {
            graphPoints->addData(
                Quantities::length.getUnit().fromBase(length*point[0]),
                Quantities::length.getUnit().fromBase(point[1])
            );
        }
    }
    else {
        // If the geometry is invalid, the x axis shows the length in relative units, so that the control points can still be shown
        xAxis->setLabel("Length " + Quantities::ratio.getUnit().getLabel());

        // Points
        for(auto& point: layer->height) {
            graphPoints->addData(
                Quantities::ratio.getUnit().fromBase(point[0]),
                Quantities::length.getUnit().fromBase(point[1])
            );
        }
    }

    // Drawing to scale is only possible if both axes show a length
    action_draw_to_scale->setEnabled(document->hasGeometry());
    setAspectPolicy(action_draw_to_scale->isChecked() && document->hasGeometry() ? PlotWidget::SCALE_Y : PlotWidget::NONE);

    rescaleAxes(true, true, 1.0, 1.05);
    replot();
}

void HeightPlotView::setNodesVisible(bool visible) {
    graphPoints->setVisible(visible);
    graphSelected->setVisible(visible);
}
