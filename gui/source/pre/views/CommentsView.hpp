#pragma once
#include <QWidget>

class Document;

class CommentsView: public QWidget
{
public:
    CommentsView(Document* document);
};
