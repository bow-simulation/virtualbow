#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class DrawView: public PropertyList
{
public:
    DrawView(Document* document);
};
