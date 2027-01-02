#pragma once
#include "OpenGLUtils.hpp"
#include <QMatrix4x4>
#include <QList>
#include <set>
#include <vector>

struct LimbInfo;
class QColor;

// Shows the profile curve of the limb as a dash-dot line and its selected segments as solid lines on top of it.
// The cross sections at the start and end of whatever is selected are slightly tinted, with a dot where the curve meets them.
// This shows how the layers are aligned with the curve. The outlines of the sections are not included, because unlike everything
// else here they are drawn differently where the limb hides them (see LimbEdges).

class ProfileCurve {
public:
    // Takes whether the profile itself is selected and the indices of the selected segments
    ProfileCurve(const LimbInfo& geometry, bool profileSelected, const QList<int>& selectedSegments, const QColor& color);

    // Takes the transformation from the geometry to the view, the size of a pixel of the view in units of the geometry and the
    // number of actual pixels of the screen per pixel of the view. The depth test should be disabled, since the curve is usually inside of the limb.
    void draw(QOpenGLShaderProgram* lineShader, QOpenGLShaderProgram* colorShader, const QMatrix4x4& transformation, float pixelSize, float pixelRatio);

    const std::set<size_t>& getSections() const;    // Indices of the cross sections that are shown

private:
    std::set<size_t> sections;    // Each of them only once, even if it belongs to multiple segments

    Model curve;
    Model segments;
    Model areas;    // Of the cross sections
    Model dot;
    std::vector<QVector3D> dotPositions;
};
