#include "ProfilePlotView.hpp"
#include "Colors.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/Selection.hpp"
#include "pre/models/units/UnitSystem.hpp"

// Magic number, determines offset of the curvature outline (fraction of curve length)
const double CURVATURE_SCALING  = 0.05;

ProfilePlotView::ProfilePlotView(Document* document, Selection* selection):
    document(document),
    selection(selection)
{
    this->setAspectPolicy(PlotWidget::SCALE_Y);

    // Line
    curveLine = new QCPCurve(this->xAxis, this->yAxis);
    curveLine->setName("Line");
    curveLine->setPen({PRIMARY_COLOR, 2});

    // Line of the selected segments, drawn on top of the regular one. Without a name, so that it isn't exported.
    curveLineSelected = new QCPCurve(this->xAxis, this->yAxis);
    curveLineSelected->setPen({SELECTION_COLOR, 2});

    // Control points
    curveNodes = new QCPCurve(this->xAxis, this->yAxis);
    curveNodes->setName("Points");
    curveNodes->setScatterStyle({QCPScatterStyle::ssSquare, PRIMARY_COLOR, 8});
    curveNodes->setLineStyle(QCPCurve::lsNone);

    // Control points at the start and end of the selected segments, same as above
    curveNodesSelected = new QCPCurve(this->xAxis, this->yAxis);
    curveNodesSelected->setScatterStyle({QCPScatterStyle::ssSquare, SELECTION_COLOR, 8});
    curveNodesSelected->setLineStyle(QCPCurve::lsNone);

    // Curvature visualization
    QColor curvatureColor = PRIMARY_COLOR;
    curvatureColor.setAlpha(35);

    curvatureOutline = new QCPCurve(this->xAxis, this->yAxis);
    curvatureOutline->setName("Curvature outline");
    curvatureOutline->setPen(Qt::NoPen);
    curvatureOutline->setBrush(curvatureColor);
    curvatureOutline->setScatterSkip(0);

    // Menu actions

    action_show_curvature = new QAction("Show curvature", this);
    action_show_curvature->setCheckable(true);
    action_show_curvature->setChecked(false);
    QObject::connect(action_show_curvature, &QAction::triggered, [&] {
        updateVisibility();
        replot();
    });

    action_show_nodes = new QAction("Show nodes", this);
    action_show_nodes->setCheckable(true);
    action_show_nodes->setChecked(true);
    QObject::connect(action_show_nodes, &QAction::triggered, [&] {
        updateVisibility();
        replot();
    });

    QAction* before = contextMenu()->actions().isEmpty() ? nullptr : contextMenu()->actions().front();
    contextMenu()->insertAction(before, action_show_curvature);
    contextMenu()->insertAction(before, action_show_nodes);
    contextMenu()->insertSeparator(before);

    // Update on unit, geometry and selection changes
    QObject::connect(&Quantities::length, &Quantity::unitChanged, this, &ProfilePlotView::updatePlot);
    QObject::connect(document, &Document::geometryChanged, this, &ProfilePlotView::updatePlot);
    QObject::connect(selection, &Selection::selectionChanged, this, [this] {
        updateSelection();
        replot();
    });

    // Initial update
    updatePlot();
}

void ProfilePlotView::updatePlot() {
    this->xAxis->setLabel("X " + Quantities::length.getUnit().getLabel());
    this->yAxis->setLabel("Y " + Quantities::length.getUnit().getLabel());

    curveLine->data()->clear();
    curveNodes->data()->clear();
    curvatureOutline->data()->clear();


    if(document->hasGeometry()) {
        auto& position = document->getGeometry().position_eval;
        auto& curvature = document->getGeometry().curvature_eval;

        // Determine scaling of the curvature outline from curve length and maximum curvature
        double k_max = *std::max_element(curvature.begin(), curvature.end(), [](double a, double b){ return std::abs(a) < std::abs(b); });
        double scale = (k_max != 0.0) ? CURVATURE_SCALING*document->getGeometry().length.back()/std::abs(k_max) : 0.0;

        // Plot outline of the curvature curve
        for(size_t i = 0; i < position.size(); ++i) {
            curvatureOutline->addData(
                Quantities::length.getUnit().fromBase(position[i][0] - scale*curvature[i]*sin(position[i][2])),
                Quantities::length.getUnit().fromBase(position[i][1] + scale*curvature[i]*cos(position[i][2]))
            );
        }

        // Close the loop by adding the profile curve points
        for(int i = static_cast<int>(position.size()) - 1; i >= 0; --i) {
            curvatureOutline->addData(
                Quantities::length.getUnit().fromBase(position[i][0]),
                Quantities::length.getUnit().fromBase(position[i][1])
            );
        }

        // Plot profile curve
        for(auto& point: document->getGeometry().position_eval) {
            curveLine->addData(
                Quantities::length.getUnit().fromBase(point[0]),
                Quantities::length.getUnit().fromBase(point[1])
            );
        }

        // Plot profile nodes
        for(auto& point: document->getGeometry().position_control) {
            curveNodes->addData(
                Quantities::length.getUnit().fromBase(point[0]),
                Quantities::length.getUnit().fromBase(point[1])
            );
        }
    }

    updateSelection();
    updateVisibility();
    rescaleAxes();
    replot();
}

void ProfilePlotView::updateSelection() {
    // The selected segments and the geometry don't match while the geometry is outdated, e.g. after a segment was removed.
    // Nothing to do in this case, since the plot is updated again as soon as the new geometry is available.
    if(document->isGeometryOutdated()) {
        return;
    }

    curveLineSelected->data()->clear();
    curveNodesSelected->data()->clear();

    if(document->hasGeometry()) {
        const LimbInfo& geometry = document->getGeometry();

        auto addPoint = [](QCPCurve* curve, const std::array<double, 3>& point) {
            curve->addData(
                Quantities::length.getUnit().fromBase(point[0]),
                Quantities::length.getUnit().fromBase(point[1])
            );
        };

        for(int i: selection->selectedRows(ItemType::SEGMENT)) {
            const auto& start = geometry.position_control[i];
            const auto& end = geometry.position_control[i + 1];

            // Exact start and end of the segment with the evaluated points of the curve in between
            addPoint(curveLineSelected, start);
            for(size_t j = 0; j < geometry.length.size(); ++j) {
                if(geometry.length[j] > geometry.segment_bounds[i] && geometry.length[j] < geometry.segment_bounds[i + 1]) {
                    addPoint(curveLineSelected, geometry.position_eval[j]);
                }
            }
            addPoint(curveLineSelected, end);
            curveLineSelected->addData(qQNaN(), qQNaN());    // Gap to the next segment

            addPoint(curveNodesSelected, start);
            addPoint(curveNodesSelected, end);
        }
    }
}

void ProfilePlotView::updateVisibility() {
    curveNodes->setVisible(action_show_nodes->isChecked());
    curveNodesSelected->setVisible(action_show_nodes->isChecked());
    curvatureOutline->setVisible(action_show_curvature->isChecked());
}
