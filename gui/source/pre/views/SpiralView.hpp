#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class SpiralView: public PropertyList
{
public:
    SpiralView(Document* document, int index);
};
