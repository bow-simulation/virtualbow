#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class LayerView: public PropertyList
{
public:
    LayerView(Document* document, int index);
};
