#include "PlotDock.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/TreeModel.hpp"
#include "pre/views/limb2d/WidthPlotView.hpp"
#include "pre/views/limb2d/HeightPlotView.hpp"
#include "pre/views/limb2d/ProfilePlotView.hpp"
#include <QItemSelectionModel>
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

PlotDock::PlotDock(Document* document, QItemSelectionModel* selectionModel):
    document(document),
    placeholder(new PlaceholderLabel()),
    profilePlot(nullptr),
    widthPlot(nullptr)
{
    this->setWindowTitle("Graph");
    this->setObjectName("PlotDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    this->setFeatures(QDockWidget::NoDockWidgetFeatures);
    this->setWidget(placeholder);

    QObject::connect(selectionModel, &QItemSelectionModel::selectionChanged, this, [=, this] {
        QModelIndexList selection = selectionModel->selectedIndexes();
        if(selection.size() == 1) {
            QModelIndex index = selection.first();

            if(index.internalId() == ItemType::LAYER) {
                showLayerPlot(index);
                return;
            }

            if(index.internalId() == ItemType::TOPLEVEL && index.row() == TopLevelItem::WIDTH) {
                showWidthPlot();
                return;
            }

            if((index.internalId() == ItemType::TOPLEVEL && index.row() == TopLevelItem::PROFILE) || index.internalId() == ItemType::SEGMENT) {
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

void PlotDock::showPlaceholder() {
    setWidget(placeholder);
}

void PlotDock::showProfilePlot() {
    if(profilePlot == nullptr) {
        profilePlot = new ProfilePlotView(document);
    }

    // Nothing to do when switching between the segments of the profile
    if(widget() != profilePlot) {
        setWidget(profilePlot);
    }
}

void PlotDock::showWidthPlot() {
    if(widthPlot == nullptr) {
        widthPlot = new WidthPlotView(document);
    }

    setWidget(widthPlot);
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
    setWidget(layerPlots[index]);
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
