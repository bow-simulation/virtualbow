#pragma once
#include "OpenGLUtils.hpp"
#include <qopengl.h>
#include <vector>

struct LimbInfo;
class QVector3D;
class QColor;

class LimbMesh
{
public:
    Mesh faces_right;
    Mesh faces_left;

    LimbMesh(const LimbInfo& geometry, const std::vector<QColor>& colors);    // Takes the color of each layer in the geometry

private:
    void addQuad(const QVector3D& p0, const QVector3D& p1, const QVector3D& p2, const QVector3D& p3, const QColor& color);
};
