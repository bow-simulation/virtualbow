#pragma once
#include <QWidget>

class Document;

class DrawLengthView: public QWidget
{
public:
    DrawLengthView(Document* document);
};
