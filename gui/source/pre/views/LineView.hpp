#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class LineView: public PropertyList
{
public:
    LineView(Document* document, int index);
};
