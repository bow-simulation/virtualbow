#pragma once
#include "solver/BowModel.hpp"
#include <QColor>

// Conversions between the colors of the bow model and those of Qt

inline QColor toQColor(const Color& color) {
    return QColor(color.r, color.g, color.b);
}

inline Color fromQColor(const QColor& color) {
    return {
        .r = static_cast<uint8_t>(color.red()),
        .g = static_cast<uint8_t>(color.green()),
        .b = static_cast<uint8_t>(color.blue())
    };
}
