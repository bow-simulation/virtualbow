#pragma once
#include "solver/BowModel.hpp"
#include <functional>
#include <type_traits>
#include <variant>

// Locators specify a part of the bow data, for example the value that an editor edits.
//
// A locator is a callable that takes a BowModel& and returns a pointer to that part, or nullptr if it doesn't
// exist (anymore), e.g. after the edited material was deleted. Written as a generic lambda, the same locator works for
// both reading (const) and writing (non-const). Locators can be composed with the helper functions below:
//
//     auto material = [index](auto& bow) { return elementAt(bow.section.materials, index); };
//     auto density = field(material, &Material::density);
//
//     auto segment = [index](auto& bow) { return elementAt(bow.profile.segments, index); };
//     auto length = field(alternative<Line>(segment), &Line::length);

// Returns a pointer to the element at the given index, or nullptr if the index is out of range.
// The pointer is const for a const vector, like the one returned by data().
template<typename Vector>
auto elementAt(Vector& vector, int index) -> decltype(vector.data()) {
    if(index < 0 || index >= static_cast<int>(vector.size())) {
        return nullptr;
    }

    return &vector[index];
}

// Locator for a member of the object found by another locator
template<typename Locator, typename Class, typename Member>
auto field(Locator locate, Member Class::* member) {
    return [=](auto& bow) {
        auto object = locate(bow);
        return (object != nullptr) ? &(object->*member) : nullptr;
    };
}

// Locator for the alternative T of the variant found by another locator, which is nullptr if another alternative is active
template<typename T, typename Locator>
auto alternative(Locator locate) {
    return [=](auto& bow) {
        auto variant = locate(bow);
        return (variant != nullptr) ? std::get_if<T>(variant) : nullptr;
    };
}

// Type-erased locator for places where templates can't be used, like QObject subclasses
template<typename T>
struct Accessor {
    std::function<const T*(const BowModel&)> get;    // For reading
    std::function<T*(BowModel&)> ref;                // For writing

    template<typename Locator> requires (!std::is_same_v<std::remove_cvref_t<Locator>, Accessor>)
    Accessor(Locator locate):
        get(locate),
        ref(locate)
    {

    }
};
