#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class HandleView: public PropertyList
{
public:
    HandleView(Document* document);
};
