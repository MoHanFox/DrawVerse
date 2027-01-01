cmake_minimum_required(VERSION 3.21)
project(DrawVerseUI LANGUAGES CXX)

find_package(Qt6 6.5 REQUIRED COMPONENTS Core Concurrent Gui Qml Quick QuickControls2 Test ShaderTools)
set(CMAKE_AUTOMOC ON)

add_library(drawverse_ui STATIC
    src/platform/DeveloperConsole.h src/platform/DeveloperConsole.cpp
    src/platform/WindowDrag.h src/platform/WindowDrag.cpp
    src/documents/DocumentManager.h src/documents/DocumentManager.cpp
    src/workspace/DockTree.h src/workspace/DockTree.cpp
    src/platform/TabletInput.h src/platform/TabletInput.cpp
    src/platform/ShortcutSettings.h src/platform/ShortcutSettings.h src/platform/UiResources.h src/platform/UiScale.h
    src/platform/MenuSurface.h src/platform/MenuSurface.cpp
    src/platform/MenuBlurLayer.h src/platform/MenuBlurLayer.cpp
    src/canvas/ReplayItem.h src/canvas/ReplayItem.cpp
    src/engine/Replay.h src/engine/Replay.cpp src/engine/ReplayVideo.cpp
    src/engine/PaintCoreClient.h src/engine/PaintCoreClient.cpp
    src/engine/CompositionPacket.h src/engine/CompositionPacket.cpp
    src/canvas/CompositionNode.h src/canvas/CompositionNode.cpp
    src/canvas/CanvasItem.h src/canvas/CanvasItem.cpp
    src/canvas/LiquifyPreviewNode.h src/canvas/LiquifyPreviewNode.cpp
    src/canvas/ResidentPreviewTextures.h src/canvas/ResidentPreviewTextures.cpp
    src/canvas/SelectionOverlay.h src/canvas/SelectionOverlay.cpp
    src/color/ColorWheelItem.h src/color/ColorWheelItem.cpp
    src/brushes/BrushLibrary.h src/brushes/BrushLibrary.cpp src/brushes/BrushToolIsolation.cpp
    src/brushes/BrushCurveModes.h
    src/brushes/BrushPreviewPolicy.h src/brushes/BrushPreviewPolicy.cpp
    src/workspace/WorkspaceManager.h src/workspace/WorkspaceManager.cpp)
