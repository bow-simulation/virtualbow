#pragma once
#include "OpenGLUtils.hpp"
#include <QList>

struct LimbInfo;
class QColor;

// Edges of the selected parts of the limb: single layers, cross sections and the surface of the profile curve
class LimbEdges
{
public:
    Mesh lines_right;
    Mesh lines_left;
    Mesh faces_right;    // Only used for the surface of the profile curve
    Mesh faces_left;

    LimbEdges(const LimbInfo& geometry, const QList<int>& layers, const QColor& color);    // Takes the indices of the layers

    // Adds the surface that is defined by the profile curve and the width of the limb, including its outline.
    // It shows how the layers are aligned with the profile curve.
    void addProfile(const LimbInfo& geometry, const QColor& color);

    // Adds the outline of a cross section
    void addSection(const LimbInfo& geometry, size_t section, const QColor& color);

private:
    void addLayer(const LimbInfo& geometry, size_t layer, const QColor& color);
    void addRectangle(const LimbInfo& geometry, size_t section, size_t boundary0, size_t boundary1, const QColor& color);
    void addLine(const QVector3D& p0, const QVector3D& p1, const QColor& color);
    void addFace(const QVector3D& p0, const QVector3D& p1, const QVector3D& p2, const QVector3D& p3, const QColor& color);
};
