#include "LimbView.hpp"
#include "LimbMesh.hpp"
#include "LimbEdges.hpp"
#include "ProfileCurve.hpp"
#include "Axes.hpp"
#include "MaterialLegend.hpp"
#include "ErrorLabel.hpp"
#include "OpenGLUtils.hpp"
#include "pre/models/Document.hpp"
#include "pre/models/Selection.hpp"
#include "pre/utils/ColorConversion.hpp"
#include "Language.hpp"
#include "Colors.hpp"
#include "solver/BowModel.hpp"
#include "AppInfo.hpp"
#include <QOpenGLShaderProgram>
#include <QMouseEvent>
#include <QCoreApplication>
#include <QToolButton>
#include <QPushButton>
#include <QHBoxLayout>
#include <QFrame>
#include <QLabel>
#include <QDate>
#include <QMenu>
#include <QFileDialog>
#include <QMessageBox>
#include <QPixmap>
#include <QPainter>
#include <algorithm>

LimbView::LimbView(Document* document, Selection* selection):
    document(document),
    selection(selection),
    materialLegend(new MaterialLegend()),
    camera(SCENE_SIZE),
    color_shader(nullptr),
    model_shader(nullptr),
    line_shader(nullptr),
    background_seed(std::time(nullptr))
{
    // Anti aliasing
    QSurfaceFormat format = QSurfaceFormat::defaultFormat();
    format.setSamples(8);
    setFormat(format);

    const QSize BUTTON_SIZE = {34, 34};
    const QString BUTTON_STYLE = "QToolButton { background-color: rgba(220, 220, 220, 200); border-radius: 5px; }"
                                 "QToolButton:pressed { background-color: rgba(150, 150, 150, 200); }"
                                 "QToolButton:checked { background-color: rgba(150, 150, 150, 200); }";

    const QString BUTTON_FRAME_STYLE = "QFrame { background-color: rgba(38, 38, 38, 100); border-radius: 8px }";

    auto bt_view_3d = new QToolButton();
    QObject::connect(bt_view_3d, &QPushButton::clicked, this, &LimbView::view3D);
    bt_view_3d->setIcon(QIcon(":/icons/view-3d"));
    bt_view_3d->setToolTip(Tooltips::ViewDefault);
    bt_view_3d->setIconSize(BUTTON_SIZE);
    bt_view_3d->setStyleSheet(BUTTON_STYLE);

    auto bt_view_profile = new QToolButton();
    QObject::connect(bt_view_profile, &QPushButton::clicked, this, &LimbView::viewProfile);
    bt_view_profile->setIcon(QIcon(":/icons/view-profile"));
    bt_view_profile->setToolTip(Tooltips::ViewProfile);
    bt_view_profile->setIconSize(BUTTON_SIZE);
    bt_view_profile->setStyleSheet(BUTTON_STYLE);

    auto bt_view_top = new QToolButton();
    QObject::connect(bt_view_top, &QPushButton::clicked, this, &LimbView::viewTop);
    bt_view_top->setIcon(QIcon(":/icons/view-top"));
    bt_view_top->setToolTip(Tooltips::ViewBack);
    bt_view_top->setIconSize(BUTTON_SIZE);
    bt_view_top->setStyleSheet(BUTTON_STYLE);

    auto bt_view_fit = new QToolButton();
    QObject::connect(bt_view_fit, &QPushButton::clicked, this, &LimbView::viewFit);
    bt_view_fit->setIcon(QIcon(":/icons/view-fit"));
    bt_view_fit->setToolTip(Tooltips::ViewReset);
    bt_view_fit->setIconSize(BUTTON_SIZE);
    bt_view_fit->setStyleSheet(BUTTON_STYLE);

    auto bt_view_symmetric = new QToolButton();
    QObject::connect(bt_view_symmetric, &QToolButton::toggled, this, &LimbView::viewSymmetric);
    bt_view_symmetric->setIcon(QIcon(":/icons/view-symmetric"));
    bt_view_symmetric->setToolTip(Tooltips::ViewSymmetric);
    bt_view_symmetric->setIconSize(BUTTON_SIZE);
    bt_view_symmetric->setStyleSheet(BUTTON_STYLE);
    bt_view_symmetric->setCheckable(true);

    auto buttonBox = new QHBoxLayout();
    buttonBox->setSpacing(12);
    buttonBox->setContentsMargins(12, 8, 12, 8);
    buttonBox->addWidget(bt_view_3d);
    buttonBox->addWidget(bt_view_profile);
    buttonBox->addWidget(bt_view_top);
    buttonBox->addWidget(bt_view_fit);
    buttonBox->addWidget(bt_view_symmetric);

    auto buttonFrame = new QFrame();
    buttonFrame->setLayout(buttonBox);
    buttonFrame->setStyleSheet(BUTTON_FRAME_STYLE);

    errorLabel = new ErrorLabel();

    auto infoLabel = new QLabel("<font color=\"white\" size=\"7\">Virtual<strong>Bow</strong></font><br>"
                                "<font color=\"white\" size=\"3\">Noncommercial | v" + QString(AppInfo::APPLICATION_VERSION) + "</font>");
    infoLabel->setAlignment(Qt::AlignRight);

    auto hbox = new QHBoxLayout();
    hbox->addWidget(materialLegend, 1, Qt::AlignTop);
    hbox->addWidget(errorLabel, 0, Qt::AlignCenter);
    hbox->addWidget(infoLabel, 1, Qt::AlignTop);

    auto vbox = new QVBoxLayout();
    hbox->setContentsMargins(10, 5, 10, 5);
    vbox->addLayout(hbox, 1);
    vbox->addWidget(buttonFrame, 0, Qt::AlignCenter);
    setLayout(vbox);

    // Context menu
    auto action_export = new QAction("Export as Image...", this);
    QObject::connect(action_export, &QAction::triggered, this, &LimbView::exportImage);

    auto menu = new QMenu(this);
    menu->addAction(action_export);

    this->setContextMenuPolicy(Qt::CustomContextMenu);
    QObject::connect(this, &QOpenGLWidget::customContextMenuRequested, [=, this](QPoint pos) {
        menu->exec(this->mapToGlobal(pos));
    });

    // Initialize view parameters
    viewSymmetric(false);
    view3D();

    // A newly opened document starts with the default view
    QObject::connect(document, &Document::opened, this, &LimbView::view3D);

    // Navigation, buttons and context menu are only available if a bow is present
    setEnabled(document->hasBow());
    QObject::connect(document, &Document::hasBowChanged, this, &QWidget::setEnabled);

    // Update on changes to the geometry or selection and once initially
    QObject::connect(document, &Document::geometryChanged, this, &LimbView::updateView);
    QObject::connect(selection, &Selection::selectionChanged, this, &LimbView::updateSelection);
    updateView();
}

