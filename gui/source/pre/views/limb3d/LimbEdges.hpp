#pragma once
#include "OpenGLUtils.hpp"
#include <QList>

struct LimbInfo;
class QColor;

// Edges of single layers and profile segments of the limb, used for showing them as selected
class LimbEdges
{
public:
    Mesh lines_right;
    Mesh lines_left;

    // Takes the indices of the layers and profile segments
    LimbEdges(const LimbInfo& geometry, const QList<int>& layers, const QList<int>& profileSegments, const QColor& color);

    // Adds the outline of the surface that is defined by the profile curve and the width of the limb.
    // It shows how the layers are aligned with the profile curve.
    void addProfile(const LimbInfo& geometry, const QColor& color);

private:
    // Adds the edges of the body between two cross sections and two boundaries of the layers, all given by their indices
    void addBody(const LimbInfo& geometry, size_t sectionStart, size_t sectionEnd, size_t boundaryStart, size_t boundaryEnd, const QColor& color);
    void addLine(const QVector3D& p0, const QVector3D& p1, const QColor& color);
};
