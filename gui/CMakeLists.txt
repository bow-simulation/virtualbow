cmake_minimum_required(VERSION 3.22)
project(virtualbow)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Parameters

set(APPLICATION_NAME "VirtualBow")
set(APPLICATION_NAME_GUI "virtualbow-gui")
set(APPLICATION_NAME_CLI "virtualbow-cli")
set(APPLICATION_VERSION "0.11.0")
set(APPLICATION_DOMAIN "virtualbow.org")
set(APPLICATION_WEBSITE "https://www.virtualbow.org")
set(APPLICATION_MAINTAINER "Stefan Pfeifer")
set(APPLICATION_COPYRIGHT "Copyright (C) 2016-2025 Stefan Pfeifer")
set(APPLICATION_LICENSE "PolyForm Noncommercial License 1.0.0")
set(APPLICATION_DESCRIPTION_SHORT "Bow design tool")
set(APPLICATION_DESCRIPTION_LONG "Software tool for designing and simulating bows")

# External libraries

find_package(Qt6 REQUIRED COMPONENTS Widgets OpenGLWidgets PrintSupport Test)
find_package(Catch2 REQUIRED)
find_package(nlohmann_json REQUIRED)
find_package(Threads REQUIRED)                # System thread library (https://stackoverflow.com/a/39547577)
find_package(OpenGL REQUIRED)

get_target_property(QMAKE_EXECUTABLE Qt6::qmake IMPORTED_LOCATION)
get_filename_component(QT_BINARY_DIR "${QMAKE_EXECUTABLE}" DIRECTORY)

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

configure_file(source/AppInfo.hpp.in ${CMAKE_BINARY_DIR}/AppInfo.hpp)
include_directories(source ${PROJECT_BINARY_DIR})

