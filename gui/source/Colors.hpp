#pragma once
#include <QColor>
#include <QList>

// Color scheme for the graphical output of the application

// Palette for a variable number of lines without a specific meaning, e.g. layers
// Taken from MATLAB's default plot colors (https://math.loyola.edu/~loberbro/matlab/html/colorsInMatlab.html)
inline const QList<QColor> COLOR_PALETTE = {
    QColor(0, 114, 189),
    QColor(217, 83, 25),
    QColor(237, 177, 32),
    QColor(126, 47, 142),
    QColor(119, 172, 48),
    QColor(77, 190, 238),
    QColor(162, 20, 47)
};

// General purpose colors for lines and points
inline const QColor PRIMARY_COLOR = COLOR_PALETTE[0];
inline const QColor SECONDARY_COLOR = COLOR_PALETTE[1];
inline const QColor TERTIARY_COLOR = COLOR_PALETTE[2];

inline const QColor SELECTION_COLOR = QColor(180, 0, 180);    // Anything that is selected, e.g. layers and materials
inline const QColor INACTIVE_COLOR = Qt::lightGray;           // Anything in the background, e.g. intermediate bow shapes
inline const QColor OUTLINE_COLOR = QColor(38, 38, 38);       // Borders of areas that are filled with a material color

// Opacity of areas in plots that are filled with a material color (0 - 255)
inline const int MATERIAL_OPACITY = 160;

// Colors for specific components and quantities of the bow
inline const QColor LIMB_COLOR = Qt::blue;
inline const QColor STRING_COLOR = Qt::darkMagenta;
inline const QColor ARROW_COLOR = Qt::red;
inline const QColor DAMPING_COLOR = Qt::darkGray;

// Background colors for rating numeric outputs, e.g. the maximum stresses
inline const QColor OKAY_COLOR = QColor(153, 255, 153);
inline const QColor WARN_COLOR = QColor(255, 219, 153);
inline const QColor FAIL_COLOR = QColor(255, 153, 153);