LimbView::~LimbView() {
    // Deleting the models requires the OpenGL context to be current
    makeCurrent();
    background = nullptr;
    limb_right = nullptr;
    limb_left = nullptr;
    edges_right = nullptr;
    edges_left = nullptr;
    surface_right = nullptr;
    surface_left = nullptr;
    profile_curve = nullptr;
    axes = nullptr;
    doneCurrent();
}

void LimbView::updateView() {
    // The bow data and its geometry don't match while the geometry is outdated, e.g. in their number of layers.
    // Nothing to do in this case, since the view is updated again as soon as the new geometry is available.
    if(document->isGeometryOutdated()) {
        return;
    }

    if(document->hasError()) {
        errorLabel->setText(document->getError());
        errorLabel->setVisible(true);
    }
    else {
        errorLabel->setText("");
        errorLabel->setVisible(false);
    }

    if(document->hasBow()) {
        makeCurrent();    // For deleting the previous models
        if(document->hasGeometry()) {
            LimbMesh mesh(document->getGeometry(), layerColors());
            limb_right = std::make_unique<Model>(mesh.faces_right);
            limb_left = std::make_unique<Model>(mesh.faces_left);
        }
        else {
            limb_right = nullptr;
            limb_left = nullptr;
        }
        doneCurrent();
    }

    updateSelection();
}

// Updates everything that depends on the selection. Leaves the limb itself as it is, because its faces don't change.
void LimbView::updateSelection() {
    // Nothing to do while the geometry is outdated, for the same reason as in updateView()
    if(document->isGeometryOutdated()) {
        return;
    }

    if(document->hasBow()) {
        materialLegend->setData(document->getBow().section, selection->selectedRows(ItemType::MATERIAL));

        makeCurrent();    // For deleting the previous models
        profile_curve = nullptr;
        if(document->hasGeometry()) {
            bool profile = selection->selectedItems().contains(SelectedItem{ItemType::TOPLEVEL, TopLevelItem::PROFILE});
            bool layers = selection->selectedItems().contains(SelectedItem{ItemType::TOPLEVEL, TopLevelItem::LAYERS});
            QList<int> segments = selection->selectedRows(ItemType::SEGMENT);

            LimbEdges edges(document->getGeometry(), highlightedLayers(), SELECTION_COLOR);
            if(layers) {
                edges.addProfile(document->getGeometry(), SELECTION_COLOR);
            }

            if(profile || layers || !segments.isEmpty()) {
                profile_curve = std::make_unique<ProfileCurve>(document->getGeometry(), profile, segments, SELECTION_COLOR);
                for(size_t section: profile_curve->getSections()) {
                    edges.addSection(document->getGeometry(), section, SELECTION_COLOR);
                }
            }

            edges_right = std::make_unique<Model>(edges.lines_right);
            edges_left = std::make_unique<Model>(edges.lines_left);
            surface_right = std::make_unique<Model>(edges.faces_right);
            surface_left = std::make_unique<Model>(edges.faces_left);
        }
        else {
            edges_right = nullptr;
            edges_left = nullptr;
            surface_right = nullptr;
            surface_left = nullptr;
        }
        doneCurrent();
    }

    update();
}

