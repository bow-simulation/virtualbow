#pragma once
#include <QMatrix4x4>
#include <QQuaternion>
#include <QVector2D>
#include <QVector3D>
#include <QPointF>

// Camera of the 3d view, which is controlled with the mouse. It looks along the negative z-axis and uses a parallel projection, so it
// has a direction but no position. The camera itself never turns, instead rotationMatrix() has to be applied to the objects in the scene.
// This way the light keeps its direction relative to the viewer. Mouse positions are in pixels, relative to the top left corner of the view.

class Camera {
public:
    explicit Camera(float sceneSize);    // Size (diameter) of the scene, which is expected to be centered around the origin

    void setViewSize(int width, int height);    // Size of the view in pixels
    void setRotation(const QQuaternion& rotation);
    void resetShiftAndZoom();

    void rotate(const QPointF& from, const QPointF& to);     // Mouse was dragged between two positions in order to rotate
    void shift(const QPointF& from, const QPointF& to);      // Mouse was dragged between two positions in order to shift
    void zoom(const QPointF& position, float steps);         // Mouse wheel was turned at a position, positive steps zoom in

    QMatrix4x4 rotationMatrix() const;
    QMatrix4x4 projectionMatrix() const;
    float pixelSize() const;    // Size of a pixel of the view within the scene

private:
    QVector2D viewCoordinates(const QPointF& position) const;
    QVector3D trackballPoint(const QPointF& position) const;

    float sceneSize;
    float viewWidth;
    float viewHeight;

    QQuaternion rotation;
    QVector2D center;       // Point that is shown in the center of the view
    float visibleWidth;     // Section that fits into the width of the view
};
