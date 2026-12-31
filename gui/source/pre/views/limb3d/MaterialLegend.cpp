#include "MaterialLegend.hpp"
#include "pre/utils/ColorConversion.hpp"
#include "Colors.hpp"
#include <QLabel>
#include <QHBoxLayout>
#include <QPainter>
#include <QPixmap>
#include <algorithm>

// Paints a square of given color and size with a border around it, which is dark grey and 1px wide by default
static QPixmap getColorPixmap(const QColor& color, int size, const QColor& borderColor = QColor(38, 38, 38), int borderWidth = 1) {
    QPixmap pixmap(size, size);
    pixmap.fill(borderColor);

    QPainter painter(&pixmap);
    painter.fillRect(borderWidth, borderWidth, size - 2*borderWidth, size - 2*borderWidth, color);

    return pixmap;
}

MaterialEntry::MaterialEntry()
    : symbol(new QLabel()),
      label(new QLabel())
{
    symbol->setFixedWidth(18);
    symbol->setFixedHeight(18);
    symbol->setScaledContents(true);
    label->setStyleSheet("color: white; font: 14px;");

    auto hbox = new QHBoxLayout();
    hbox->setAlignment(Qt::AlignTop);
    hbox->setContentsMargins(0, 0, 0, 0);
    hbox->addWidget(symbol, 0);
    hbox->addSpacing(10);
    hbox->addWidget(label, 1);
    this->setLayout(hbox);
}

void MaterialEntry::setData(const Material& material, bool selected) {
    QColor color = toQColor(material.color);
    symbol->setPixmap(selected ? getColorPixmap(color, 24, SELECTION_COLOR, 3) : getColorPixmap(color, 24));
    label->setText(QString::fromStdString(material.name));
}

MaterialLegend::MaterialLegend()
    : vbox(new QVBoxLayout())
{
    vbox->setSpacing(10);
    this->setLayout(vbox);
}

void MaterialLegend::setData(const Section& section, const QList<int>& selectedMaterials) {
    // Indices of the materials that are used by at least one layer
    QList<int> usedMaterials;
    for(int i = 0; i < section.materials.size(); ++i) {
        if(std::ranges::find(section.layers, section.materials[i].name, &Layer::material) != section.layers.end()) {
            usedMaterials.append(i);
        }
    }

    while(vbox->count() < usedMaterials.size()) {
        vbox->addWidget(new MaterialEntry());
    }

    while(vbox->count() > usedMaterials.size()) {
        QWidget* widget = vbox->takeAt(0)->widget();
        widget->setParent(nullptr);
        widget->deleteLater();
    }

    for(int i = 0; i < vbox->count(); ++i) {
        MaterialEntry* entry = dynamic_cast<MaterialEntry*>(vbox->itemAt(i)->widget());
        entry->setData(section.materials[usedMaterials[i]], selectedMaterials.contains(usedMaterials[i]));
    }

    vbox->update();
}