// Colors of the layers according to their materials
std::vector<QColor> LimbView::layerColors() const {
    const auto& section = document->getBow().section;
    std::vector<QColor> colors;

    for(const Layer& layer: section.layers) {
        auto material = std::ranges::find(section.materials, layer.material, &Material::name);
        colors.push_back(material != section.materials.end() ? toQColor(material->color) : QColor());
    }

    return colors;
}

// Indices of the layers to be shown as selected, which is the case if either they or their material are selected
QList<int> LimbView::highlightedLayers() const {
    const auto& section = document->getBow().section;
    QList<int> indices;

    for(int i = 0; i < section.layers.size(); ++i) {
        bool selected = std::ranges::any_of(selection->selectedItems(), [&](const SelectedItem& item) {
            return (item.type == ItemType::LAYER && item.row == i)
                || (item.type == ItemType::MATERIAL && section.materials[item.row].name == section.layers[i].material);
        });

        if(selected) {
            indices.append(i);
        }
    }

    return indices;
}

void LimbView::exportImage() {
    const char* PNG_FILE = "PNG image (*.png)";
    const char* JPG_FILE = "JPG image (*.jpg)";
    const char* BMP_FILE = "BMP image (*.bmp)";

    QFileDialog dialog(this);
    dialog.setAcceptMode(QFileDialog::AcceptSave);
    dialog.setNameFilters({PNG_FILE, JPG_FILE, BMP_FILE});
    dialog.selectFile("Export");

    // Todo: Is there a better way to connect default suffix to the selected name filter?
    // TODO: filterSelected is not triggered on some desktops (Linux/Cinnamon for example)
    QObject::connect(&dialog, &QFileDialog::filterSelected, [&](const QString &filter) {
        if(filter == PNG_FILE) {
            dialog.setDefaultSuffix(".png");
        }
        else if(filter == JPG_FILE) {
            dialog.setDefaultSuffix(".jpg");
        }
        else if(filter == BMP_FILE) {
            dialog.setDefaultSuffix(".bmp");
        }
    });

    dialog.selectNameFilter(PNG_FILE);
    emit dialog.filterSelected(PNG_FILE);

    if(dialog.exec() == QDialog::Accepted) {
        // Render widget to pixmap
        QPixmap pixmap(size());
        QPainter painter(&pixmap);
        render(&painter);

        // Save pixmap to selected file path
        QString path = dialog.selectedFiles().first();
        if(!pixmap.save(path)) {
            QMessageBox::critical(this, "Error", "Failed to export plot to " + path);
        }
    }
}

void LimbView::viewProfile() {
    camera.setRotation(0.0f, 0.0f);
    viewFit();
}

void LimbView::viewTop() {
    camera.setRotation(0.0f, 90.0f);
    viewFit();
}

void LimbView::view3D() {
    camera.setRotation(-28.0f, 31.0f);    // Trimetric view
    viewFit();
}

void LimbView::viewSymmetric(bool checked) {
    symmetry = checked;
    update();
}

void LimbView::viewFit() {
    camera.resetShiftAndZoom();
    update();
}

