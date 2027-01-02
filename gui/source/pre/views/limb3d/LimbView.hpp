#pragma once
#include "Camera.hpp"
#include <QOpenGLWidget>
#include <QOpenGLExtraFunctions>
#include <QVector3D>
#include <QList>
#include <memory>
#include <vector>

class ViewModel;
class InputData;
class MaterialLegend;
class Axes;
class ProfileCurve;
class QOpenGLShaderProgram;
class QLabel;
class Model;
class Document;
class Selection;

class LimbView: public QOpenGLWidget, protected QOpenGLExtraFunctions
{
private:
    const QColor BACKGROUND_COLOR_1 = QColor::fromHsv(200, 30, 90);
    const QColor BACKGROUND_COLOR_2 = QColor::fromHsv(200, 30, 190);

    const float SCENE_SIZE = 1.0f;    // The geometry is scaled to this size
    const QVector3D LIGHT_POSITION = { 0.0f, 5.0f, 10.0f };
    const QVector3D LIGHT_COLOR = { 1.0f, 1.0f, 1.0f };

    const float MATERIAL_AMBIENT_STRENGTH = 0.3f;
    const float MATERIAL_DIFFUSE_STRENGTH = 0.8f;
    const float MATERIAL_SPECULAR_STRENGTH = 0.2f;
    const float MATERIAL_SHININESS = 32.0f;

    // Edges of the selected parts, width in pixels
    const float EDGE_WIDTH = 2.0f;
    const float HIDDEN_EDGE_WIDTH = 1.0f;
    const float HIDDEN_EDGE_OPACITY = 0.35f;

    // Surface of the profile curve when the layers are selected
    const float SURFACE_OPACITY = 0.2f;
    const float HIDDEN_SURFACE_OPACITY = 0.07f;

    const QQuaternion ROTATION_PROFILE = QQuaternion();
    const QQuaternion ROTATION_TOP = QQuaternion::fromAxisAndAngle(1.0f, 0.0f, 0.0f, 90.0f);
    const QQuaternion ROTATION_3D = QQuaternion::fromAxisAndAngle(1.0f, 0.0f, 0.0f, 31.0f)
                                   *QQuaternion::fromAxisAndAngle(0.0f, 1.0f, 0.0f, -28.0f);    // Trimetric view

public:
    LimbView(Document* document, Selection* selection);
    ~LimbView() override;
    void updateView();
    void exportImage();

    void viewProfile();
    void viewTop();
    void view3D();
    void viewSymmetric(bool checked);
    void viewFit();

private:
    void initializeGL() override;
    void resizeGL(int width, int height) override;
    void paintGL() override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void wheelEvent(QWheelEvent* event) override;

    void createBackground();
    void updateSelection();
    std::vector<QColor> layerColors() const;
    QList<int> highlightedLayers() const;

    Document* document;
    Selection* selection;
    MaterialLegend* materialLegend;
    QLabel* errorLabel;

    Camera camera;
    QPointF mouse_pos;
    bool symmetry;

    // OpenGL
    QOpenGLShaderProgram* color_shader;    // Plain colors without lighting
    QOpenGLShaderProgram* model_shader;    // With lighting
    QOpenGLShaderProgram* line_shader;     // Lines with a dash-dot pattern

    unsigned background_seed;
    std::unique_ptr<Model> background;
    std::unique_ptr<Model> limb_right;
    std::unique_ptr<Model> limb_left;
    std::unique_ptr<Model> edges_right;
    std::unique_ptr<Model> edges_left;
    std::unique_ptr<Model> surface_right;
    std::unique_ptr<Model> surface_left;
    std::unique_ptr<ProfileCurve> profile_curve;    // Only present if the profile, any of its segments or the layers are selected
    std::unique_ptr<Axes> axes;
};
