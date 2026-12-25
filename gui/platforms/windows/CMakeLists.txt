# Define math constants for MSVC
target_compile_definitions(${APPLICATION_NAME_GUI} PRIVATE _USE_MATH_DEFINES)

# Set executable icons
target_sources(${APPLICATION_NAME_GUI} PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/icons-gui.rc)

# Make virtualbow-gui a GUI application
set_target_properties(${APPLICATION_NAME_GUI} PROPERTIES WIN32_EXECUTABLE TRUE)

# Copy necessary resources into application directory
file(COPY ${CMAKE_SOURCE_DIR}/resources/docs/user-manual DESTINATION ${CMAKE_BINARY_DIR}/application)

# Target: Copy shared libraries to application directory with windeployqt
add_custom_target(copy-dependencies DEPENDS ${APPLICATION_NAME_GUI} ${APPLICATION_NAME_CLI})
add_custom_command(
    TARGET copy-dependencies
    COMMAND ${QT_BINARY_DIR}/windeployqt
    ${CMAKE_BINARY_DIR}/application/${APPLICATION_NAME_GUI}.exe
    ${CMAKE_BINARY_DIR}/application/${APPLICATION_NAME_CLI}.exe
)

# Target: Inno Setup installer
configure_file(setup.iss ${CMAKE_BINARY_DIR}/setup.iss)
add_custom_target(iss-installer DEPENDS copy-dependencies)
add_custom_command(
    TARGET iss-installer
    COMMAND ISCC ${CMAKE_BINARY_DIR}/setup.iss /O${CMAKE_BINARY_DIR}/packages /Fvirtualbow-setup
)
