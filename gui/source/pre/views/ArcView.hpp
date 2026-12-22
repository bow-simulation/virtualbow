#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class ArcView: public PropertyList
{
public:
    ArcView(Document* document, int index);
};
