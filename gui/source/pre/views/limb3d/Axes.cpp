#include "Axes.hpp"
#include <QOpenGLShaderProgram>
#include <QVector2D>
#include <QColor>
#include <QLineF>
#include <QList>
#include <cmath>

const QColor COLOR = Qt::white;

// Dimensions in pixels
const float ARROW_LENGTH = 45.0f;
const float SHAFT_RADIUS = 1.25f;
const float TIP_LENGTH = 14.0f;
const float TIP_RADIUS = 4.5f;
const float LETTER_WIDTH = 7.0f;
const float LETTER_HEIGHT = 9.0f;
const float LETTER_STROKE = 1.75f;
const float LETTER_DISTANCE = 11.0f;    // From the tip of the arrow to the center of the letter

const std::array<QVector3D, 3> AXIS_DIRECTIONS = {{ {1.0f, 0.0f, 0.0f}, {0.0f, 1.0f, 0.0f}, {0.0f, 0.0f, 1.0f} }};

// Strokes of the letters relative to their size. They are simple enough that no text rendering is needed.
const QList<QLineF> LETTER_X = {{-0.5, 0.5, 0.5, -0.5}, {-0.5, -0.5, 0.5, 0.5}};
const QList<QLineF> LETTER_Y = {{-0.5, 0.7, 0.0, -0.3}, {-0.2, -0.7, 0.5, 0.7}};
const QList<QLineF> LETTER_Z = {{-0.5, 0.5, 0.5, 0.5}, {0.5, 0.5, -0.5, -0.5}, {-0.5, -0.5, 0.5, -0.5}};

// Creates the arrows by revolving their outline around each of the axes
static Mesh createArrows() {
    const int N_SEGMENTS = 24;
    const std::array<QVector2D, 5> OUTLINE = {{    // Position along the axis and radius
        {-SHAFT_RADIUS, 0.0f},
        {-SHAFT_RADIUS, SHAFT_RADIUS},
        {ARROW_LENGTH - TIP_LENGTH, SHAFT_RADIUS},
        {ARROW_LENGTH - TIP_LENGTH, TIP_RADIUS},
        {ARROW_LENGTH, 0.0f}
    }};

    Mesh mesh(GL_QUADS);
    for(int iAxis = 0; iAxis < 3; ++iAxis) {
        auto pointOnArrow = [&](size_t iOutline, int iSegment) {
            float angle = 2.0*M_PI*iSegment/N_SEGMENTS;
            QVector3D radial = std::cos(angle)*AXIS_DIRECTIONS[(iAxis + 1) % 3] + std::sin(angle)*AXIS_DIRECTIONS[(iAxis + 2) % 3];
            return OUTLINE[iOutline].x()*AXIS_DIRECTIONS[iAxis] + OUTLINE[iOutline].y()*radial;
        };

        for(size_t i = 0; i < OUTLINE.size() - 1; ++i) {
            for(int j = 0; j < N_SEGMENTS; ++j) {
                mesh.addQuad(pointOnArrow(i, j), pointOnArrow(i, j + 1), pointOnArrow(i + 1, j + 1), pointOnArrow(i + 1, j), COLOR);
            }
        }
    }

    return mesh;
}

// Creates a letter that is centered around the origin and faces the viewer
static Mesh createLetter(const QList<QLineF>& strokes) {
    Mesh mesh(GL_QUADS);
    for(const QLineF& stroke: strokes) {
        QVector3D p0(LETTER_WIDTH*stroke.x1(), LETTER_HEIGHT*stroke.y1(), 0.0f);
        QVector3D p1(LETTER_WIDTH*stroke.x2(), LETTER_HEIGHT*stroke.y2(), 0.0f);

        QVector3D along = 0.5f*LETTER_STROKE*(p1 - p0).normalized();
        QVector3D across(-along.y(), along.x(), 0.0f);
        mesh.addQuad(p0 - along - across, p1 + along - across, p1 + along + across, p0 - along + across, COLOR);
    }

    return mesh;
}

Axes::Axes():
    arrows(createArrows()),
    letters{{ createLetter(LETTER_X), createLetter(LETTER_Y), createLetter(LETTER_Z) }}
{

}

void Axes::draw(QOpenGLShaderProgram* shader, const QMatrix4x4& rotation) {
    // Origin in the center of the viewport and one unit per pixel
    const float LIMIT = 0.5f*VIEWPORT_SIZE;
    QMatrix4x4 projection;
    projection.ortho(-LIMIT, LIMIT, -LIMIT, LIMIT, -LIMIT, LIMIT);

    auto drawModel = [&](Model& model, const QMatrix4x4& matrix) {
        shader->bind();
        shader->setUniformValue("transformation", projection*matrix);
        shader->release();
        model.draw(shader);
    };

    drawModel(arrows, rotation);

    for(int i = 0; i < 3; ++i) {
        // Place the letter in extension of the arrow. If the arrow points directly at the viewer or away there is no such direction,
        // in this case the letter is placed opposite to the other two arrows. They also have a small influence otherwise, for a smooth transition.
        QVector3D position = rotation.map(ARROW_LENGTH*AXIS_DIRECTIONS[i]);
        QVector3D others = rotation.map(ARROW_LENGTH*(AXIS_DIRECTIONS[(i + 1) % 3] + AXIS_DIRECTIONS[(i + 2) % 3]));
        QVector2D direction = (position - 0.2f*others).toVector2D().normalized();
        position += LETTER_DISTANCE*QVector3D(direction);

        QMatrix4x4 translation;
        translation.translate(position);
        drawModel(letters[i], translation);
    }
}
