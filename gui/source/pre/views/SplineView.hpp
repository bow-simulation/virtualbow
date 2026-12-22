#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class SplineView: public PropertyList
{
public:
    SplineView(Document* document, int index);
};
