#pragma once
#include "ObjectId.hpp"
#include <nlohmann/json.hpp>
#include <vector>
#include <array>
#include <variant>
#include <cstdint>

using Points = std::vector<std::array<double, 2>>;

using Width = Points;

using Height = Points;

struct Settings {
    int num_limb_elements;
    int num_limb_sample_points;
    int min_draw_resolution;
    int max_draw_resolution;
    double static_iteration_tolerance;
    double arrow_clamp_force;
    double string_compression_factor;
    double timespan_factor;
    double timeout_factor;
    double min_timestep;
    double max_timestep;
    int steps_per_period;
    double dynamic_iteration_tolerance;
    bool operator==(const Settings&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Settings,
    num_limb_elements,
    num_limb_sample_points,
    min_draw_resolution,
    max_draw_resolution,
    static_iteration_tolerance,
    arrow_clamp_force,
    string_compression_factor,
    timespan_factor,
    timeout_factor,
    min_timestep,
    max_timestep,
    steps_per_period,
    dynamic_iteration_tolerance
)

struct FlexibleHandle { bool operator==(const FlexibleHandle&) const = default; };

struct RigidHandle {
    double length;
    double angle;
    double pivot;
    bool operator==(const RigidHandle&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    RigidHandle,
    length,
    angle,
    pivot
)

using Handle = std::variant<FlexibleHandle, RigidHandle>;

void to_json(nlohmann::json& obj, const Handle& input);
void from_json(const nlohmann::json& obj, Handle& output);

struct StandardDrawLength {
    double value;
    bool operator==(const StandardDrawLength&) const = default;
};

struct AMODrawLength {
    double value;
    bool operator==(const AMODrawLength&) const = default;
};

using DrawLength = std::variant<StandardDrawLength, AMODrawLength>;

void to_json(nlohmann::json& obj, const DrawLength& input);
void from_json(const nlohmann::json& obj, DrawLength& output);

struct Draw {
    double brace_height;
    DrawLength draw_length;
    bool operator==(const Draw&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Draw,
    brace_height,
    draw_length
)

struct Mass { double value; bool operator==(const Mass&) const = default; };
struct MassPerForce { double value; bool operator==(const MassPerForce&) const = default; };
struct MassPerEnergy { double value; bool operator==(const MassPerEnergy&) const = default; };
using ArrowMass = std::variant<Mass, MassPerForce, MassPerEnergy>;

void to_json(nlohmann::json& obj, const ArrowMass& input);
void from_json(const nlohmann::json& obj, ArrowMass& output);

struct Masses {
    ArrowMass arrow;
    double string_center;
    double string_end;
    double limb_tip;
    bool operator==(const Masses&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Masses,
    arrow,
    string_center,
    string_end,
    limb_tip
)

struct Damping {
    double damping_ratio_limbs;
    double damping_ratio_string;
    bool operator==(const Damping&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Damping,
    damping_ratio_limbs,
    damping_ratio_string
)

struct BowString {
    double strand_stiffness;
    double strand_density;
    int num_strands;
    bool operator==(const BowString&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    BowString,
    strand_stiffness,
    strand_density,
    num_strands
)

struct Line {
    ObjectId id;
    double length;

    bool operator==(const Line&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Line,
    length
)

struct Arc {
    ObjectId id;
    double length;
    double radius;

    bool operator==(const Arc&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Arc,
    length,
    radius
)

struct Spiral {
    ObjectId id;
    double length;
    double radius_start;
    double radius_end;

    bool operator==(const Spiral&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Spiral,
    length,
    radius_start,
    radius_end
)

struct Spline {
    ObjectId id;
    std::vector<std::array<double, 2>> points;

    bool operator==(const Spline&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Spline,
    points
)

using ProfileSegment = std::variant<Line, Arc, Spiral, Spline>;

void to_json(nlohmann::json& obj, const ProfileSegment& input);
void from_json(const nlohmann::json& obj, ProfileSegment& output);

struct Profile {
    std::vector<ProfileSegment> segments;
    bool operator==(const Profile&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Profile,
    segments
)

struct SectionBack { bool operator==(const SectionBack&) const = default; };
struct SectionBelly { bool operator==(const SectionBelly&) const = default; };
struct SectionCenter { bool operator==(const SectionCenter&) const = default; };
struct LayerBack { std::string layer; bool operator==(const LayerBack&) const = default; };
struct LayerBelly { std::string layer; bool operator==(const LayerBelly&) const = default; };
struct LayerCenter { std::string layer; bool operator==(const LayerCenter&) const = default; };
using LayerAlignment = std::variant<SectionBack, SectionBelly, SectionCenter, LayerBack, LayerBelly, LayerCenter>;

void to_json(nlohmann::json& obj, const LayerAlignment& input);
void from_json(const nlohmann::json& obj, LayerAlignment& output);

struct Color {
    uint8_t r;
    uint8_t g;
    uint8_t b;

    bool operator==(const Color&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Color,
    r,
    g,
    b
)

struct Material {
    ObjectId id;
    std::string name;
    Color color;
    double density;
    double youngs_modulus;
    double shear_modulus;
    double tensile_strength;
    double compressive_strength;
    double margin_of_safety;

    bool operator==(const Material&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Material,
    name,
    color,
    density,
    youngs_modulus,
    shear_modulus,
    tensile_strength,
    compressive_strength,
    margin_of_safety
)

struct Layer {
    ObjectId id;
    std::string name;
    std::string material;
    Height height;

    bool operator==(const Layer&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Layer,
    name,
    material,
    height
)

struct Section {
    LayerAlignment alignment;
    Width width;
    std::vector<Material> materials;
    std::vector<Layer> layers;
    bool operator==(const Section&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    Section,
    alignment,
    width,
    materials,
    layers
)

struct BowModel {
    std::string comment;
    Settings settings;
    Handle handle;
    Draw draw;
    Profile profile;
    Section section;
    BowString string;
    Masses masses;
    Damping damping;

    static BowModel example();

    bool isValidMaterialName(const std::string& name) const;
    std::string generateMaterialName() const;

    bool isValidLayerName(const std::string& name) const;
    std::string generateLayerName() const;
    bool operator==(const BowModel&) const = default;
};

NLOHMANN_DEFINE_TYPE_NON_INTRUSIVE(
    BowModel,
    comment,
    settings,
    handle,
    draw,
    profile,
    section,
    string,
    masses,
    damping
)
