#include "LayersPlotView.hpp"
#include "Colors.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/utils/ColorConversion.hpp"
#include <algorithm>

LayersPlotView::LayersPlotView(Document* document):
    document(document)
{
    action_draw_to_scale = new QAction("Draw to scale", this);
    action_draw_to_scale->setCheckable(true);
    action_draw_to_scale->setChecked(false);
    QObject::connect(action_draw_to_scale, &QAction::triggered, this, &LayersPlotView::updatePlot);

    QAction* before = contextMenu()->actions().isEmpty() ? nullptr : contextMenu()->actions().front();
    contextMenu()->insertAction(before, action_draw_to_scale);
    contextMenu()->insertSeparator(before);

    // Update on unit and geometry changes
    QObject::connect(&Quantities::length, &Quantity::unitChanged, this, &LayersPlotView::updatePlot);
    QObject::connect(document, &Document::geometryChanged, this, &LayersPlotView::updatePlot);

    // Initial update
    updatePlot();
}

void LayersPlotView::updatePlot() {
    // The layers and the geometry don't match while the geometry is outdated, e.g. after a layer was removed.
    // Nothing to do in this case, since the plot is updated again as soon as the new geometry is available.
    if(document->isGeometryOutdated()) {
        return;
    }

    const Unit& unit = Quantities::length.getUnit();
    xAxis->setLabel("Length " + unit.getLabel());
    yAxis->setLabel("Distance from profile " + unit.getLabel());

    setAspectPolicy(action_draw_to_scale->isChecked() ? PlotWidget::SCALE_Y : PlotWidget::NONE);
    clearGraphs();

    if(document->hasGeometry()) {
        const LimbInfo& geometry = document->getGeometry();
        const Section& section = document->getBow().section;
        const QVector<double> length = unit.fromBase(geometry.length);

        // Boundaries of the layers from back to belly, one more than there are layers.
        // The distances are relative to the profile curve and therefore already include the alignment.
        for(size_t i = 0; i < section.layers.size() + 1; ++i) {
            QVector<double> distance;
            for(const auto& bounds: geometry.bounds) {
                distance.append(unit.fromBase(bounds[i]));
            }

            QCPGraph* boundary = addGraph();
            boundary->setPen({OUTLINE_COLOR, 1});    // Thinner than the profile curve, which can coincide with a boundary
            boundary->setData(length, distance, true);
        }

        // Fill the area between the boundaries of each layer with the color of its material
        for(size_t i = 0; i < section.layers.size(); ++i) {
            const Layer& layer = section.layers[i];
            auto material = std::ranges::find(section.materials, layer.material, &Material::name);    // Always exists if the geometry is valid

            QColor color = toQColor(material->color);
            color.setAlpha(MATERIAL_OPACITY);

            graph(i)->setBrush(color);
            graph(i)->setChannelFillGraph(graph(i + 1));
            graph(i)->setName(QString::fromStdString(layer.name) + " back");
        }
        graph(section.layers.size())->setName(QString::fromStdString(section.layers.back().name) + " belly");

        // Profile curve, shown with the same color and dash-dot pattern as in the 3d view (see LineShader.frag)
        QPen pen(SELECTION_COLOR, 2, Qt::SolidLine, Qt::FlatCap);
        pen.setDashPattern({8.0, 2.5, 1.5, 2.5});    // Relative to the line width

        QCPGraph* profile = addGraph();
        profile->setName("");    // Not exported
        profile->setPen(pen);
        profile->setData({length.front(), length.back()}, {0.0, 0.0}, true);

        // Leave some space at the back and belly, so that the outermost lines are fully visible
        rescaleAxes();
        double margin = 0.05*yAxis->range().size();
        setAxesLimits(xAxis->range(), {yAxis->range().lower - margin, yAxis->range().upper + margin});
    }

    replot();
}
