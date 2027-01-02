#include "ProfileCurve.hpp"
#include "solver/BowResult.hpp"
#include <QOpenGLShaderProgram>
#include <QOpenGLContext>
#include <QOpenGLFunctions>
#include <QVector3D>
#include <QColor>
#include <algorithm>
#include <array>
#include <cmath>

// Line widths in pixels
const float CURVE_WIDTH = 2.0f;
const float SEGMENT_WIDTH = 2.0f;
const float OUTLINE_WIDTH = 2.0f;

const float DOT_RADIUS = 3.0f;    // In pixels
const float AREA_OPACITY = 0.2f;

// Point of the profile curve at a cross section
static QVector3D curvePoint(const LimbInfo& geometry, size_t section) {
    auto [x, y, phi] = geometry.position_eval[section];
    return QVector3D(x, y, 0.0f);
}

// Cross sections at the start and end of a segment. These are the closest ones that are available, which are close enough to each other for
// the exact position not to matter.
static std::pair<size_t, size_t> segmentSections(const LimbInfo& geometry, int segment) {
    auto closestSection = [&](double position) -> size_t {
        auto distance = [&](double length) { return std::abs(length - position); };
        return std::ranges::min_element(geometry.length, {}, distance) - geometry.length.begin();
    };

    return { closestSection(geometry.segment_bounds[segment]), closestSection(geometry.segment_bounds[segment + 1]) };
}

static std::set<size_t> findSections(const LimbInfo& geometry, bool profileSelected, const QList<int>& selectedSegments) {
    std::set<size_t> sections;
    if(profileSelected) {
        sections.insert({ 0, geometry.length.size() - 1 });
    }

    for(int segment: selectedSegments) {
        auto [start, end] = segmentSections(geometry, segment);
        sections.insert({ start, end });
    }

    return sections;
}

static Mesh createCurve(const LimbInfo& geometry, const QColor& color) {
    Mesh mesh(GL_LINE_STRIP);
    for(size_t i = 0; i < geometry.length.size(); ++i) {
        mesh.addVertex(curvePoint(geometry, i), QVector3D(), color, geometry.length[i]);
    }

    return mesh;
}

static Mesh createSegments(const LimbInfo& geometry, const QList<int>& selectedSegments, const QColor& color) {
    Mesh mesh(GL_LINES);
    for(int segment: selectedSegments) {
        auto [start, end] = segmentSections(geometry, segment);
        for(size_t i = start; i < end; ++i) {
            mesh.addLine(curvePoint(geometry, i), curvePoint(geometry, i + 1), color);
        }
    }

    return mesh;
}

// Corners of a cross section in the order in which they are connected
static std::array<QVector3D, 4> sectionCorners(const LimbInfo& geometry, size_t section) {
    double phi = geometry.position_eval[section][2];
    QVector3D center = curvePoint(geometry, section);
    QVector3D across(0.0f, 0.0f, 0.5*geometry.width[section]);
    QVector3D normal(-std::sin(phi), std::cos(phi), 0.0f);

    QVector3D back = center + geometry.bounds[section].front()*normal;
    QVector3D belly = center + geometry.bounds[section].back()*normal;
    return {{ back - across, back + across, belly + across, belly - across }};
}

static Mesh createOutlines(const LimbInfo& geometry, const std::set<size_t>& sections, const QColor& color) {
    Mesh mesh(GL_LINES);
    for(size_t section: sections) {
        auto corners = sectionCorners(geometry, section);
        for(size_t i = 0; i < 4; ++i) {
            mesh.addLine(corners[i], corners[(i + 1) % 4], color);
        }
    }

    return mesh;
}

static Mesh createAreas(const LimbInfo& geometry, const std::set<size_t>& sections, const QColor& color) {
    Mesh mesh(GL_QUADS);
    for(size_t section: sections) {
        // Once for each side, because only the faces towards the viewer are drawn
        auto [p0, p1, p2, p3] = sectionCorners(geometry, section);
        mesh.addQuad(p0, p1, p2, p3, color);
        mesh.addQuad(p3, p2, p1, p0, color);
    }

    return mesh;
}

// Creates a disc around the origin that faces the viewer
static Mesh createDot(const QColor& color) {
    const int N_SEGMENTS = 24;
    auto pointOnCircle = [&](int i) {
        float angle = 2.0*M_PI*i/N_SEGMENTS;
        return QVector3D(DOT_RADIUS*std::cos(angle), DOT_RADIUS*std::sin(angle), 0.0f);
    };

    Mesh mesh(GL_TRIANGLES);
    for(int i = 0; i < N_SEGMENTS; ++i) {
        mesh.addTriangle(QVector3D(), pointOnCircle(i), pointOnCircle(i + 1), color);
    }

    return mesh;
}

ProfileCurve::ProfileCurve(const LimbInfo& geometry, bool profileSelected, const QList<int>& selectedSegments, const QColor& color):
    sections(findSections(geometry, profileSelected, selectedSegments)),
    curve(createCurve(geometry, color)),
    segments(createSegments(geometry, selectedSegments, color)),
    outlines(createOutlines(geometry, sections, color)),
    areas(createAreas(geometry, sections, color)),
    dot(createDot(color))
{
    for(size_t section: sections) {
        dotPositions.push_back(curvePoint(geometry, section));
    }
}

void ProfileCurve::draw(QOpenGLShaderProgram* lineShader, QOpenGLShaderProgram* colorShader, const QMatrix4x4& transformation, float pixelSize, float pixelRatio) {
    QOpenGLFunctions* gl = QOpenGLContext::currentContext()->functions();

    lineShader->bind();
    lineShader->setUniformValue("transformation", transformation);
    lineShader->setUniformValue("pixelSize", pixelSize);
    lineShader->release();

    colorShader->bind();
    colorShader->setUniformValue("transformation", transformation);
    colorShader->release();

    // Areas first, so that they don't tint the lines
    gl->glEnable(GL_BLEND);
    gl->glBlendColor(0.0f, 0.0f, 0.0f, AREA_OPACITY);
    gl->glBlendFunc(GL_CONSTANT_ALPHA, GL_ONE_MINUS_CONSTANT_ALPHA);
    areas.draw(colorShader);
    gl->glDisable(GL_BLEND);
    gl->glBlendFunc(GL_ONE, GL_ZERO);

    gl->glLineWidth(OUTLINE_WIDTH*pixelRatio);
    outlines.draw(colorShader);

    gl->glLineWidth(CURVE_WIDTH*pixelRatio);
    curve.draw(lineShader);

    gl->glLineWidth(SEGMENT_WIDTH*pixelRatio);
    segments.draw(colorShader);

    // Place the dot without the rotation and scale of the geometry, so that it always faces the viewer and has the same size
    for(const QVector3D& position: dotPositions) {
        QMatrix4x4 placement;
        placement.translate(transformation.map(position));
        placement.scale(pixelSize*transformation.row(0).toVector3D().length(), pixelSize*transformation.row(1).toVector3D().length());

        colorShader->bind();
        colorShader->setUniformValue("transformation", placement);
        colorShader->release();
        dot.draw(colorShader);
    }
}
