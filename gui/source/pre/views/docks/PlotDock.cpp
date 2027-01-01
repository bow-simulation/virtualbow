#include "PlotDock.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/Selection.hpp"
#include "pre/views/limb2d/WidthPlotView.hpp"
#include "pre/views/limb2d/HeightPlotView.hpp"
#include "pre/views/limb2d/LayersPlotView.hpp"
#include "pre/views/limb2d/ProfilePlotView.hpp"
#include <QLabel>
#include <algorithm>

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
    selection(selection),
    placeholder(new PlaceholderLabel()),
    profilePlot(nullptr),
    widthPlot(nullptr),
    layersPlot(nullptr)
{
    this->setWindowTitle("Graph");
    this->setObjectName("PlotDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    this->setFeatures(QDockWidget::NoDockWidgetFeatures);
    this->setWidget(placeholder);

    // Decide which plot is shown depending on the current selection
    QObject::connect(selection, &Selection::selectionChanged, this, [=, this] {
        const QList<SelectedItem>& items = selection->selectedItems();

        // The profile plot can show any number of selected segments
        bool isProfile = std::ranges::all_of(items, [](const SelectedItem& item) {
            return item == SelectedItem{ItemType::TOPLEVEL, TopLevelItem::PROFILE} || item.type == ItemType::SEGMENT;
        });

        if(!items.isEmpty() && isProfile) {
            showProfilePlot();
            return;
        }

        if(items.size() == 1) {
            SelectedItem item = items.first();

            if(item.type == ItemType::LAYER) {
                showHeightPlot(document->getBow().section.layers[item.row].id);
                return;
            }

            if(item == SelectedItem{ItemType::TOPLEVEL, TopLevelItem::WIDTH}) {
                showWidthPlot();
                return;
            }

            if(item == SelectedItem{ItemType::TOPLEVEL, TopLevelItem::LAYERS}) {
                showLayersPlot();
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
        profilePlot = new ProfilePlotView(document, selection);
    }

    showPlot(profilePlot);
}

void PlotDock::showWidthPlot() {
    if(widthPlot == nullptr) {
        widthPlot = new WidthPlotView(document);
    }

    showPlot(widthPlot);
}

void PlotDock::showLayersPlot() {
    if(layersPlot == nullptr) {
        layersPlot = new LayersPlotView(document);
    }

    showPlot(layersPlot);
}

void PlotDock::showHeightPlot(ObjectId layerId) {
    if(!heightPlots.contains(layerId)) {
        heightPlots.insert(layerId, new HeightPlotView(document, layerId));
    }

    showPlot(heightPlots[layerId]);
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

    if(layersPlot != nullptr) {
        layersPlot->deleteLater();
        layersPlot = nullptr;
    }

    for(HeightPlotView* plot: heightPlots) {
        plot->deleteLater();
    }
    heightPlots.clear();
}
