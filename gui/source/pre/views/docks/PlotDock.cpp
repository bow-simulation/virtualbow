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

PlotDock::PlotDock(Document* document, QItemSelectionModel* selectionModel) {
    placeholder = new PlaceholderLabel();

    this->setWindowTitle("Graph");
    this->setObjectName("PlotDock2");    // Required to save state of main window // TODO: Remove 2 after one release cycle?
    this->setFeatures(QDockWidget::NoDockWidgetFeatures);
    this->setWidget(placeholder);

    QObject::connect(selectionModel, &QItemSelectionModel::selectionChanged, this, [=, this] {
        QModelIndexList selection = selectionModel->selectedIndexes();
        if(selection.size() == 1) {
            QPersistentModelIndex index(selection.first());

            if(index.internalId() == ItemType::LAYER) {
                showPlot(index, [=]{ return new HeightPlotView(document, index); });
                return;
            }

            if(index.internalId() == ItemType::TOPLEVEL && index.row() == TopLevelItem::WIDTH) {
                showPlot(index, [=]{ return new WidthPlotView(document); });
                return;
            }

            if((index.internalId() == ItemType::TOPLEVEL && index.row() == TopLevelItem::PROFILE) || index.internalId() == ItemType::SEGMENT) {
                showPlot(index, [=]{ return new ProfilePlotView(document); });
                return;
            }
        }

        showPlaceholder();
    });

    showPlaceholder();
}

void PlotDock::showPlaceholder() {
    setWidget(placeholder);
}

void PlotDock::showPlot(QPersistentModelIndex index, const std::function<QWidget*()>& create) {
    // Remove invalid model indices and delete their associated plots (for example after model reset)
    plots.removeIf([](std::pair<QPersistentModelIndex, QWidget*> pair) {
        if(!pair.first.isValid()) {
            pair.second->deleteLater();
            return true;
        }
        else {
            return false;
        }
    });

    // Check if a plot for the model index exists, create a new one if not
    if(!plots.contains(index)) {
        plots.insert(index, create());
    }

    // Show plot for model index
    setWidget(plots[index]);
}
