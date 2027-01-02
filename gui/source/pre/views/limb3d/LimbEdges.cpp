#include "LimbEdges.hpp"
#include "solver/BowResult.hpp"
#include <QVector3D>
#include <QColor>
#include <cmath>

// Point on the left (-1) or right (1) side of a cross section, at the boundary between two layers
static QVector3D boundaryPoint(const LimbInfo& geometry, size_t section, size_t boundary, int side) {
    auto [x, y, phi] = geometry.position_eval[section];
    double h = geometry.bounds[section][boundary];
    return QVector3D(x - h*std::sin(phi), y + h*std::cos(phi), 0.5*side*geometry.width[section]);
}

LimbEdges::LimbEdges(const LimbInfo& geometry, const QList<int>& layers, const QColor& color)
    : lines_right(GL_LINES),
      lines_left(GL_LINES),
      faces_right(GL_QUADS),
      faces_left(GL_QUADS)
{
    for(int i: layers) {
        addLayer(geometry, i, color);
    }
}

void LimbEdges::addProfile(const LimbInfo& geometry, const QColor& color) {
    // Point on the left (-1) or right (1) side of a cross section
    auto point = [&](size_t section, int side) {
        auto [x, y, phi] = geometry.position_eval[section];
        return QVector3D(x, y, 0.5*side*geometry.width[section]);
    };

    size_t last = geometry.length.size() - 1;

    for(size_t i = 0; i < last; ++i) {
        addFace(point(i, -1), point(i, 1), point(i + 1, 1), point(i + 1, -1), color);
    }

    // Edges along the limb
    for(int side: {-1, 1}) {
        for(size_t i = 0; i < last; ++i) {
            addLine(point(i, side), point(i + 1, side), color);
        }
    }

    // Edges at the start and end
    for(size_t section: {size_t(0), last}) {
        addLine(point(section, -1), point(section, 1), color);
    }
}

void LimbEdges::addSection(const LimbInfo& geometry, size_t section, const QColor& color) {
    addRectangle(geometry, section, 0, geometry.bounds[section].size() - 1, color);
}

void LimbEdges::addLayer(const LimbInfo& geometry, size_t layer, const QColor& color) {
    size_t last = geometry.length.size() - 1;

    // Four edges along the limb
    for(size_t boundary: {layer, layer + 1}) {
        for(int side: {-1, 1}) {
            for(size_t i = 0; i < last; ++i) {
                addLine(boundaryPoint(geometry, i, boundary, side), boundaryPoint(geometry, i + 1, boundary, side), color);
            }
        }
    }

    // Rectangles at the start and end
    for(size_t section: {size_t(0), last}) {
        addRectangle(geometry, section, layer, layer + 1, color);
    }
}

// Adds the outline of the part of a cross section that is between two layer boundaries
void LimbEdges::addRectangle(const LimbInfo& geometry, size_t section, size_t boundary0, size_t boundary1, const QColor& color) {
    QVector3D p0 = boundaryPoint(geometry, section, boundary0, -1);
    QVector3D p1 = boundaryPoint(geometry, section, boundary0, 1);
    QVector3D p2 = boundaryPoint(geometry, section, boundary1, 1);
    QVector3D p3 = boundaryPoint(geometry, section, boundary1, -1);

    addLine(p0, p1, color);
    addLine(p1, p2, color);
    addLine(p2, p3, color);
    addLine(p3, p0, color);
}

// Adds a line to the right limb and its mirror image to the left one
void LimbEdges::addLine(const QVector3D& p0, const QVector3D& p1, const QColor& color) {
    lines_right.addLine(p0, p1, color);
    lines_left.addLine({-p0.x(), p0.y(), p0.z()}, {-p1.x(), p1.y(), p1.z()}, color);
}

// Adds a face to the right limb and its mirror image to the left one. Both are visible from either side.
void LimbEdges::addFace(const QVector3D& p0, const QVector3D& p1, const QVector3D& p2, const QVector3D& p3, const QColor& color) {
    auto mirror = [](const QVector3D& p) { return QVector3D(-p.x(), p.y(), p.z()); };

    // Once for each side, because only the faces towards the viewer are drawn
    faces_right.addQuad(p0, p1, p2, p3, color);
    faces_right.addQuad(p3, p2, p1, p0, color);
    faces_left.addQuad(mirror(p0), mirror(p1), mirror(p2), mirror(p3), color);
    faces_left.addQuad(mirror(p3), mirror(p2), mirror(p1), mirror(p0), color);
}
