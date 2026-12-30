#pragma once
#include <QColor>
#include <QPixmap>
#include <vector>

struct Layer;
struct Material;
class LayerProperties;

QColor getLayerColor(const Layer& layer, const std::vector<Material>& materials);
QPixmap getLayerPixmap(const Layer& layer, const std::vector<Material>& materials, int size);
QPixmap getColorPixmap(const QColor& color, int size, const QColor& borderColor = QColor(38, 38, 38), int borderWidth = 1);
