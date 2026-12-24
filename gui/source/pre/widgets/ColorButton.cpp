#include "ColorButton.hpp"
#include <QColorDialog>

ColorButton::ColorButton(QWidget* parent):
    QPushButton(parent)
{
    // Open color dialog on click
    QObject::connect(this, &QPushButton::clicked, this, [this]{
        QColor initial = current;
        emit editingStarted();

        QColorDialog dialog;    // No parent, since it would inherit the button's style sheet
        dialog.setOption(QColorDialog::DontUseNativeDialog);
        dialog.setWindowModality(Qt::ApplicationModal);
        dialog.setWindowTitle("Color");
        dialog.setCurrentColor(initial);

        // Show color changes immediately
        QObject::connect(&dialog, &QColorDialog::currentColorChanged, this, [this](const QColor& color) {
            setColor(color);
            emit colorEdited(color);
        });

        // When the dialog is canceled, reset to the initial color
        if(dialog.exec() != QDialog::Accepted && current != initial) {
            setColor(initial);
            emit colorEdited(initial);
        }
    });
}

const QColor& ColorButton::color() const {
    return current;
}

void ColorButton::setColor(const QColor& color) {
    current = color;

    // Set button text to show color in rgb format
    setText(QString("RGB %1, %2, %3").arg(color.red()).arg(color.green()).arg(color.blue()));

    // Pick text color depending on brightness of the background color
    // https://stackoverflow.com/a/1855903
    double luminance = 0.299*color.redF() + 0.587*color.greenF() + 0.114*color.blueF();
    QColor textColor = (luminance > 0.5) ? Qt::black : Qt::white;

    // Generate style string (using QPalette didn't change the background color on Windows)
    QString style = QString("ColorButton { background-color: %1; color: %2; }")
        .arg(color.name())
        .arg(textColor.name());

    setStyleSheet(style);
}