target_compile_features(drawverse_ui PUBLIC cxx_std_20)
target_include_directories(drawverse_ui PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src" "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_link_libraries(drawverse_ui PUBLIC Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickControls2
    PRIVATE Qt6::Concurrent drawverse_ffi_static)
if(WIN32)
    target_link_libraries(drawverse_ui PRIVATE mfplat mfreadwrite mfuuid ole32 dwmapi windowsapp CoreMessaging Qt6::GuiPrivate)
endif()



# Keep the resource manifest and its rebuild dependencies in one place.
set(_drawverse_ui_resources
    qml/app/Main.qml qml/app/ReplayWindow.qml qml/app/NewCanvasDialog.qml qml/app/WelcomeScreen.qml qml/app/WorkspaceStatusBar.qml
    qml/workspace/DockWorkspace.qml qml/workspace/DockTile.qml qml/workspace/DockDivider.qml qml/workspace/DockEdgePreview.qml qml/workspace/DockHintWindow.qml qml/workspace/FloatingPanel.qml qml/workspace/PanelGroup.qml qml/workspace/PanelFlyout.qml qml/workspace/PanelContent.qml
    qml/documents/DocumentArea.qml qml/documents/DocumentWindow.qml
    qml/canvas/ShapeAssist.qml qml/canvas/DrawingAssist.qml qml/canvas/CanvasPane.qml qml/canvas/TextCanvas.qml qml/tools/SharedColorPicker.qml qml/tools/TextOptionsBar.qml qml/canvas/CanvasResizeOverlay.qml qml/canvas/TaskProgressOverlay.qml qml/canvas/SelectionPresentation.qml qml/canvas/AdaptiveCursor.qml qml/canvas/TransformOverlay.qml qml/canvas/TransparencyGrid.qml qml/canvas/EyedropperRing.qml
    qml/brushes/BrushLibraryPanel.qml qml/brushes/BrushSettingsPanel.qml qml/brushes/PressureCurveEditor.qml qml/brushes/SpeedCurveEditor.qml
    qml/brushes/BrushResourceThumbnail.qml qml/brushes/BrushResourcePicker.qml qml/brushes/BrushTipShapeControl.qml
    qml/layers/LayersPanel.qml qml/layers/BlendingWindow.qml qml/layers/LayerLock.qml qml/layers/LayerThumbnail.qml
    qml/color/HsvSlider.qml qml/color/Lab.js
    qml/tools/SelectionEditWindow.qml
    qml/tools/AdjustmentWindow.qml
    qml/tools/AdjustmentValue.qml
    qml/tools/AdjustmentHistogram.qml
    qml/tools/AdjustmentCurve.qml
    qml/tools/AdjustmentColorSlider.qml
    qml/tools/AdjustmentLevels.qml
    qml/tools/ToolStrip.qml qml/tools/ToolVariantsPanel.qml qml/tools/SelectionOptionsBar.qml qml/tools/BucketOptionsBar.qml qml/tools/WandOptionsBar.qml qml/tools/SmudgeOptionsBar.qml qml/tools/LiquifyOptionsBar.qml qml/tools/TransformOptionsBar.qml qml/tools/CanvasResizeOptionsBar.qml
    qml/preferences/SettingsDialog.qml qml/preferences/SettingsButton.qml
    qml/preferences/PreferencesPanel.qml qml/preferences/StoragePreferences.qml qml/preferences/KeyboardShortcutsDialog.qml
    qml/controls/PanelRowModel.qml qml/controls/PanelSearchField.qml
    qml/controls/CompactCheckBox.qml qml/controls/CompactComboBox.qml qml/controls/DropScroll.qml qml/controls/CompactSlider.qml qml/controls/MappedSlider.qml qml/controls/ParameterSlider.qml qml/controls/PanelDialog.qml qml/controls/CompactSpinBox.qml qml/controls/CompactTextField.qml qml/controls/Icon.qml qml/controls/IconButton.qml qml/controls/ComboPopupWindow.qml qml/controls/LayerPercent.qml
    qml/menus/MenuRule.qml qml/menus/GlassMenu.qml qml/menus/GlassMenuItem.qml qml/menus/MenuPopupHost.qml
    qml/windows/PanelWindow.qml qml/windows/ModalWindow.qml qml/windows/ResizeFrame.qml qml/windows/WindowOutline.qml
    qml/theme/Theme.qml
    qml/theme/English.js qml/theme/qmldir qml/assets/logo.png qml/assets/transparency.png)
# Keep existing qrc:/qml URLs and relative imports, but build bytecode rather
# than parsing all application QML on the first interactive frame. The private
# packaging URI is the existing resource directory, not a new runtime import.
set(_drawverse_ui_qml "")
set(_drawverse_ui_assets "")
foreach(_drawverse_resource IN LISTS _drawverse_ui_resources)
    if(_drawverse_resource MATCHES "\\.qml$")
        list(APPEND _drawverse_ui_qml "${_drawverse_resource}")
        string(REGEX REPLACE "^qml/" "" _drawverse_alias "${_drawverse_resource}")
        set_source_files_properties("${_drawverse_resource}" PROPERTIES QT_RESOURCE_ALIAS "${_drawverse_alias}")
    else()
        list(APPEND _drawverse_ui_assets "${_drawverse_resource}")
    endif()
endforeach()
# Keep existing relative-directory imports instead of adding qmldir redirects.
set(_drawverse_qml_directory_options "")
if(Qt6_VERSION VERSION_GREATER_EQUAL 6.8)
    list(APPEND _drawverse_qml_directory_options NO_GENERATE_EXTRA_QMLDIRS)
endif()
set_source_files_properties(qml/theme/Theme.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)
set_target_properties(drawverse_ui PROPERTIES QT_QMLCACHEGEN_ARGUMENTS "--only-bytecode")
qt_add_qml_module(drawverse_ui URI qml VERSION 1.0
    OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/qml"
    RESOURCE_PREFIX "/" NO_PLUGIN NO_GENERATE_QMLTYPES ${_drawverse_qml_directory_options}
    QML_FILES ${_drawverse_ui_qml})
qt_add_resources(drawverse_ui ui_resources PREFIX "/" BASE "${CMAKE_CURRENT_SOURCE_DIR}"
    FILES ${_drawverse_ui_assets} qt/qml/DrawVerseStyle/qmldir qt/qml/DrawVerseStyle/ToolTip.qml)
# Only this shared material uses build-time HLSL compilation. Keep its URLs and
# all non-D3D targets unchanged; overlay shaders retain the original options.
option(DRAWVERSE_PRECOMPILE_MOVE_SHADERS "Precompile Windows move/liquify HLSL using SDK fxc on PATH" ${WIN32})
set(_drawverse_move_shader_options "")
if(WIN32 AND DRAWVERSE_PRECOMPILE_MOVE_SHADERS)
    find_program(_drawverse_fxc NAMES fxc NO_CACHE)
    if(NOT _drawverse_fxc)
        message(FATAL_ERROR "Move shader PRECOMPILE needs Windows SDK fxc on PATH (use a Developer Shell). Set DRAWVERSE_PRECOMPILE_MOVE_SHADERS=OFF for the runtime HLSL fallback.")
    endif()
    list(APPEND _drawverse_move_shader_options PRECOMPILE)
    message(STATUS "Move shaders: build-time HLSL -> DXBC with ${_drawverse_fxc}; verified after qsb")
else()
    message(STATUS "Move shaders: original runtime HLSL compilation path")
endif()
qt_add_shaders(drawverse_ui liquify_shaders PREFIX "/shaders" BASE "${CMAKE_CURRENT_SOURCE_DIR}/shaders"
    ${_drawverse_move_shader_options} GLSL "300es,330" FILES shaders/liquify.vert shaders/liquify.frag)
qt_add_shaders(drawverse_ui overlay_shaders PREFIX "/shaders" BASE "${CMAKE_CURRENT_SOURCE_DIR}/shaders"
    GLSL "300es,330" BATCHABLE FILES shaders/canvas-display.vert shaders/canvas-display.frag shaders/adaptive-cursor.frag shaders/transform-composite.frag shaders/selection-ants.frag)
if(WIN32 AND DRAWVERSE_PRECOMPILE_MOVE_SHADERS)
    # qsb can return success after fxc failed. Fail the build if it retained HLSL.
    add_custom_target(drawverse_move_shader_check
        COMMAND "${Python3_EXECUTABLE}" "${CMAKE_SOURCE_DIR}/tools/check_move_shader_artifacts.py"
            "$<TARGET_FILE:Qt6::qsb>" "${CMAKE_CURRENT_BINARY_DIR}/.qsb" --precompiled
        DEPENDS "${CMAKE_CURRENT_BINARY_DIR}/.qsb/liquify.vert.qsb" "${CMAKE_CURRENT_BINARY_DIR}/.qsb/liquify.frag.qsb"
        VERBATIM)
    add_dependencies(drawverse_ui drawverse_move_shader_check)
endif()

if(Qt6_VERSION VERSION_GREATER_EQUAL 6.6)
    target_compile_definitions(drawverse_ui PRIVATE DRAWVERSE_HAS_COMPOSITION_RHI)
    target_link_libraries(drawverse_ui PRIVATE Qt6::GuiPrivate)
    qt_add_shaders(drawverse_ui composition_shaders PREFIX "/composition" BASE "${CMAKE_CURRENT_SOURCE_DIR}/shaders"
        ${_drawverse_move_shader_options} GLSL "300es,330" FILES shaders/composition.vert shaders/composition.frag shaders/composition_transform.vert shaders/ink.vert shaders/ink.frag)
    qt_add_shaders(drawverse_ui composition_precise_shaders PREFIX "/composition" BASE "${CMAKE_CURRENT_SOURCE_DIR}/shaders"
        ${_drawverse_move_shader_options} NOGLSL NOMSL HLSL "50" FILES shaders/composition_precise.frag shaders/composition_warp.frag)
    if(WIN32 AND DRAWVERSE_PRECOMPILE_MOVE_SHADERS)
        add_custom_target(drawverse_composition_shader_check
            COMMAND "${Python3_EXECUTABLE}" "${CMAKE_SOURCE_DIR}/tools/check_composition_shader_artifacts.py"
                "$<TARGET_FILE:Qt6::qsb>" "${CMAKE_CURRENT_BINARY_DIR}/.qsb" --precompiled
            DEPENDS "${CMAKE_CURRENT_BINARY_DIR}/.qsb/composition.vert.qsb" "${CMAKE_CURRENT_BINARY_DIR}/.qsb/composition.frag.qsb"
                "${CMAKE_CURRENT_BINARY_DIR}/.qsb/composition_transform.vert.qsb" "${CMAKE_CURRENT_BINARY_DIR}/.qsb/composition_precise.frag.qsb"
                "${CMAKE_CURRENT_BINARY_DIR}/.qsb/composition_warp.frag.qsb"
            VERBATIM)
        add_dependencies(drawverse_ui drawverse_composition_shader_check)
    endif()
endif()

# Editing QML or an asset must recompile the generated resource object.
get_target_property(_drawverse_qrc_sources drawverse_ui SOURCES)
set(_drawverse_qml_paths "")
foreach(_drawverse_qml ${_drawverse_ui_resources})
    list(APPEND _drawverse_qml_paths "${CMAKE_CURRENT_SOURCE_DIR}/${_drawverse_qml}")
endforeach()
foreach(_drawverse_qrc ${_drawverse_qrc_sources})
    if(_drawverse_qrc MATCHES "qrc_ui_resources\\.cpp$")
        set_property(SOURCE "${_drawverse_qrc}" APPEND PROPERTY OBJECT_DEPENDS "${_drawverse_qml_paths}")
    endif()
endforeach()



qt_add_executable(drawverse src/app/main.cpp src/app/PaintingBenchmark.h src/app/PaintingBenchmark.cpp)
if(WIN32)
    add_executable(drawVerseLive WIN32 src/app/LiveOutput.cpp)
    target_link_libraries(drawVerseLive PRIVATE Qt6::Gui d3d11 dxgi)
    qt_add_resources(drawVerseLive "live_grid" PREFIX "/" FILES qml/assets/transparency.png)
    set_target_properties(drawVerseLive PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")
    add_dependencies(drawverse drawVerseLive)
endif()
target_link_libraries(drawverse PRIVATE drawverse_ui)
set_property(SOURCE src/app/main.cpp APPEND PROPERTY COMPILE_DEFINITIONS
    "DRAWVERSE_DISPLAY_VERSION=\"${DRAWVERSE_CHANNEL} ${DrawVerse_VERSION}\"")
set_target_properties(drawverse PROPERTIES WIN32_EXECUTABLE TRUE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

# Developer host: real C++ types, editable disk QML, isolated settings. Not shipped by default.
qt_add_executable(drawverse_qml_preview EXCLUDE_FROM_ALL src/app/main.cpp src/app/PaintingBenchmark.h src/app/PaintingBenchmark.cpp)
target_link_libraries(drawverse_qml_preview PRIVATE drawverse_ui)
target_compile_definitions(drawverse_qml_preview PRIVATE DRAWVERSE_QML_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/qml")
set_target_properties(drawverse_qml_preview PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")
if(MSVC)
    target_compile_options(drawverse_qml_preview PRIVATE /W4 /WX /utf-8)
endif()

add_custom_target(drawverse_license ALL
    COMMAND "${CMAKE_COMMAND}" -E copy_if_different
        "${CMAKE_SOURCE_DIR}/LICENSE" "$<TARGET_FILE_DIR:drawverse>/LICENSE"
    DEPENDS drawverse
    COMMENT "Staging the project license alongside the application"
    VERBATIM)

qt_add_executable(qt_ui_tests tests/ui_tests.cpp)

qt_add_executable(qt_transform_tests tests/transform_tests.cpp)
target_link_libraries(qt_transform_tests PRIVATE drawverse_ui Qt6::Test Qt6::GuiPrivate)
set_target_properties(qt_transform_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_transform_tests COMMAND qt_transform_tests)
set_tests_properties(qt_transform_tests PROPERTIES TIMEOUT 90 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")

qt_add_executable(qt_composition_transport_tests tests/composition_transport_tests.cpp)
target_include_directories(qt_composition_transport_tests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/include")
target_compile_features(qt_composition_transport_tests PRIVATE cxx_std_20)
target_link_libraries(qt_composition_transport_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_composition_transport_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_composition_transport_tests COMMAND qt_composition_transport_tests)
set_tests_properties(qt_composition_transport_tests PROPERTIES TIMEOUT 60
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Test>")

qt_add_executable(qt_gpu_composition_tests tests/gpu_composition_tests.cpp)
target_link_libraries(qt_gpu_composition_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_gpu_composition_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
# Generate independent CPU truth before the window suite; never compile during it.
set(gpu_closure_fixtures "${CMAKE_BINARY_DIR}/gpu-closure-fixtures/$<CONFIG>")
add_test(NAME gpu_closure_fixture_setup COMMAND "${CMAKE_COMMAND}" -E env
    "CARGO_TARGET_DIR=${DRAWVERSE_CARGO_TARGET_DIR}"
    "DRAWVERSE_G4_FIXTURES=${gpu_closure_fixtures}"
    "${DRAWVERSE_CARGO_EXECUTABLE}" test --manifest-path "${CMAKE_SOURCE_DIR}/core/Cargo.toml"
    -p paint-io --release --locked --test gpu_closure_fixtures -- --ignored)
set_tests_properties(gpu_closure_fixture_setup PROPERTIES TIMEOUT 240 FIXTURES_SETUP gpu_closures)
add_test(NAME qt_gpu_composition_tests COMMAND qt_gpu_composition_tests
    -o "${CMAKE_BINARY_DIR}/qt-gpu-composition-$<CONFIG>.txt,txt" -o -,txt)
set_tests_properties(qt_gpu_composition_tests PROPERTIES TIMEOUT 300 FIXTURES_REQUIRED gpu_closures
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;DRAWVERSE_G4_FIXTURES=${gpu_closure_fixtures}"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Test>")

qt_add_executable(qt_composition_stability_tests tests/composition_stability_tests.cpp)
target_link_libraries(qt_composition_stability_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_composition_stability_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_composition_stability_tests COMMAND qt_composition_stability_tests
    -o "${CMAKE_BINARY_DIR}/qt-composition-stability-$<CONFIG>.txt,txt" -o -,txt)
set_tests_properties(qt_composition_stability_tests PROPERTIES TIMEOUT 240
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Test>")

qt_add_executable(qt_workflow_tests tests/workflow_tests.cpp)
target_link_libraries(qt_workflow_tests PRIVATE drawverse_ui Qt6::Test Qt6::QmlPrivate)
target_compile_definitions(qt_workflow_tests PRIVATE DRAWVERSE_QML_TEST_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/qml")
set_target_properties(qt_workflow_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_workflow_tests COMMAND qt_workflow_tests)
set_tests_properties(qt_workflow_tests PROPERTIES TIMEOUT 90 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")

# Focused selection geometry regression and reproducible complexity benchmark.
qt_add_executable(qt_selection_tests tests/selection_tests.cpp src/canvas/SelectionOverlay.cpp src/canvas/SelectionOverlay.h)
target_include_directories(qt_selection_tests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_compile_features(qt_selection_tests PRIVATE cxx_std_20)
target_link_libraries(qt_selection_tests PRIVATE Qt6::Quick Qt6::Test)
set_target_properties(qt_selection_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_selection_tests COMMAND qt_selection_tests)
set_tests_properties(qt_selection_tests PROPERTIES TIMEOUT 60 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
target_link_libraries(qt_ui_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_ui_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")
set_target_properties(qt_ui_tests PROPERTIES WIN32_EXECUTABLE FALSE)
if(MSVC)
    target_compile_options(qt_ui_tests PRIVATE /bigobj)
endif()
add_test(NAME qt_ui_tests COMMAND qt_ui_tests -o "${CMAKE_BINARY_DIR}/qt-ui-tests.txt,txt" -o "-,txt")
set_tests_properties(qt_ui_tests PROPERTIES TIMEOUT 90 ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
add_test(NAME qt_ui_highdpi COMMAND qt_ui_tests qmlMouseTabletAndFloatingWindows
    foldedNeighboursKeepTheirSizes independentFoldedColumnsKeepExpandedNeighboursAndRestore
    mainWindowRestoresWithoutNativeFrameOrClippedContent
    maximizedTitleBarDragRestoresAndFollowsPointer nativeMenuBlurLayerFollowsWindowAndHidesBeforeMinimize
    brushPresetClicksKeepEraserAndUseSelectedPresetSize
    dockSeparatorsUseThinDarkGrayAcrossMainAndFloatingColumns
    draggingPanelsSelectsNearestExposedEdgeAndShowsEdgeGlow
    panelTabsSwapWithinTheirBarBeforeDetaching
    floatingCanvasAndToolsDockAcrossNativeWindows
    panelColumnsUseOneHeaderAndDragTheActualWindow
    iconRailsSwitchSlideDismissAndDragPanels
    floatingIconRailsKeepBackgroundSidePanelsAndReturnState
    panelPresentationRemembersFlyoutsAndPaintsActualHeaderAlpha
    compactStatusReflectsDocumentAndZoomControlsPreserveCenter
    categoryFlyoutsShareRowsTabsAndRetractWithoutExpanding
    navigatorTracksVisibleDocumentAndSharesContentAcrossWindows
    movingWholeCategoryColumnsPreservesRowsAndOuterEdges
    toolsDockAlongWholeColumnAndStayResizableAfterPanelLeaves
    collapsedExpandButtonDragsWithoutExpandingAndPixelsStayInPlace
    colorClicksAndCapsLockControlBrushOutline
    topMenusUseNativeWindowsAboveFloatingPanels
    panelsReturnToCanvasOnlyAndEmptyWorkspaceEdges
    uiScaleAppliesToMainPanelAndToolWindowsWithoutChangingLayout
    menusReopenWithoutGhostsAndFloatBesidePanels
    layerControlsCommitOnceAndWorkInFloatingPanels moveToolMouseKeyboardAndPositionLock
    transparentCanvasAndNavigatorUseCheckerboardWithoutChangingPixels
    groupsCollapseMoveUndoAndSaveWorkAcrossFloatingPanels
    masksDefaultsDepthAndDragDropWorkAcrossFloatingPanels
    inlineMasksClippingAltClicksAndOpaquePreviewsWorkInFloatingPanels
    referenceWorkspaceDockingAndColorPicker
    defaultLayoutRestoresTwoDockedColumnsAndMenuEntry
    toolStripFloatsDocksPersistsAndTabsJoinContent
    brushLibrarySettingsAndEnginePreviewsShareSelectionAcrossWindows
    lassoPolygonAndMarqueeShareOptionsHistoryAndPersistence
    denseLassoPaintingUpdatesFramesAndRestoresSelectionAfterUndo
    bucketOptionsMouseTabletAndFloatingCanvasFillOnce
    polygonDoubleClickClosureAndTabletFreehandUseSameInputPath
    selectionsDragCombineUndoConstrainAndPersist
    panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation
    textFieldsKeepSpaceAndHistorySelectsDirectly
    editMenuOpensKeyboardShortcutList
    selectionToolVariantsUseCornerMarkAndRightClickPanel
    closingDockedCategoryKeepsOtherHeightsAndFullToolColumn
    layerThumbnailsUpdateWithoutRebuildingRows
    categorizedMenusHoverIntoCompactNativeSubmenus
    selectedLayersDeleteDragAndGroupChoicesAreAtomic
    newGroupContainsWholeSelectionFromBothUiEntrypoints
    layerBlendHoverPreviewsWithoutHistoryAndCommitsOnce
    firstLayersPanelOpenIncubatesWithoutBlockingTheEventLoop
    altEyedropperSamplesWithoutHistoryAndBracketKeysResize
    selectionOutlineMarchesWhileVisibleAndStopsOtherwise
    shiftDragConstrainsSelectionToSquareAndCircle
    -o "${CMAKE_BINARY_DIR}/qt-ui-highdpi.txt,txt" -o "-,txt")
set_tests_properties(qt_ui_highdpi PROPERTIES TIMEOUT 90
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;QT_SCALE_FACTOR=2")

if(MSVC)
    foreach(target IN ITEMS drawverse_ui drawverse qt_ui_tests)
        target_compile_options(${target} PRIVATE /W4 /WX /utf-8)
    endforeach()
else()
    foreach(target IN ITEMS drawverse_ui drawverse qt_ui_tests)
        target_compile_options(${target} PRIVATE -Wall -Wextra -Werror)
    endforeach()
endif()

# Dynamic Qt keeps the UI kit replaceable. Stage its runtime and QML imports for direct launch.
if(WIN32)
    get_target_property(qt_qmake Qt6::qmake IMPORTED_LOCATION)
    get_filename_component(qt_bin "${qt_qmake}" DIRECTORY)
    find_program(qt_deploy NAMES windeployqt HINTS "${qt_bin}" REQUIRED NO_DEFAULT_PATH)
    add_custom_target(drawverse_qml_preview_runtime
        COMMAND "${qt_deploy}" "$<IF:$<CONFIG:Debug>,--debug,--release>" --no-translations --qmldir "${CMAKE_CURRENT_SOURCE_DIR}/qml"
                "$<TARGET_FILE:drawverse_qml_preview>"
        DEPENDS drawverse_qml_preview drawVerseLive VERBATIM)
    add_custom_target(drawverse_runtime
        COMMAND "${qt_deploy}" "$<IF:$<CONFIG:Debug>,--debug,--release>" --no-translations --qmldir "${CMAKE_CURRENT_SOURCE_DIR}/qml"
                "$<TARGET_FILE:drawverse>"
        DEPENDS drawverse drawVerseLive drawverse_license VERBATIM)
    add_custom_target(deploy_qt ALL
        COMMAND "${qt_deploy}" "$<IF:$<CONFIG:Debug>,--debug,--release>" --no-translations --qmldir "${CMAKE_CURRENT_SOURCE_DIR}/qml"
                "$<TARGET_FILE:qt_ui_tests>"
        # windeployqt selects qwindows by default; Qt Test explicitly uses offscreen.
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different
                "${qt_bin}/../plugins/platforms/qoffscreen$<$<CONFIG:Debug>:d>.dll"
                "$<TARGET_FILE_DIR:qt_ui_tests>/platforms/"
        DEPENDS drawverse_runtime qt_ui_tests VERBATIM)
else()
    add_custom_target(drawverse_runtime DEPENDS drawverse drawverse_license)
    add_custom_target(drawverse_qml_preview_runtime DEPENDS drawverse_qml_preview)
endif()

# Manual investigation only: excluded from default builds and CTest.
option(DRAWVERSE_G0_EXPERIMENT "Build opt-in same-window GPU composition proof (Qt 6.6+)" OFF)
if(DRAWVERSE_G0_EXPERIMENT)
    if(Qt6_VERSION VERSION_LESS 6.6)
        message(FATAL_ERROR "G0 QRhi proof requires Qt 6.6+ GuiPrivate; production Qt 6.5 CPU support is unchanged")
    endif()
    qt_add_executable(qt_gpu_composition_probe EXCLUDE_FROM_ALL tests/gpu_composition_probe.cpp)
    target_compile_features(qt_gpu_composition_probe PRIVATE cxx_std_20)
    target_link_libraries(qt_gpu_composition_probe PRIVATE Qt6::Quick Qt6::Test Qt6::GuiPrivate)
    set_target_properties(qt_gpu_composition_probe PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")
    qt_add_shaders(qt_gpu_composition_probe g0_shaders PREFIX "/g0" BASE "${CMAKE_CURRENT_SOURCE_DIR}/shaders"
        ${_drawverse_move_shader_options} GLSL "300es,330" FILES shaders/g0.vert shaders/g0.frag)
    qt_add_executable(qt_gpu_composition_baseline EXCLUDE_FROM_ALL tests/gpu_composition_baseline.cpp)
    target_link_libraries(qt_gpu_composition_baseline PRIVATE drawverse_ui Qt6::Test)
    set_target_properties(qt_gpu_composition_baseline PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")
endif()

qt_add_executable(qt_brush_interaction_baseline EXCLUDE_FROM_ALL tests/brush_interaction_baseline.cpp)
target_link_libraries(qt_brush_interaction_baseline PRIVATE drawverse_ui Qt6::Test)
execute_process(COMMAND git rev-parse HEAD WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}" OUTPUT_VARIABLE _interaction_revision OUTPUT_STRIP_TRAILING_WHITESPACE)
target_compile_definitions(qt_brush_interaction_baseline PRIVATE
    DRAWVERSE_INTERACTION_BASELINE="7f5bd4c3acd507fc24069350a7a66a276b992976"
    DRAWVERSE_INTERACTION_REVISION="${_interaction_revision}")
set_target_properties(qt_brush_interaction_baseline PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

qt_add_executable(qt_interaction_trace_tests EXCLUDE_FROM_ALL tests/interaction_trace_tests.cpp)
target_include_directories(qt_interaction_trace_tests PRIVATE src)
target_link_libraries(qt_interaction_trace_tests PRIVATE Qt6::Test)
set_target_properties(qt_interaction_trace_tests PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

qt_add_executable(qt_color_state_tests EXCLUDE_FROM_ALL tests/color_state_tests.cpp)
target_link_libraries(qt_color_state_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_color_state_tests PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

# Manual C1 investigation, deliberately absent from default builds and CTest.
qt_add_executable(qt_layer_move_baseline EXCLUDE_FROM_ALL tests/layer_move_baseline.cpp)
target_link_libraries(qt_layer_move_baseline PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_layer_move_baseline PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

# Focused C3 probe; opt-in, no default build or performance gate.
qt_add_executable(qt_move_start_tracking EXCLUDE_FROM_ALL tests/move_start_tracking.cpp)
target_link_libraries(qt_move_start_tracking PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_move_start_tracking PROPERTIES WIN32_EXECUTABLE FALSE RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>")

qt_add_executable(qt_adjustment_tests tests/adjustment_tests.cpp)
target_link_libraries(qt_adjustment_tests PRIVATE drawverse_ui Qt6::Test)
set_target_properties(qt_adjustment_tests PROPERTIES RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin/$<CONFIG>" WIN32_EXECUTABLE FALSE)
add_test(NAME qt_adjustment_tests COMMAND qt_adjustment_tests)
set_tests_properties(qt_adjustment_tests PROPERTIES TIMEOUT 90 ENVIRONMENT "QT_QUICK_BACKEND=software" ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Test>")
