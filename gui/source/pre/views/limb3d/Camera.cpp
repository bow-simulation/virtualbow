#include "Camera.hpp"
#include <algorithm>
#include <cmath>

const float SCENE_MARGIN = 1.05f;    // Initially visible width relative to the size of the scene
const float ZOOM_FACTOR = 0.8f;      // Change of the visible width per step of the mouse wheel
const float TRACKBALL_SIZE = 1.0f;   // Diameter of the ball for rotating with the mouse, relative to the width of the view

Camera::Camera(float sceneSize):
    sceneSize(sceneSize),
    viewWidth(1.0f),
    viewHeight(1.0f)
{
    resetShiftAndZoom();
}

void Camera::setViewSize(int width, int height) {
    viewWidth = std::max(width, 1);
    viewHeight = std::max(height, 1);
}

void Camera::setRotation(const QQuaternion& rotation) {
    this->rotation = rotation;
}

void Camera::resetShiftAndZoom() {
    center = { 0.0f, 0.0f };
    visibleWidth = SCENE_MARGIN*sceneSize;
}

// Rotates like a ball that is turned by dragging a point on its surface (Arcball by Ken Shoemake).
// The quaternion below rotates by twice the angle between the two points. This has the advantage that the result only depends on
// where the mouse started and where it is now. Moving it back to the start therefore always restores the initial rotation.
void Camera::rotate(const QPointF& from, const QPointF& to) {
    QVector3D p0 = trackballPoint(from);
    QVector3D p1 = trackballPoint(to);

    QQuaternion change(QVector3D::dotProduct(p0, p1), QVector3D::crossProduct(p0, p1));
    rotation = (change*rotation).normalized();    // Normalize to prevent rounding errors from adding up
}

void Camera::shift(const QPointF& from, const QPointF& to) {
    center -= visibleWidth*(viewCoordinates(to) - viewCoordinates(from));
}

// Changes the visible section such that the point under the mouse stays in place
void Camera::zoom(const QPointF& position, float steps) {
    float previousWidth = visibleWidth;
    visibleWidth *= std::pow(ZOOM_FACTOR, steps);
    center += (previousWidth - visibleWidth)*viewCoordinates(position);
}

QMatrix4x4 Camera::rotationMatrix() const {
    return QMatrix4x4(rotation.toRotationMatrix());
}

QMatrix4x4 Camera::projectionMatrix() const {
    float dx = 0.5f*visibleWidth;
    float dy = 0.5f*visibleWidth*viewHeight/viewWidth;

    // The visible depth ranges from one scene size in front of the origin to one behind it, which is enough for any rotation
    QMatrix4x4 matrix;
    matrix.ortho(center.x() - dx, center.x() + dx, center.y() - dy, center.y() + dy, -sceneSize, sceneSize);
    return matrix;
}

float Camera::pixelSize() const {
    return visibleWidth/viewWidth;
}

// Position relative to the center of the view with y pointing up, in multiples of the view's width
QVector2D Camera::viewCoordinates(const QPointF& position) const {
    return {
        (float(position.x()) - 0.5f*viewWidth)/viewWidth,
        (0.5f*viewHeight - float(position.y()))/viewWidth
    };
}

// Point (unit vector) on the ball that is turned by the mouse. Towards its edge the ball continues as a hyperbolic surface, so that
// every position in the view belongs to a point. Dragging there also rotates around the viewing direction.
QVector3D Camera::trackballPoint(const QPointF& position) const {
    QVector2D point = 2.0f/TRACKBALL_SIZE*viewCoordinates(position);    // Relative to the radius of the ball
    float r2 = point.lengthSquared();
    float z = (r2 < 0.5f) ? std::sqrt(1.0f - r2) : 0.5f/std::sqrt(r2);

    return QVector3D(point, z).normalized();
}
