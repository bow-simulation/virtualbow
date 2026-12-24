#include "MaterialLegend.hpp"
#include "LayerColors.hpp"
#include "Colors.hpp"
#include <QLabel>
#include <QHBoxLayout>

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
    QColor color = selected ? SELECTION_COLOR : QColor(QString::fromStdString(material.color));
    symbol->setPixmap(getColorPixmap(color, 24));
    label->setText(QString::fromStdString(material.name));
}

MaterialLegend::MaterialLegend()
    : vbox(new QVBoxLayout())
{
    vbox->setSpacing(10);
    this->setLayout(vbox);
}

void MaterialLegend::setData(const std::vector<Material>& materials, const QList<int>& selectedMaterials) {
    while(vbox->count() < materials.size()) {
        vbox->addWidget(new MaterialEntry());
    }

    while(vbox->count() > materials.size()) {
        QWidget* widget = vbox->takeAt(0)->widget();
        widget->setParent(nullptr);
        widget->deleteLater();
    }

    for(int i = 0; i < vbox->count(); ++i) {
        MaterialEntry* entry = dynamic_cast<MaterialEntry*>(vbox->itemAt(i)->widget());
        entry->setData(materials[i], selectedMaterials.contains(i));
    }

    vbox->update();
}
