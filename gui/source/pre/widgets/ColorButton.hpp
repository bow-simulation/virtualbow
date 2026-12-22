#pragma once
#include <QPushButton>

// Button that displays a color and lets the user pick a new one in a color dialog
class ColorButton: public QPushButton {
    Q_OBJECT

public:
    ColorButton(QWidget* parent = nullptr);

    const QColor& color() const;
    void setColor(const QColor& color);

signals:
    void editingStarted();                   // Emitted when the user opens the color dialog
    void colorEdited(const QColor& color);   // Emitted on every color change by the user, including the reset to the initial color when the dialog is canceled

private:
    QColor current;
};
