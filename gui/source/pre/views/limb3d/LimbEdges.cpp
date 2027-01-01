#include "LimbEdges.hpp"
#include "solver/BowResult.hpp"
#include <QVector3D>
#include <QColor>
#include <algorithm>
#include <cmath>

LimbEdges::LimbEdges(const LimbInfo& geometry, const QList<int>& layers, const QList<int>& profileSegments, const QColor& color)
    : lines_right(GL_LINES),
      lines_left(GL_LINES)
{
    // Layers cover the whole length of the limb
    for(int i: layers) {
        addBody(geometry, 0, geometry.length.size() - 1, i, i + 1, color);
    }

    // Profile segments cover all layers. They start and end at the closest cross sections, which are close enough to each other for the
    // exact position not to matter.
    auto closestSection = [&](double position) {
        auto distance = [&](double length) { return std::abs(length - position); };
        return std::ranges::min_element(geometry.length, {}, distance) - geometry.length.begin();
    };

    for(int i: profileSegments) {
        addBody(geometry, closestSection(geometry.segment_bounds[i]), closestSection(geometry.segment_bounds[i + 1]), 0, geometry.heights[0].size(), color);
    }
}

void LimbEdges::addProfile(const LimbInfo& geometry, const QColor& color) {
    // Point on the left (-1) or right (1) side of a cross section
    auto point = [&](size_t section, int side) {
        auto [x, y, phi] = geometry.position_eval[section];
        return QVector3D(x, y, 0.5*side*geometry.width[section]);
    };

    size_t last = geometry.length.size() - 1;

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

void LimbEdges::addBody(const LimbInfo& geometry, size_t sectionStart, size_t sectionEnd, size_t boundaryStart, size_t boundaryEnd, const QColor& color) {
    // Point on the left (-1) or right (1) side of a cross section
    auto point = [&](size_t section, size_t boundary, int side) {
        auto [x, y, phi] = geometry.position_eval[section];
        double h = geometry.bounds[section][boundary];
        return QVector3D(x - h*std::sin(phi), y + h*std::cos(phi), 0.5*side*geometry.width[section]);
    };

    // Four edges along the limb
    for(size_t boundary: {boundaryStart, boundaryEnd}) {
        for(int side: {-1, 1}) {
            for(size_t i = sectionStart; i < sectionEnd; ++i) {
                addLine(point(i, boundary, side), point(i + 1, boundary, side), color);
            }
        }
    }

    // Rectangles at the start and end
    for(size_t section: {sectionStart, sectionEnd}) {
        addLine(point(section, boundaryStart, -1), point(section, boundaryStart, 1), color);
        addLine(point(section, boundaryStart, 1), point(section, boundaryEnd, 1), color);
        addLine(point(section, boundaryEnd, 1), point(section, boundaryEnd, -1), color);
        addLine(point(section, boundaryEnd, -1), point(section, boundaryStart, -1), color);
    }
}

// Adds a line to the right limb and its mirror image to the left one
void LimbEdges::addLine(const QVector3D& p0, const QVector3D& p1, const QColor& color) {
    lines_right.addLine(p0, p1, color);
    lines_left.addLine({-p0.x(), p0.y(), p0.z()}, {-p1.x(), p1.y(), p1.z()}, color);
}
