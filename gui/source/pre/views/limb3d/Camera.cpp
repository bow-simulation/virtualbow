#include "Camera.hpp"
#include <algorithm>
#include <cmath>

const float SCENE_MARGIN = 1.05f;    // Initially visible width relative to the size of the scene
const float ZOOM_FACTOR = 0.8f;      // Change of the visible width per step of the mouse wheel
const float ROTATION_SPEED = 180.0f; // Degrees per mouse movement across the whole width of the view
const float MAX_TILT = 90.0f;        // Limit in degrees for rotating with the mouse, prevents the scene from turning upside down

Camera::Camera(float sceneSize):
    sceneSize(sceneSize),
    viewWidth(1.0f),
    viewHeight(1.0f),
    turn(0.0f),
    tilt(0.0f)
{
    resetShiftAndZoom();
}

void Camera::setViewSize(int width, int height) {
    viewWidth = std::max(width, 1);
    viewHeight = std::max(height, 1);
}

void Camera::setRotation(float turn, float tilt) {
    this->turn = turn;
    this->tilt = tilt;
}

void Camera::resetShiftAndZoom() {
    center = { 0.0f, 0.0f };
    visibleWidth = SCENE_MARGIN*sceneSize;
}

// Horizontal movements turn the scene, vertical ones tilt it
void Camera::rotate(const QPointF& from, const QPointF& to) {
    QVector2D angles = ROTATION_SPEED*(viewCoordinates(to) - viewCoordinates(from));
    turn += angles.x();
    tilt = std::clamp(tilt - angles.y(), -MAX_TILT, MAX_TILT);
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
    QMatrix4x4 matrix;
    matrix.rotate(tilt, 1.0f, 0.0f, 0.0f);
    matrix.rotate(turn, 0.0f, 1.0f, 0.0f);
    return matrix;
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
