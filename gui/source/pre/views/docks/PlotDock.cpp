#include "PlotDock.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/Selection.hpp"
#include "pre/views/limb2d/WidthPlotView.hpp"
#include "pre/views/limb2d/HeightPlotView.hpp"
#include "pre/views/limb2d/ProfilePlotView.hpp"
#include <QLabel>

class PlaceholderLabel: public QLabel {
public:
    PlaceholderLabel() {
        setObjectName("PlaceholderLabel");
        setStyleSheet("#PlaceholderLabel { background-image:url(:/icons/background.png); background-position: center; background-repeat: no-repeat; }");
    }

    QSize sizeHint() const override {
        return {256, 256};    // Size of the background image. Only relevant on first launch, before the dock was resized by the user.
    }
};

PlotDock::PlotDock(Document* document, Selection* selection):
    document(document),
    placeholder(new PlaceholderLabel()),
    profilePlot(nullptr),
    widthPlot(nullptr)
{
    this->setWindowTitle("Graph");
    this->setObjectName("PlotDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    this->setFeatures(QDockWidget::NoDockWidgetFeatures);
    this->setWidget(placeholder);

    QObject::connect(selection, &Selection::selectionChanged, this, [=, this] {
        if(selection->selectedItems().size() == 1) {
            SelectedItem item = selection->selectedItems().first();

            if(item.type == ItemType::LAYER) {
                showLayerPlot(selection->modelIndex(item));
                return;
            }

            if(item == SelectedItem{ItemType::TOPLEVEL, TopLevelItem::WIDTH}) {
                showWidthPlot();
                return;
            }

            if(item == SelectedItem{ItemType::TOPLEVEL, TopLevelItem::PROFILE} || item.type == ItemType::SEGMENT) {
                showProfilePlot();
                return;
            }
        }

        showPlaceholder();
    });

    // A newly opened document starts with new plots, so that it doesn't show the background images of the previous one
    QObject::connect(document, &Document::opened, this, &PlotDock::removePlots);

    showPlaceholder();
}

void PlotDock::showPlot(QWidget* plot) {
    // Nothing to do if the plot is already shown, e.g. when switching between the segments of the profile
    if(widget() != plot) {
        setWidget(plot);
    }
}

void PlotDock::showPlaceholder() {
    showPlot(placeholder);
}

void PlotDock::showProfilePlot() {
    if(profilePlot == nullptr) {
        profilePlot = new ProfilePlotView(document);
    }

    showPlot(profilePlot);
}

void PlotDock::showWidthPlot() {
    if(widthPlot == nullptr) {
        widthPlot = new WidthPlotView(document);
    }

    showPlot(widthPlot);
}

void PlotDock::showLayerPlot(QPersistentModelIndex index) {
    // Remove invalid model indices and delete their associated plots (for example after model reset)
    layerPlots.removeIf([](std::pair<QPersistentModelIndex, HeightPlotView*> pair) {
        if(!pair.first.isValid()) {
            pair.second->deleteLater();
            return true;
        }
        else {
            return false;
        }
    });

    // Check if a plot for the model index exists, create a new one if not
    if(!layerPlots.contains(index)) {
        layerPlots.insert(index, new HeightPlotView(document, index));
    }

    // Show plot for model index
    showPlot(layerPlots[index]);
}

void PlotDock::removePlots() {
    showPlaceholder();

    if(profilePlot != nullptr) {
        profilePlot->deleteLater();
        profilePlot = nullptr;
    }

    if(widthPlot != nullptr) {
        widthPlot->deleteLater();
        widthPlot = nullptr;
    }

    for(HeightPlotView* plot: layerPlots) {
        plot->deleteLater();
    }
    layerPlots.clear();
}