void LimbView::initializeGL() {
    initializeOpenGLFunctions();

    // OpenGL configuration

    glEnable(GL_DEPTH_TEST);
    glEnable(GL_CULL_FACE);
    glLineWidth(1.0f);

    // Shaders

    color_shader = new QOpenGLShaderProgram(this);
    color_shader->addShaderFromSourceFile(QOpenGLShader::Vertex, ":/shaders/ColorShader.vert");
    color_shader->addShaderFromSourceFile(QOpenGLShader::Fragment, ":/shaders/ColorShader.frag");
    color_shader->bindAttributeLocation("modelPosition", 0);
    color_shader->bindAttributeLocation("modelNormal", 1);
    color_shader->bindAttributeLocation("modelColor", 2);
    color_shader->link();

    model_shader = new QOpenGLShaderProgram(this);
    model_shader->addShaderFromSourceFile(QOpenGLShader::Vertex, ":/shaders/ModelShader.vert");
    model_shader->addShaderFromSourceFile(QOpenGLShader::Fragment, ":/shaders/ModelShader.frag");
    model_shader->bindAttributeLocation("modelPosition", 0);
    model_shader->bindAttributeLocation("modelNormal", 1);
    model_shader->bindAttributeLocation("modelColor", 2);
    model_shader->link();

    model_shader->bind();
    model_shader->setUniformValue("lightPosition", LIGHT_POSITION);
    model_shader->setUniformValue("lightColor", LIGHT_COLOR);
    model_shader->setUniformValue("ambientStrength", MATERIAL_AMBIENT_STRENGTH);
    model_shader->setUniformValue("diffuseStrength", MATERIAL_DIFFUSE_STRENGTH);
    model_shader->setUniformValue("specularStrength", MATERIAL_SPECULAR_STRENGTH);
    model_shader->setUniformValue("materialShininess", MATERIAL_SHININESS);
    model_shader->release();

    line_shader = new QOpenGLShaderProgram(this);
    line_shader->addShaderFromSourceFile(QOpenGLShader::Vertex, ":/shaders/LineShader.vert");
    line_shader->addShaderFromSourceFile(QOpenGLShader::Fragment, ":/shaders/LineShader.frag");
    line_shader->bindAttributeLocation("modelPosition", 0);
    line_shader->bindAttributeLocation("modelColor", 2);
    line_shader->bindAttributeLocation("modelDistance", 3);
    line_shader->link();

    // Models

    createBackground();
    axes = std::make_unique<Axes>();
}

void LimbView::resizeGL(int width, int height) {
    camera.setViewSize(width, height);
    createBackground();
}

// Has to be called again when the size of the view changes, because parts of the background depend on its aspect ratio
void LimbView::createBackground() {
    Mesh background_mesh(GL_QUADS);
    background_mesh.addVertex({ 1.0f,  1.0f, 0.0f }, { 0.0f, 0.0f, 0.0f }, BACKGROUND_COLOR_1);
    background_mesh.addVertex({-1.0f,  1.0f, 0.0f }, { 0.0f, 0.0f, 0.0f }, BACKGROUND_COLOR_1);
    background_mesh.addVertex({-1.0f, -1.0f, 0.0f }, { 0.0f, 0.0f, 0.0f }, BACKGROUND_COLOR_2);
    background_mesh.addVertex({ 1.0f, -1.0f, 0.0f }, { 0.0f, 0.0f, 0.0f }, BACKGROUND_COLOR_2);

    QDate date = QDate::currentDate();
    if(date.month() == 12 && (date.day() == 24 || date.day() == 25 || date.day() == 26)) {
        auto create_star = [&](float x0, float y0, float r, float R, float alpha, unsigned n, const QColor& color) {
            float ratio = float(this->width())/float(this->height());
            float beta = 2.0*M_PI/n;
            float z0 = -0.1;
            for(unsigned i = 0; i < n; ++i) {
                float phi = alpha + i*beta;
                QVector3D p0(x0, y0, z0);
                QVector3D p1(x0 - r*sin(phi - beta/2), y0 + ratio*r*cos(phi - beta/2), z0);
                QVector3D p2(x0 - R*sin(phi), y0 + ratio*R*cos(phi), z0);
                QVector3D p3(x0 - r*sin(phi + beta/2), y0 + ratio*r*cos(phi + beta/2), z0);
                background_mesh.addQuad(p0, p1, p2, p3, color);
            }
        };

        srand(background_seed);
        auto random_in_range = [](float lower, float upper) {
            return lower + static_cast<float>(rand())/static_cast<float>(RAND_MAX/(upper - lower));
        };

        for(unsigned i = 0; i < 30; ++i) {
            float x = random_in_range(-1.0f, 1.0f);
            float y = random_in_range(-1.0f, 1.0f);
            float r = random_in_range(0.001f, 0.005f);
            create_star(x, y, r, 3.0*r, 0.0, 5, BACKGROUND_COLOR_2);
        }
    }

    background = std::make_unique<Model>(background_mesh);
}

