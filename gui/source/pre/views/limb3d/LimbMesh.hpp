#pragma once
#include "OpenGLUtils.hpp"
#include <qopengl.h>
#include <QList>
#include <vector>

struct LimbInfo;
class QVector3D;
class QColor;

class LimbMesh
{
public:
    Mesh faces_right;
    Mesh faces_left;

    // Takes the regular color of each layer in the geometry and the indices of the layers and profile segments to be shown as selected
    LimbMesh(const LimbInfo& geometry, const std::vector<QColor>& layerColors, const QList<int>& selectedLayers, const QList<int>& selectedProfileSegments);

private:
    void addQuad(const QVector3D& p0, const QVector3D& p1, const QVector3D& p2, const QVector3D& p3, const QColor& color);
};
