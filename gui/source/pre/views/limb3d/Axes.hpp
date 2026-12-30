#pragma once
#include "OpenGLUtils.hpp"
#include <QMatrix4x4>
#include <array>

// Small coordinate system that shows the orientation of the 3d view. Consists of an arrow for each axis with the name of the axis next to it.
// It is drawn into a square viewport of its own and is therefore only affected by rotating the view, but not by shifting or zooming.

class Axes {
public:
    static const int VIEWPORT_SIZE = 130;    // Width and height in pixels

    Axes();
    void draw(QOpenGLShaderProgram* shader, const QMatrix4x4& rotation);

private:
    Model arrows;
    std::array<Model, 3> letters;
};