void LimbView::paintGL() {
    // Draw background, without depth so that everything else is in front of it
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    glDisable(GL_DEPTH_TEST);
    color_shader->bind();
    color_shader->setUniformValue("transformation", QMatrix4x4());
    color_shader->release();
    background->draw(color_shader);
    glEnable(GL_DEPTH_TEST);

    // Draw limbs, if available
    if(limb_left != nullptr && limb_right != nullptr) {
        Bounds bounds = limb_right->getBounds();
        if(symmetry) {
            bounds.extend(limb_left->getBounds());
        }

        // Move the center of the geometry to the origin, scale it to the size of the scene and then rotate it
        QMatrix4x4 m_model = camera.rotationMatrix();
        m_model.scale(SCENE_SIZE/bounds.diagonal());
        m_model.translate(-bounds.center());

        model_shader->bind();
        model_shader->setUniformValue("modelMatrix", m_model);
        model_shader->setUniformValue("normalMatrix", m_model.normalMatrix());
        model_shader->setUniformValue("projectionMatrix", camera.projectionMatrix());
        model_shader->release();

        limb_right->draw(model_shader);
        if(symmetry) {
            limb_left->draw(model_shader);
        }

        // Draw edges and surface of the selected parts, slightly closer to the viewer so that they aren't covered by the faces they belong to
        QMatrix4x4 m_shift;
        m_shift.translate(0.0f, 0.0f, 0.75f*EDGE_WIDTH*camera.pixelSize());

        color_shader->bind();
        color_shader->setUniformValue("transformation", camera.projectionMatrix()*m_shift*m_model);
        color_shader->release();

        auto drawSelection = [&](float surface_opacity, float edge_opacity, float edge_width) {
            glBlendColor(0.0f, 0.0f, 0.0f, surface_opacity);
            surface_right->draw(color_shader);
            if(symmetry) {
                surface_left->draw(color_shader);
            }

            glBlendColor(0.0f, 0.0f, 0.0f, edge_opacity);
            glLineWidth(edge_width*devicePixelRatio());
            edges_right->draw(color_shader);
            if(symmetry) {
                edges_left->draw(color_shader);
            }
        };

        glDepthMask(GL_FALSE);
        glEnable(GL_BLEND);
        glBlendFunc(GL_CONSTANT_ALPHA, GL_ONE_MINUS_CONSTANT_ALPHA);

        drawSelection(SURFACE_OPACITY, 1.0f, EDGE_WIDTH);

        // Draw the hidden parts again, but thinner and more transparent
        glDepthFunc(GL_GREATER);
        drawSelection(HIDDEN_SURFACE_OPACITY, HIDDEN_EDGE_OPACITY, HIDDEN_EDGE_WIDTH);

        // Back to the defaults. Resetting the blend function is necessary, because Qt enables blending before each painting.
        glDepthFunc(GL_LESS);
        glDepthMask(GL_TRUE);
        glDisable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ZERO);

        // Draw the profile curve without depth so that it is in front of the limb, because it usually runs through the inside
        if(profile_curve != nullptr) {
            QMatrix4x4 transformation = camera.projectionMatrix()*m_model;
            float pixel_size = camera.pixelSize()*bounds.diagonal()/SCENE_SIZE;

            glDisable(GL_DEPTH_TEST);
            profile_curve->draw(line_shader, color_shader, transformation, pixel_size, devicePixelRatio());
            if(symmetry) {
                transformation.scale(-1.0f, 1.0f, 1.0f);    // Mirror image for the left limb
                profile_curve->draw(line_shader, color_shader, transformation, pixel_size, devicePixelRatio());
            }
            glEnable(GL_DEPTH_TEST);
        }
    }

    // Draw axes in the bottom left corner if there is a bow, even if its geometry is not available due to invalid input
    if(document->hasBow()) {
        // The viewport has to be given in actual pixels of the screen and is reset by Qt before painting the next time
        int viewport_size = Axes::VIEWPORT_SIZE*devicePixelRatio();
        glViewport(0, 0, viewport_size, viewport_size);

        // Without depth so that they are in front of everything else
        glDisable(GL_DEPTH_TEST);
        axes->draw(color_shader, camera.rotationMatrix());
    }
}

void LimbView::mousePressEvent(QMouseEvent *event) {
    mouse_pos = event->position();
    QOpenGLWidget::mousePressEvent(event);
}

void LimbView::mouseMoveEvent(QMouseEvent *event) {
    if(event->buttons() & Qt::LeftButton) {
        camera.rotate(mouse_pos, event->position());
        update();
    }
    else if(event->buttons() & Qt::MiddleButton) {
        camera.shift(mouse_pos, event->position());
        update();
    }

    mouse_pos = event->position();
}

void LimbView::wheelEvent(QWheelEvent* event) {
    camera.zoom(event->position(), event->angleDelta().y()/120.0f);    // Dividing by 120 gives the number of 15 degree steps on a standard mouse
    update();
}
