#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class StringView: public PropertyList
{
public:
    StringView(Document* document);
};
