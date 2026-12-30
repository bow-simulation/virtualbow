#include "LayerColors.hpp"
#include "solver/BowModel.hpp"

#include <QPainter>
#include <QPixmap>

QColor getLayerColor(const Layer& layer, const std::vector<Material>& materials) {
    for(auto& material: materials) {
        if(material.name == layer.material) {
            return QColor(QString::fromStdString(material.color));
        }
    }

    return QColor();
}

QPixmap getLayerPixmap(const Layer& layer, const std::vector<Material>& materials, int size) {
    QColor color = getLayerColor(layer, materials);
    return getColorPixmap(color, size);
}

// Paints a square of given color and size with a border around it, which is dark grey and 1px wide by default
QPixmap getColorPixmap(const QColor& color, int size, const QColor& borderColor, int borderWidth) {
    QPixmap pixmap(size, size);
    pixmap.fill(borderColor);

    QPainter painter(&pixmap);
    painter.fillRect(borderWidth, borderWidth, size - 2*borderWidth, size - 2*borderWidth, color);

    return pixmap;
}
