#pragma once
#include "solver/BowModel.hpp"
#include <QWidget>
#include <QList>

class QLabel;
class QVBoxLayout;

class MaterialEntry: public QWidget
{
public:
    MaterialEntry();
    void setData(const Material& material, bool selected);

private:
    QLabel* symbol;
    QLabel* label;
};

// Shows the materials that are used by the layers of the bow
class MaterialLegend: public QWidget
{
public:
    MaterialLegend();
    void setData(const Section& section, const QList<int>& selectedMaterials);    // Selected materials are given by their indices

private:
    QVBoxLayout* vbox;
};
