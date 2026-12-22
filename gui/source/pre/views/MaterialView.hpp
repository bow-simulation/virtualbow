#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

// Editor for the material at the given index, bound directly to the bow data of the main model
class MaterialView: public PropertyList
{
public:
    MaterialView(Document* document, int index);
};
