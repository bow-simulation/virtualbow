#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

// Editor for the properties that concern all layers together, i.e. how they are aligned with the profile curve
class LayersView: public PropertyList
{
public:
    LayersView(Document* document);
};
