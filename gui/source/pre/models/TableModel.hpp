#pragma once
#include "pre/models/Locators.hpp"
#include "pre/models/Document.hpp"
#include <QAbstractTableModel>

class Quantity;

// Table of x/y points for editing a list of points in the bow data, like the width or a layer's height.
//
// The table is an editing buffer: It can contain incomplete rows and keeps the order in which the user entered them.
// Each edit writes the complete rows (sorted by x, if requested) into the bow data as an undoable modification.
// The table is reloaded only when the points in the bow data are changed by something else, like undo/redo.
class TableModel: public QAbstractTableModel {
    Q_OBJECT

public:
    TableModel(Document* document, Accessor<Points> points, const QString& undoText, const QString& xLabel, const QString& yLabel,
               const Quantity& xQuantity, const Quantity& yQuantity, bool sorted = false, QObject* parent = nullptr);

    // Implementation of QAbstractItemModel

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    int columnCount(const QModelIndex& parent = QModelIndex()) const override;

    QVariant headerData(int section, Qt::Orientation orientation, int role) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    bool setData(const QModelIndex &index, const QVariant &value, int role = Qt::EditRole) override;
    Qt::ItemFlags flags(const QModelIndex &index) const override;

    bool canFetchMore(const QModelIndex& parent) const override;
    void fetchMore(const QModelIndex& parent) override;

    bool insertRows(int row, int count, const QModelIndex& parent) override;
    bool removeRows(int row, int count, const QModelIndex& parent) override;

private:
    Document* document;
    Accessor<Points> points;
    QString undoText;
    MergeKey merge;

    QList<QString> columnLabels;
    QList<const Quantity*> columnUnits;
    QMap<QModelIndex, double> entries;
    int loadedRows;
    bool sorted;

    Points getPoints() const;
    void setPoints(const Points& data);

    void commit();    // Writes the complete rows of the table into the bow data
    void update();    // Reloads the table if the points in the bow data differ from it
};