# Target: Rust solver
# Corrosion makes the solver crates available as the CMake targets virtualbow_ffi (static library) and virtualbow_cli (executable).
include(FetchContent)
FetchContent_Declare(Corrosion GIT_REPOSITORY https://github.com/corrosion-rs/corrosion.git GIT_TAG v0.6.1)
FetchContent_MakeAvailable(Corrosion)

corrosion_import_crate(
    MANIFEST_PATH ${CMAKE_CURRENT_SOURCE_DIR}/../solver/Cargo.toml
    CRATES virtualbow_ffi virtualbow_cli
    PROFILE release    # Always use the optimized solver, since it is very slow in debug mode
)

include_directories("../solver/virtualbow_ffi")

# Target: Solver library

add_library(
    virtualbow-lib STATIC
    source/solver/API.cpp
    source/solver/BowModel.cpp
    source/solver/Defaults.cpp
)

target_link_libraries(virtualbow-lib virtualbow_ffi nlohmann_json::nlohmann_json)

# Target: Gui executable

add_executable(
    ${APPLICATION_NAME_GUI}
    resources/resources.qrc
    source/extern/qcustomplot/qcustomplot.cpp
    source/Colors.hpp
    source/Language.hpp
    source/pre/MainWindow.cpp
    source/pre/MainWindow.hpp
    source/pre/HelpMenu.cpp
    source/pre/HelpMenu.hpp
    source/pre/KeyEventFilter.cpp
    source/pre/KeyEventFilter.hpp
    source/pre/models/Locators.hpp
    source/pre/models/Document.cpp
    source/pre/models/Document.hpp
    source/pre/models/ItemType.hpp
    source/pre/models/Selection.cpp
    source/pre/models/Selection.hpp
    source/pre/models/SnapshotCommand.cpp
    source/pre/models/SnapshotCommand.hpp
    source/pre/models/TableModel.cpp
    source/pre/models/TableModel.hpp
    source/pre/models/TreeModel.cpp
    source/pre/models/TreeModel.hpp
    source/pre/models/TreeSelectionModel.cpp
    source/pre/models/TreeSelectionModel.hpp
    source/pre/models/units/Quantity.cpp
    source/pre/models/units/Quantity.hpp
    source/pre/models/units/Unit.cpp
    source/pre/models/units/Unit.hpp
    source/pre/models/units/UnitSystem.cpp
    source/pre/models/units/UnitSystem.hpp
    source/pre/RecentFilesMenu.cpp
    source/pre/RecentFilesMenu.hpp
    source/pre/SimulationDialog.cpp
    source/pre/SimulationDialog.hpp
    source/pre/UnitDialog.cpp
    source/pre/UnitDialog.hpp
    source/pre/utils/ColorConversion.hpp
    source/pre/utils/DoubleRange.cpp
    source/pre/utils/DoubleRange.hpp
    source/pre/utils/Expressions.cpp
    source/pre/utils/Expressions.hpp
    source/pre/utils/IntegerRange.cpp
    source/pre/utils/IntegerRange.hpp
    source/pre/utils/UserSettings.cpp
    source/pre/utils/UserSettings.hpp
    source/pre/utils/Rounding.cpp
    source/pre/utils/Rounding.hpp
    source/pre/views/ArcView.cpp
    source/pre/views/ArcView.hpp
    source/pre/views/CommentsView.cpp
    source/pre/views/CommentsView.hpp
    source/pre/views/DampingView.cpp
    source/pre/views/DampingView.hpp
    source/pre/views/HandleView.cpp
    source/pre/views/HandleView.hpp
    source/pre/views/DrawView.cpp
    source/pre/views/DrawView.hpp
    source/pre/views/docks/EditDock.cpp
    source/pre/views/docks/EditDock.hpp
    source/pre/views/docks/PlotDock.cpp
    source/pre/views/docks/PlotDock.hpp
    source/pre/views/docks/TreeDock.cpp
    source/pre/views/docks/TreeDock.hpp
    source/pre/views/LayerView.cpp
    source/pre/views/LayerView.hpp
    source/pre/views/LayersView.cpp
    source/pre/views/LayersView.hpp
    source/pre/views/limb2d/HeightPlotView.cpp
    source/pre/views/limb2d/HeightPlotView.hpp
    source/pre/views/limb2d/LayersPlotView.cpp
    source/pre/views/limb2d/LayersPlotView.hpp
    source/pre/views/limb2d/ProfilePlotView.cpp
    source/pre/views/limb2d/ProfilePlotView.hpp
    source/pre/views/limb2d/WidthPlotView.cpp
    source/pre/views/limb2d/WidthPlotView.hpp
    source/pre/views/limb3d/Axes.cpp
    source/pre/views/limb3d/Axes.hpp
    source/pre/views/limb3d/Camera.cpp
    source/pre/views/limb3d/Camera.hpp
    source/pre/views/limb3d/ErrorLabel.cpp
    source/pre/views/limb3d/ErrorLabel.hpp
    source/pre/views/limb3d/LimbEdges.cpp
    source/pre/views/limb3d/LimbEdges.hpp
    source/pre/views/limb3d/LimbMesh.cpp
    source/pre/views/limb3d/LimbMesh.hpp
    source/pre/views/limb3d/LimbView.cpp
    source/pre/views/limb3d/LimbView.hpp
    source/pre/views/limb3d/MaterialLegend.cpp
    source/pre/views/limb3d/MaterialLegend.hpp
    source/pre/views/limb3d/OpenGLUtils.cpp
    source/pre/views/limb3d/OpenGLUtils.hpp
    source/pre/views/limb3d/ProfileCurve.cpp
    source/pre/views/limb3d/ProfileCurve.hpp
    source/pre/views/LineView.cpp
    source/pre/views/LineView.hpp
    source/pre/views/MassesView.cpp
    source/pre/views/MassesView.hpp
    source/pre/views/ArrowMassView.cpp
    source/pre/views/ArrowMassView.hpp
    source/pre/views/DrawLengthView.cpp
    source/pre/views/DrawLengthView.hpp
    source/pre/views/Bindings.hpp
    source/pre/views/MaterialView.cpp
    source/pre/views/MaterialView.hpp
    source/pre/views/primitive/TableView.cpp
    source/pre/views/primitive/TableView.hpp
    source/pre/views/SettingsView.cpp
    source/pre/views/SettingsView.hpp
    source/pre/views/SpiralView.cpp
    source/pre/views/SpiralView.hpp
    source/pre/views/SplineView.cpp
    source/pre/views/SplineView.hpp
    source/pre/views/StringView.cpp
    source/pre/views/StringView.hpp
    source/pre/views/WidthView.cpp
    source/pre/views/WidthView.hpp
    source/pre/widgets/ColorButton.cpp
    source/pre/widgets/ColorButton.hpp
    source/pre/widgets/CustomTextEdit.cpp
    source/pre/widgets/CustomTextEdit.hpp
    source/pre/widgets/DialogBase.cpp
    source/pre/widgets/DialogBase.hpp
    source/pre/widgets/DoubleOutput.cpp
    source/pre/widgets/DoubleOutput.hpp
    source/pre/widgets/DoubleSpinBox.cpp
    source/pre/widgets/DoubleSpinBox.hpp
    source/pre/widgets/IntegerSpinBox.cpp
    source/pre/widgets/IntegerSpinBox.hpp
    source/pre/widgets/PersistentDialog.cpp
    source/pre/widgets/PersistentDialog.hpp
    source/pre/widgets/PlotOverlayDialog.cpp
    source/pre/widgets/PlotOverlayDialog.hpp
    source/pre/widgets/PlotWidget.cpp
    source/pre/widgets/PlotWidget.hpp
    source/pre/widgets/PropertyList.cpp
    source/pre/widgets/PropertyList.hpp
    source/pre/widgets/ScrollArea.hpp
    source/post/ResultWindow.cpp
    source/post/ResultWindow.hpp
    source/post/ArrowPlot.cpp
    source/post/ArrowPlot.hpp
    source/post/ComboPlot.cpp
    source/post/ComboPlot.hpp
    source/post/CurvaturePlot.cpp
    source/post/CurvaturePlot.hpp
    source/post/DrawForcePlot.cpp
    source/post/DrawForcePlot.hpp
    source/post/EnergyPlot.cpp
    source/post/EnergyPlot.hpp
    source/post/OutputGrid.cpp
    source/post/OutputGrid.hpp
    source/post/OutputWidget.cpp
    source/post/OutputWidget.hpp
    source/post/ShapePlot.cpp
    source/post/ShapePlot.hpp
    source/post/Slider.cpp
    source/post/Slider.hpp
    source/post/StressPlot.cpp
    source/post/StressPlot.hpp
    source/pre/Main.cpp
    source/pre/utils/Rounding.hpp
    source/pre/utils/Rounding.cpp
)

target_compile_definitions(${APPLICATION_NAME_GUI} PRIVATE JSON_HAS_CPP_17)

target_link_libraries(${APPLICATION_NAME_GUI} virtualbow-lib
    Threads::Threads
    ${OPENGL_gl_LIBRARY}
    Qt6::Widgets
    Qt6::OpenGLWidgets
    Qt6::PrintSupport
    Qt6::Test
)

# Target: Test executable

add_executable(
    virtualbow-test
    source/tests/main.cpp
)

target_link_libraries(
    virtualbow-test
    virtualbow-lib
    Catch2::Catch2
)

# Change output directories

set_target_properties(
    ${APPLICATION_NAME_GUI}
    PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY_DEBUG ${CMAKE_BINARY_DIR}/application
    RUNTIME_OUTPUT_DIRECTORY_RELEASE ${CMAKE_BINARY_DIR}/application
)

# Target: Solver executable (Rust)
# Copies the solver executable built by Cargo next to the GUI executable, using the name of the application

add_custom_target(
    ${APPLICATION_NAME_CLI}
    COMMAND ${CMAKE_COMMAND} -E make_directory $<TARGET_FILE_DIR:${APPLICATION_NAME_GUI}>
    COMMAND ${CMAKE_COMMAND} -E copy $<TARGET_FILE:virtualbow_cli> $<TARGET_FILE_DIR:${APPLICATION_NAME_GUI}>/${APPLICATION_NAME_CLI}${CMAKE_EXECUTABLE_SUFFIX}
)
add_dependencies(${APPLICATION_NAME_CLI} virtualbow_cli)

# Platform-specific build targets

if(WIN32)
    add_subdirectory(platforms/windows)
elseif(APPLE)
    add_subdirectory(platforms/macos)
elseif(UNIX)
    add_subdirectory(platforms/linux)
endif()
