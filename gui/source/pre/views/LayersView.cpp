#include "LayersView.hpp"
#include "Bindings.hpp"
#include "Language.hpp"
#include <QComboBox>
#include <algorithm>
#include <optional>

LayersView::LayersView(Document* document) {
    // Selection of the reference. The first item is the whole section, followed by the layers.
    auto referenceBox = createSelectionBox(Tooltips::AlignmentReference, {});

    // Keep the available layers up to date. Connected before the binding, so that the selection is updated afterwards.
    auto updateReferences = [=] {
        QList<std::pair<QString, QString>> items = {{"Whole section", Tooltips::AlignmentReferenceSection}};
        for(const Layer& layer: document->getBow().section.layers) {
            QString name = QString::fromStdString(layer.name);
            items.append({name, Tooltips::AlignmentReferenceLayer.arg(name)});
        }
        updateItems(referenceBox, items);
    };

    updateReferences();
    QObject::connect(document, &Document::bowChanged, referenceBox, updateReferences);

    bindEditor(referenceBox, document, [](auto& bow) { return &bow.section.alignment.layer; }, "change section alignment",
        [=] {
            int index = referenceBox->currentIndex();
            return (index > 0) ? std::optional(document->getBow().section.layers[index - 1].name) : std::nullopt;
        },
        [=](const std::optional<std::string>& name) {
            // No item is selected if the layer doesn't exist
            int index = 0;
            if(name) {
                const auto& layers = document->getBow().section.layers;
                auto layer = std::ranges::find(layers, *name, &Layer::name);
                index = (layer != layers.end()) ? static_cast<int>(layer - layers.begin()) + 1 : -1;
            }
            referenceBox->setCurrentIndex(index);
        },
        &QComboBox::activated
    );

    // Selection of the location on the reference, in the order of the enum
    auto locationBox = createSelectionBox(Tooltips::AlignmentLocation, {
        {"Back", Tooltips::AlignmentLocationBack},
        {"Center", Tooltips::AlignmentLocationCenter},
        {"Belly", Tooltips::AlignmentLocationBelly}
    });

    bindEditor(locationBox, document, [](auto& bow) { return &bow.section.alignment.location; }, "change section alignment",
        [=] { return static_cast<AlignmentLocation>(locationBox->currentIndex()); },
        [=](AlignmentLocation location) { locationBox->setCurrentIndex(static_cast<int>(location)); },
        &QComboBox::activated
    );

    addHeading("Alignment with profile");
    addProperty("Reference", referenceBox);
    addProperty("Location", locationBox);
    addStretch();
}
