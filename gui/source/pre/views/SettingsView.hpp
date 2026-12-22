#pragma once
#include "pre/widgets/PropertyList.hpp"

class Document;

class SettingsView: public PropertyList
{
public:
    SettingsView(Document* document);
};
