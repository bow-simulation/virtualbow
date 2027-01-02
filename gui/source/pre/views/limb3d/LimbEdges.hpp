#pragma once
#include "OpenGLUtils.hpp"
#include <QList>

struct LimbInfo;
class QColor;

// Edges of single layers of the limb, used for showing them as selected
class LimbEdges
{
public:
    Mesh lines_right;
    Mesh lines_left;

    LimbEdges(const LimbInfo& geometry, const QList<int>& layers, const QColor& color);    // Takes the indices of the layers

    // Adds the outline of the surface that is defined by the profile curve and the width of the limb.
    // It shows how the layers are aligned with the profile curve.
    void addProfile(const LimbInfo& geometry, const QColor& color);

private:
    void addLayer(const LimbInfo& geometry, size_t layer, const QColor& color);
    void addLine(const QVector3D& p0, const QVector3D& p1, const QColor& color);
};
