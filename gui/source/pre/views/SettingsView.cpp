#include "SettingsView.hpp"
#include "Bindings.hpp"
#include "pre/utils/IntegerRange.hpp"
#include "pre/utils/DoubleRange.hpp"
#include "pre/models/units/UnitSystem.hpp"
#include "pre/Language.hpp"

SettingsView::SettingsView(Document* document) {
    auto settings = [](auto& bow) { return &bow.settings; };

    addHeading("General");
    addProperty("Limb elements", integerEditor(document, field(settings, &Settings::num_limb_elements), "change limb elements", IntegerRange::positive(), Tooltips::SettingsNumLimbElements));
    addProperty("Limb sample points", integerEditor(document, field(settings, &Settings::num_limb_sample_points), "change limb sample points", IntegerRange::greaterOrEqual(2), Tooltips::SettingsNumEvalPoints));

    addHeading("Statics");
    addProperty("Min. draw resolution", integerEditor(document, field(settings, &Settings::min_draw_resolution), "change min. draw resolution", IntegerRange::positive(), Tooltips::SettingsMinDrawResolution));
    addProperty("Max. draw resolution", integerEditor(document, field(settings, &Settings::max_draw_resolution), "change max. draw resolution", IntegerRange::positive(), Tooltips::SettingsMaxDrawResolution));
    addProperty("Iteration tolerance", doubleEditor(document, field(settings, &Settings::static_iteration_tolerance), "change static iteration tolerance", Quantities::none, DoubleRange::positive(1e-6), Tooltips::SettingsStaticIterationTolerance));

    addHeading("Dynamics");
    addProperty("Arrow clamp force", doubleEditor(document, field(settings, &Settings::arrow_clamp_force), "change arrow clamp force", Quantities::force, DoubleRange::nonNegative(0.1), Tooltips::SettingsArrowClampForce));
    addProperty("String compression factor", doubleEditor(document, field(settings, &Settings::string_compression_factor), "change string compression factor", Quantities::ratio, DoubleRange::positive(1e-6), Tooltips::SettingsStringCompressionFactor));
    addProperty("Timespan factor", doubleEditor(document, field(settings, &Settings::timespan_factor), "change timespan factor", Quantities::ratio, DoubleRange::positive(1e-2), Tooltips::SettingsTimespanFactor));
    addProperty("Timeout factor", doubleEditor(document, field(settings, &Settings::timeout_factor), "change timeout factor", Quantities::ratio, DoubleRange::positive(0.1), Tooltips::SettingsTimeoutFactor));
    addProperty("Min. timestep", doubleEditor(document, field(settings, &Settings::min_timestep), "change min. timestep", Quantities::time, DoubleRange::positive(1e-6), Tooltips::SettingsMinTimestep));
    addProperty("Max. timestep", doubleEditor(document, field(settings, &Settings::max_timestep), "change max. timestep", Quantities::time, DoubleRange::positive(1e-4), Tooltips::SettingsMaxTimestep));
    addProperty("Steps per period", integerEditor(document, field(settings, &Settings::steps_per_period), "change steps per period", IntegerRange::positive(), Tooltips::SettingsStepsPerPeriod));
    addProperty("Iteration tolerance", doubleEditor(document, field(settings, &Settings::dynamic_iteration_tolerance), "change dynamic iteration tolerance", Quantities::none, DoubleRange::positive(1e-6), Tooltips::SettingsDynamicIterationTolerance));

    addStretch();
}
