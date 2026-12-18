# 笔刷界面验收汇总

本文合并自原 `docs/validations/brush/ui/` 下的 36 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [笔刷预览刷新规则验收](#brush-preview-refresh-policy-validation)
- [画笔菜单与展开组落点验收](#brush-menu-drag-refinements-validation)
- [笔尖角度与圆度控制器验收](#brush-tip-shape-control-validation)
- [资源列表滚轮验收](#brush-resource-wheel-validation)
- [参数与资源布局验收](#brush-settings-resource-layout-validation)
- [整笔描边 Qt 验收](#brush-stroke-outline-ui-validation)
- [自动描边预设验收](#brush-auto-outline-validation)
- [画笔混合Qt入口验收](#brush-blend-ui-validation)
- [颜色动态原生Qt验收](#brush-color-ui-validation)
- [可选复合光标Qt验收](#brush-composite-cursor-ui-validation)
- [半透明图片光标Qt验收](#brush-cursor-image-ui-validation)
- [半透明图片光标：数值与原生验收](#brush-cursor-image-validation)
- [笔尖光标偏好验收](#brush-cursor-settings-validation)
- [设备动态Qt/原生入口验收](#brush-device-ui-validation)
- [双色双笔刷原生与Qt入口验收](#brush-dual-color-ui-validation)
- [第二笔尖相对尺寸原生与Qt验收](#brush-dual-size-ui-validation)
- [双笔刷原生与 Qt 入口验收](#brush-dual-ui-validation)
- [平滑收尾、缩放快捷键与色轮保存验收](#brush-follow-color-zoom-validation)
- [图片笔尖 Qt 接入验收](#brush-image-ui-validation)
- [ABR 大包兼容、画笔多选与选中导出验收](#brush-library-abr-multiselect-export-validation)
- [画笔库交互修复验收](#brush-library-interaction-fixes-validation)
- [画笔库 / 当前画笔设置验收（2026-10-09）](#brush-library-validation)
- [双色绘制删除与模式收窄验收](#brush-mode-cleanup-validation)
- [图片笔尖轮廓验收](#brush-outline-validation)
- [压力曲线入口验收](#brush-pressure-ui-validation)
- [笔刷预览轮转与 ABR 间距验收](#brush-preview-roundtrip-validation)
- [重置预设验收](#brush-reset-validation)
- [散布原生Qt验收](#brush-scatter-ui-validation)
- [形状抖动原生Qt验收](#brush-shape-jitter-ui-validation)
- [时间平滑原生桥与Qt验收](#brush-smoothing-ui-validation)
- [笔刷来源界面验收](#brush-source-ui-validation)
- [纹理原生与 Qt 入口验收](#brush-texture-ui-validation)
- [工具详细栏传递参数验收](#brush-toolbar-transfer-validation)
- [固定白色预览验收](#brush-white-preview-validation)
- [Qt Quick / QML UI 验证](#qml-ui-validation)
- [参考图 QML 与停靠验收（2026-10-09）](#reference-ui-validation)


## <a id="brush-preview-refresh-policy-validation"></a>笔刷预览刷新规则验收

2026-10-26，Windows / Qt6.8.3 / Release。设计与免刷新清单见docs/brush/ui/brush-preview-refresh-policy-design.md。

实现使用独立BrushPreviewPolicy具名规则表：关闭模块、压感、笔尖、种子、副笔尖、描边宽度与来源、标准样本各自管理。BrushLibrary setter只保存真实参数，统一changed入口比较有效预览参数；请求、原生恢复及跨工具缓存复用也使用该参数。真实执行和保存保留关闭参数，无Rust/ABI/state变化。

定向范围：16类关闭模块保留缓存与在途回包、持久化恢复关闭值及启用后失效；压感曲线、倾斜圆度最低值、喷枪、固定三值/颜色/光标/混合、零抖动种子、备用描边宽度、主副图片硬度；种子在强度非零时仍刷新；隔离工具共享等效预览、错误状态保留与旧任务拒绝；真实引擎强制重生成与保留图像相同，启用后像素不同；既有标准预览及五类白色/alpha/文档隔离回归。

首轮模型18通过/2失败均为新增持久化断言将Qt Invalid与JSON null视为不同，资源值实际均为空；改用QJsonObject比较保存语义，未更改生产校验或免刷新断言。记录artifacts/preview-policy-model-software.txt。

最终六个相关功能组（16类数据行）软件与D3D11各23 passed、0 failed，含初始化/结束；artifacts/preview-policy-final-{software,d3d11}.txt。真实引擎检查确认修改关闭参数后不新增请求，强制重新生成的PNG与原图完全一致，开启形状动态后实际PNG不同。跨工具隔离和错误状态测试确认有效参数相同时不丢缓存/错误、不拒绝正确在途回包；变化后拒绝旧token。

默认笔尖规范化不再借无效的最低圆度字段触发设备能力；预览显式保留启用倾斜/旋转动态所需的模拟样本。对应两项原有生成预览/保存重开测试软件4 passed（含初始化/结束），artifacts/preview-policy-active-device.txt。

Release应用/测试与生成头检查通过，build/bin/Release/drawverse.exe于2026-10-26 22:21:12更新，最终构建日志artifacts/preview-policy-delivery-build.log；diff检查通过。没有运行全套或Rust/四ABI构建（此次无Rust/ABI变化）。没有新增实体笔输入或性能计时结论。

### 2026-10-27 压感开关免刷新

统一规则表以standard-pressure替代原先仅关闭时忽略曲线的规则。主笔尖、副笔尖和描边来源笔尖的标准预览固定开启大小/流量线性压感，不使用不透明度压感或用户曲线/最低值；真实笔刷和保存数据仍使用用户值。缓存键与实际预览请求同时规范化，避免重新生成后出现不同图像。

按用户要求仅做最小验证：三项开关及曲线修改保留在途token和已生成图像，保存重开保留真实开关/曲线；既有条件规则回归；真实引擎修改后强制生成PNG完全一致；既有压感编辑器/导出导入及实际笔触alpha验证通过。四个功能在软件与D3D11各6 passed（含初始化/结束）、0 failed，日志artifacts/preview-pressure-{software,d3d11}.txt。未新增实体笔验收或性能计时。

Release应用/测试构建及生成头检查通过，日志artifacts/preview-pressure-build.log；标准build/bin/Release/drawverse.exe更新于2026-10-27 01:00:08。无Rust源码/ABI1.80/state45变化，未跑无关全套。

### 2026-10-28 滑条最小回归

brushSliderPreviewWaitsForRelease 与 brushSettingsCreatesOnlyActiveCategoryAndLabelsChoices（新增真实滑条按住 200ms/松开检查）软件及 D3D11 各两项通过。参数实时改变、拖动保留图片且零请求、释放一次请求及无变化不重绘。旧 brushPresetsKeepIndependentSettingsAndRejectStalePreviews 半径预期48/实际24断言失败保留于 build/bugfix-ui-software.txt，未修改该断言，不报告全套通过。


## <a id="brush-menu-drag-refinements-validation"></a>画笔菜单与展开组落点验收

2026-10-18，Windows，对应[设计](../../brush/ui/brush-menu-drag-refinements-design.md)。

- `brushLibraryShiftControlSelectionAndRootReorder` 通过：真实画笔 DropArea 行级回调和 footer 根级回调均无 `root is not defined` 或隐式参数警告；无组时根级重排正常。
- 同一用例验证独立 `brushPresetContextMenu` Window 弹层、紧凑菜单项、新导出文案，以及无组时“移动到组”禁用。
- `expandedGroupLowerDropInsertsFirstForBrushesAndLayers` 通过：画笔和图层都从展开组的标题下半部拖入，元素成为该组第一个子项，且没有 QML 警告。
- 既有画笔组树、搜索、滚动、滚轮拖动和多选测试继续通过。Windows Release 完整构建成功。

未运行全量测试、跨平台、实体设备或 GPU 验收。

2026-10-21追加：删除用户截图中尾部可见固定拖放条；同一`brushLibraryShiftControlSelectionAndRootReorder`断言旧条不存在，改在自然空白区真实拖放，软件与D3D11均通过，多选、行级重排、菜单和警告检查保持。Release构建成功；旧`drawverse.exe`被运行窗口锁定，主程序另输出同目录`drawverse-next.exe`，不关闭用户窗口。此次没有ABI或算法变化。


## <a id="brush-tip-shape-control-validation"></a>笔尖角度与圆度控制器验收

设计：[笔尖角度与圆度控制器](../../brush/ui/brush-tip-shape-control-design.md)。

2026-10-21 更新：真实鼠标连续 20 次移动期间，方向盘显示达到 90°，核心参数仍为 0°，settingsChanged/selectedPreviewChanged 均为 0；释放后均恰好一次，参数为 90°。原角度、旋转圆度、边界、数值同步与主/第二笔尖独立两个用例在软件 Qt 和 D3D11 各通过，Release 构建通过。ABI1.74/state44 不变；本项减少完整预览请求，未声称实体持续输入性能已经验收。

2026-10-20，Windows Release，Qt 6.8.3。

- `qt_workflow_tests tipShapeDialDragsAngleAndRotatedRoundness`：真实鼠标拖动角度至 90°，沿旋转后的短轴改圆度，1% 下限与拖出圆盘恢复 100%，释放后移动不改值；外部参数更新、右侧输入双向同步与 0/101% 输入拒绝通过。
- `tipShapeSettingsShareControlAndPreserveIndependentParameters`：实际设置面板主/第二笔尖接入、参数独立、已有来源隐藏、导入小数不因显示被量化、snapshot/restore 保持通过。
- `brushScalarControlsCommitIntegerDisplayUnits`：原设置页整数参数回归通过；无窗口装配的旧 ScrollView `contentWidth` 绑定环警告仍出现，本项未修改该布局。
- 上述三项在软件后端通过；前两项在实际 D3D11 后端通过，硬件截图目视确认椭圆、短轴手柄、箭头和数值排布正确。
- `cmake --build build/qt --config Release --target drawverse qt_transform_tests qt_selection_tests qt_workflow_tests -- /m:1` 通过，产物 `build/qt/bin/Release/drawverse.exe`；附带构建不代表运行了变换/选区测试。生成头一致性检查通过。

没有改变 ABI 1.71、笔刷 state/behavior 或 VBR 格式，没有新增笔刷 GPU 计算。未跑全量、跨平台或实体数位笔测试。前一轮长任务/移动/选区/快捷键/历史/描边等事项不包含在此项完成结论中。


## <a id="brush-resource-wheel-validation"></a>资源列表滚轮验收

2026-10-21，Windows Qt 6.8.3 Release。

用实际共享 Picker 嵌入可滚外层，100 个资源、首尾各连续 50 个原生 QWheelEvent，验证内层到边界、外层位置不变；补充 pixelDelta 与 ScrollMomentum、区域外滚轮仍移动外层以及无 QML 警告。

软件 Qt 和 D3D11 均通过。共享图层行的紧凑组/原位改名两项软件回归也通过。Release 程序与工作流测试构建通过，输出 `build/qt/bin/Release`。未覆盖实体触摸板手感和跨平台。


## <a id="brush-settings-resource-layout-validation"></a>参数与资源布局验收

2026-10-19 Windows Release，对应[设计](../../brush/ui/brush-settings-resource-layout-design.md)。

公共`ParameterSlider`已用于双重笔刷、相对百分比、纹理、笔尖、传递、湿混、平滑和描边。标题/减号输入框加号同排、滑条下一排；支持小数，百分比输入仍保留比滑条更大的范围。窄面板首次测试发现输入框溢出，限制行最小宽度并恢复66px输入宽度后通过。

资源选择复用`BrushResourcePicker`，笔尖/纹理/双重笔刷页首显示64px方形缩略图、展开箭头与右侧加减图标。展开后为可滚动方阵，使用GridView可视委托，收起不创建资源网格，不显示图片编号。重命名/保存笔刷、新建/重命名组使用共享`PanelDialog`与`Popup.Window`，按屏幕空间置于面板左右，避免面板裁剪。

Release构建通过；8项Qt专项通过，记录`artifacts/resource-layout-qt.txt`：同排几何及资源入口优先、独立弹窗的实际窗口身份与面板旁落点、已有笔刷小数、相对百分比、实际资源缩略图/选择/新目录像素、双击改名、纹理键盘输入/预览/交换、分类延迟创建，以及整笔描边回归。相关用例无QML警告。未运行全量check、跨平台、实体设备或GPU。


## <a id="brush-stroke-outline-ui-validation"></a>整笔描边 Qt 验收

2026-10-19 Windows Release，对应[设计](../../brush/ui/brush-stroke-outline-ui-design.md)。

`cmake --build build --config Release --target qt_ui_tests`通过；ABI生成头一致。Qt专项三项通过（`artifacts/outline-qt.txt`）：

- state41完整关闭值、复制基线、重置、纯参数包往返；未知字段与舍入前超界原子拒绝；已有笔刷快照不随源删除改变。
- 真实Main描边分类、位置回写、白色异步预览、红笔蓝描边像素、单历史撤销重做、VBR新目录像素一致、关闭描边后保存重开。无QML警告。
- 已有图片笔刷与纹理两类来源从VBR进入全新资源目录，真实白色预览与画布像素一致；脱离主笔尖引用后仍完整导出来源图片。

Qt同时要求`STROKE_OUTLINE`、`BRUSH_GROUP_STATE`和`BRUSH_GROUP_PACKAGE`能力。原生分组入口保留完整字段，专用预览采用描边入口。没有改变ABI/state/VBR版本。未运行全量check、实体输入、跨平台或GPU；核心不支持的湿混/蒙版等组合仍明确拒绝。


## <a id="brush-auto-outline-validation"></a>自动描边预设验收

2026-10-15，Windows/MSVC/Qt6.8.3 Release，现有ABI1.48/state16/VBR1.14。只运行相关最小回归，未运行完整tools/check.py。

- outlineTemplatesAreAtomicIndependentResettableAndBounded通过：两个模板完整定义/唯一用户UUID/一次发布，原自定义参数保持、工具模式及光标不变，关闭编辑后重开恢复完整基准、VBR导入基准、1024上限无任何状态变化。
- outlineButtonsPressureCaptureCrossingsExchangeAndHistory在DPR1/2均通过：真实点击两个按钮、真实引擎预览；压力0.5时主半径6px、固定第二半径10px与跟随8px的实际像素边界；起笔后切换另一模板仍保持已捕获固定宽度；单条历史/真实undo与redo；交叉回笔内部只有主色、40%整笔不透明度最高103/255；导出VBR后独立客户端整幅RGBA一致；保存关闭重开完整resetState恢复。
- DPR2另跑双色入口与图片双笔刷/来源页重置两项回归通过。日志artifacts/brush-auto-outline-{1,2}.txt；Release构建成功，git diff --check通过。

第一次UI点击在分类布局更新之前未触发，测试等待按钮几何及下一帧后正常触发；没有用直接调用替代按钮点击。无Rust算法/ABI/格式变化，本轮不重复全内核矩阵。复合光标仍仅显示主笔尖，非分隔绘制、收尖、湿混与高级ABR等继续后续。


## <a id="brush-blend-ui-validation"></a>画笔混合Qt入口验收

2026-10-14，ABI1.44入口（本轮最终构建ABI1.45含平滑曲线）。画笔27模式真实写入目标层；工具状态brushTool独立持久化、文档共享及写入者移交，预设/完整重置基准/VBR不保存临时模式。擦除和涂抹显式正常，不丢画笔选择。非正常预览在同一目标层生成有色底，排队捕获模式，改变模式使全部旧token失效。

最小Qt回归：brushWriteBlendIsStrictGlobalToolStateOutsidePresets、brushBlendToolbarPreviewCaptureHistoryAndSharedPersistence，在DPR1/2通过；实际菜单选择、Multiply/Screen真实预览及像素、修改模式的在途捕获/下一笔/历史、预览不改主文档、擦除正常/菜单可见性、多文档及写入者移交、最后新值26真实后台保存和重开、严格非法及旧状态/token验证。双笔刷、曲线、重置与涂抹相关DPR2回归通过。Release Qt与生成头检查通过，四个C/C++静态/动态ABI smoke通过。

仅对应阶段验证，未运行tools/check.py全仓；双色贡献/自动描边、平滑路径IO/Qt、湿混、ABR完整动态映射继续后续。


## <a id="brush-color-ui-validation"></a>颜色动态原生Qt验收

2026-10-14，Windows11 / Rust / MSVC / Qt6.8.3。ABI1.41、state10/VBR1.8/behavior7/color-dynamics。设计见 [入口](../../brush/ui/brush-color-ui-design.md)。新增24字节背景DTO和新prepared导出，旧ToolDesc/入口尺寸语义保留；旧入口白色背景。Qt启动至少ABI1.41。

完成：颜色分类/启用/逐笔尖与整笔/前景背景和HSV抖动、通用百分比输入滑动条及1秒提示；模块关闭可继续编辑参数且不自动启用，同时解除散布和形状父组禁用。独立每预设对象、完整seed/model/关闭值、目录与批量最高版本、复制/恢复和VBR交换。真实绘画同时捕获当前两色，隔离预览固定红/蓝示例沿Rust同一程序。解除库package临时拒绝。

实际检查：

- Qt Release构建和生成头严格检查通过。
- `colorDynamicSettingsUseCapturedForegroundBackgroundAndRoundTrip` 在DPR1/2通过：真实分类/开关/比例输入/关闭编辑、频率、坏模型/越界/种子及旧版本原子拒绝、默认归零/切换复制、混合目录和批量导入、完整模型/种子VBR与重开；真实预览变化；起笔后两色改绿并关闭模块，本笔仍保持红蓝多色/绿色为零、25%透明度上限、精确撤销重做。
- 相关Qt：形状抖动、散布（均新增关闭字段仍可编辑断言）、压力曲线、图片交换（新增启用颜色与红/蓝工具输入，删除来源后新目录真实像素一致）、ABR来源范围（新增关闭颜色及seed，来源基线保持）、实时数位笔姿态，共7个不同UI测试通过，无QML警告。日志本地 `artifacts/color-ui-tests.txt` / `color-ui-final.txt` / `color-ui-dpr2-final.txt`，不提交产物。
- `paint-ffi --test async_session background_prepared_begin`：1项通过。新背景DTO size/reserved/NAN/NULL拒绝且sequence归零，调用方两色修改及库销毁后真实异步笔触保持；旧入口白色与新入口蓝色生成不同实际帧。既有准确修订/库销毁回归 `prepared_preset_begin_uses_exact_revision` 1项通过。
- `paint-ffi --test brush_source`：7项通过，颜色公开包读写保留模型/完整seed/关闭值、caller尾部不改，旧来源/压力/设备/散布/形状路径保持。
- 三包all-targets clippy（`-D warnings`）、Rust格式化通过；C/C++静态/共享ABI smoke 4项通过，COLOR_DYNAMICS位及24字节背景布局检查。

未跑完整 `tools/check.py`，实体设备/跨平台与本模块专项性能未验证。颜色模型仍是明确的linear-hsv-v1，不宣称PS感知HSV一致；VBR不含用户工具两色。运行时随机序号不持久化。ABR动态映射、纹理/双笔刷/平滑收尖/湿混和完整格式冻结继续后续，不代表完整系统验收完成。


## <a id="brush-composite-cursor-ui-validation"></a>可选复合光标Qt验收

2026-10-15，Windows/MSVC/Qt6.8.3 Release，消费ABI1.49，无state/VBR或新ABI变更。本轮只运行相关最小回归，未运行完整tools/check.py。

- DPR1五个用例全部通过：compositeCursorPreferenceIsOptionalStrictAndOutsidePresets、compositeCursorOptionalPressureImagesAndCapturedStroke、liveTabletPoseTracksTiltRotationPressureAndCapturedStroke、imageBrushCursorPreservesHolesTransformsAndScreenWidth、tabletHoverTracksOutlineThroughWindowAndItemDelivery。
- DPR2四个用例全部通过：复合光标、数位笔动态、图片轮廓和brushCursorPreferencesAreGlobalPersistentAndNeverExported。日志artifacts/brush-composite-cursor-ui-{1,2}.txt；Release构建及git diff --check通过。
- 默认关闭、严格布尔/旧配置默认值、目录与VBR定义不变、重置不清全局偏好、关闭重开保存；实际QML点击通用开关。
- 实际原生姿态：主24px/第二32px，半压固定第二20px与跟随16px；简化显示32px标称；第二独立旋转90度/圆度0.5；在途切换预设仍保持捕获几何。灰度、裁切、关闭和橡皮不显示第二圈，仅悬停选项在绘画时隐藏。
- 两张不同PNG生成不同SVG轮廓；关闭复合光标时第二轮廓未生成，开启后加载；当前和在途主/第二身份分开保持，绘画中改回程序笔尖仍用原图片，抬笔后释放捕获显示。截图artifacts/brush-composite-cursor-ui-{1,2}.png已目视检查，两套轮廓及DPR固定线宽正确。
- 数位笔伴随Hover事件不再按鼠标样本覆盖姿态；旧用例显式指定真实鼠标设备、把物理指针与模拟样本对齐到像素格，并在异步位置投递结束后发送一对方向样本。保留原旋转/倾斜/压力/在途/鼠标接管断言，新增数位笔设备Hover保留姿态断言。没有跳过失败项或改用纯数据断言替代显示检查。

这是基础笔尖复合轮廓，不预演随机散布/形状抖动、时间平滑队列或独立路径的全部当前印章。实体数位板和其他平台未在本轮验证；非分隔绘制、收尖、湿混及高级ABR等完整目标继续后续。


## <a id="brush-cursor-image-ui-validation"></a>半透明图片光标Qt验收

2026-10-17，Windows。对应[Qt设计](../../brush/ui/brush-cursor-image-ui-design.md)及[原生验收](ui.md#brush-cursor-image-validation)。ABI1.53已被Qt后台实际消费，设置页“光标与预览”新增“半透明图片”、不透明度滑条和数值百分比。默认关闭/25%，范围1–100%，通用复选框/1000ms提示；窄列采用分行布局。无新ABI、state或VBR变化。

全局cursor.image/imageOpacity严格验证，缺失使用false/25；复制、重置、原生规范化与预设交换均不写入这些显示设置。DocumentManager既有偏好同步/单写入者复用新字段，关闭重启保持。图片固定白色及实际基础alpha，当前前景/背景、工具混合不重建图片；实际绘画像素和预览请求保持独立。

后台每轮最多处理一个PNG请求，需求仅当前/在途主副的去重最多4个身份。结果只按仍有效身份采用，当前及在途分别读图，关闭/简化清空Qt需求与结果；副角色要符合复合、双色溢出及工具条件。在途重新打开开关从原捕获身份恢复；失败按身份记录，不随每次鼠标移动反复生成。QML Image关闭全局缓存、隐藏时释放source，仅对256边单位直径图做大小/圆度/旋转及缩放变换，不重复套原始长宽比。几何轮廓可独立关闭，图片未就绪且没有其他定位显示时回退系统十字。

起笔时已有catalog/session锁，原轮廓队列可以更新，但不能同步发图片显示通知触发原生姿态重入；图片更新移到起笔锁释放且drawing已捕获之后。End/Cancel清除在途身份并切回当前需求，旧结果不覆盖其他身份。缺失资源导致准备失败时沿用已有原生最后合法状态恢复；被淘汰身份的图片错误同样丢弃，不强行覆盖已恢复的当前光标。

实际最小结果：

- 新Qt 2项通过：偏好默认/严格类型和有限整数范围/旧配置缺省/失败原子保持、复制重置、无预设或VBR污染/无真实笔刷预览通知；真实QML复选框、白色PNG全覆盖/孔洞、73%叠加、图片独立轮廓、角度/圆度、CapsLock和吸色接管、简化/仅悬停、参数切换及开关重开。
- 实际绘画中主副不同图片各自捕获；切换两角色为程序笔尖仍显示捕获图，关闭复合或图片后再打开恢复原图；取消后只显示当前资源。源资源缺失触发原生错误并恢复合法定义，过期错误不替换当前光标。通过真实DocumentManager新建另一文档检验偏好双向同步，全部关闭/销毁后重新创建客户端检验磁盘重启保存。
- 实际窗口截图前后对照，白色图片使棋盘格对应像素亮度提高，当前画布revision/历史在显示设置操作间不变。最终`brush-cursor-image-ui.png`人工查看：透明孔洞、白色叠加及窄列百分比控件可见。截图为显示层，不进入文档像素或导出。
- 环境倍率1：新2项加旧图片轮廓/复合捕获/全局偏好/数位笔悬停4项，共6功能用例通过（含init/cleanup为8 passed）。环境倍率2：新2项再通过（含init/cleanup为4 passed），有独立实际窗口截图；这是Qt环境倍率，不能宣称所有实体设备DPI/驱动认证。
- 最终Windows Release、生成头检查及4项C/C++ static/shared ABI通过。Rust没有修改，未重复无关Rust整套或Qt全套。用户自行进行整体Windows硬件手感验收，跨平台后置。

验收修正记录：新测试最初误用不存在的三参数newDocument、混合auto类型声明和setEyedropperTool，分别改为真实建层/删背景流程、分开声明和activate接口后编译通过。副资源清空原来传空字符串，按既有格式改为null。缺失资源原先断言图片错误必然常驻，但原生准备会先恢复合法定义，改为验证实际错误与恢复；两个独立客户端原先被误认为自动同步，改用应用真实DocumentManager路径验证。没有通过放宽生产校验或删除原需求来规避失败。

本机日志：`artifacts/brush-cursor-image-ui-{build-final,qt-console,qt-2-console,abi}.log`及`brush-cursor-image-ui-qt.txt`、`brush-cursor-image-ui-qt-2.txt`；截图`brush-cursor-image-ui.png`/`brush-cursor-image-ui-2.png`不入库。基础图片显示已接通，随机/纸纹/最终混色印章预演不在此模式内。其他剩余系统功能继续见[清单](../../planning/brush-system-remaining.md)。


## <a id="brush-cursor-image-validation"></a>半透明图片光标：数值与原生验收

2026-10-17，Windows。对应[设计](../../brush/ui/brush-cursor-image-design.md)，源码已包含在用户提交`646648b`中，本记录补齐实际验证。当前完成BrushMask显示图、资源缓存及ABI1.53原生查询；Qt图片显示、透明度偏好和当前/在途四身份消费尚未接入，不能据提交标题或本阶段测试宣称界面功能完成。

内核对基础双线性覆盖做有理面积积分，重复边界样本、单位直径居中透明留边，256×256 straight RGBA8/RGB固定白色。放大不采用方块状最近像素，缩小保留面积贡献；不是特定画布尺度/纹理/散布后的最终印章。每轴线性基函数积分采用整数权重，最大资源的u64累计、访问及输出有界。

资源按不可变ID缓存已编码PNG，8项/4MiB、单项512KiB；只保留编码结果，原BrushMask及mip仍可释放。缓存未命中走原内容哈希校验，读取/编码错误或取消不安装部分结果；命中复用已验证结果，不承诺每次重新检查磁盘。取消仅在有界生成/编码前后检查。

`paint_brush_library_tip_cursor_png`沿用caller-owned字节缓冲：容量查询/不足只返回完整required，不复制部分内容；其他失败required清零。新feature bit48与固定图边常量已发布，生成头来自paint-api-gen。没有新DTO或state/VBR变化，不修改图层、画布历史、预设修订或载色工具。

实际结果：

- 新内核5项通过：0/1/128/254/255覆盖、非方形完整256²像素对照双线性参考、奇数比例边缘积分对称、512²棋盘细节平均、4096×1/1×4096薄笔尖非零面积、权重单位分解及4096²最大资源不溢出。原覆盖保持不变，RGB全为白色。
- 资源9项通过（新2/旧7）：三种输入解释生成后PNG解码与内核全部像素一致；LRU淘汰/同身份Arc复用/原mask弱引用及驻留释放、取消、非法ID、缺失和损坏资源拒绝、修复磁盘后重新生成成功；原始PNG字节不变。旧资源导入/预算/轮廓用例保持。
- 公开资源ABI3项通过（新2/旧1）：1.53/bit48能力、字节结果、PNG尺寸、容量哨兵/无部分写入、空buffer及异常长度、错误required归零、预设数量/revision保持；源文件删除、原库销毁后共享资源库仍可查询，陈旧句柄拒绝。原图片导入/轮廓及资源共享用例通过。
- 旧Rust图片轮廓4项通过。paint-core/paint-io/paint-ffi全目标Clippy `-D warnings`通过。自动生成头已重新生成，Windows最终Release/头字节检查及4项C/C++ static/shared ABI通过；C/C++均调用新增接口检查旧库未绑定资源时的错误，C检查新版本/能力。
- 既有Qt两项通过（含init/cleanup为4 passed）：`imageBrushCursorPreservesHolesTransformsAndScreenWidth`与`compositeCursorOptionalPressureImagesAndCapturedStroke`，检查旧图片孔洞/变换/屏幕线宽、复合压力和在途图片捕获。它们仍显示旧轮廓，不是新增半透明图片Qt功能验收；未运行无关Qt全套、跨平台或整体硬件验收。

首轮新增ABI测试误用不存在的库信息count字段，编译明确失败，改为实际preset_count后通过。数值初稿为源常量格面积平均；复核放大小图片会产生方块后，在发布验收前改为基础双线性重建的精确面积积分，并重新运行核心/IO/公开接口及Clippy。没有把旧测试结果用于宣称新算法通过。

本机日志：`artifacts/brush-cursor-image-{core,io,public,clippy,header,old-outline,release}.log`，不入库。整体Windows设备手感由用户自行验收，跨平台后置。下一阶段接Qt偏好、后台身份与白色叠加，完成实际界面验证后再更新[剩余清单](../../planning/brush-system-remaining.md)为用户可用。


## <a id="brush-cursor-settings-validation"></a>笔尖光标偏好验收

2026-10-13：全局轮廓/简化圆形/中心十字/仅悬停/1–3像素线宽/内外轮廓颜色已实施。默认实际笔尖形状、黑白双线、无中心十字；独立于 VBR 和预设。光标编辑不使笔触预览失效；液化/CapsLock/临时工具保持优先级。

多文档笔刷状态同步并只经一个后台 worker 顺序保存，写入者关闭后排空保存队列再移交，最近快照供新文档继承。修复不同文档保存旧副本覆盖全局参数的可能性。

验证：Release Qt 构建与生成头检查通过；六项相关原生 Qt 测试通过（8 pass 含初始化/清理）：新增光标偏好持久化/非法原子恢复/不进入 VBR、轮廓和中心、绘画时隐藏恢复、CapsLock、简化圆形、多文档实时共享、关闭首文档后写入移交/第三文档继承/重新启动恢复；既有数位笔悬停、真实笔尖像素/预览、旧预设、画笔橡皮共用、跨窗口面板测试继续通过。

日志 `artifacts/brush-cursor-*`。本模块无 ABI/内核算法变更，未重复 Rust 全套或完整仓库测试。图片轮廓/半透明图片及硬件倾斜动态仍待相应引擎模块实施。


## <a id="brush-device-ui-validation"></a>设备动态Qt/原生入口验收

2026-10-14，ABI1.37 / DEVICE_TIP_DYNAMICS=4294967296（u64），DTO不变。Qt接state7/VBR1.5/behavior4，旧package临时拒绝已解除。形状动态提供角度来源、倾斜圆度和最低比例，关闭保留编辑数据，默认回退不升级旧状态。每预设配置随复制/选择/持久化与原生修订；Qt不执行几何算法。

最小实际验证：

- Qt `deviceDynamicSettingsSaveExchangeAndExecuteCapturedGeometry`：鼠标点击角度选项与圆度开关、关闭保持最低比例、复制、坏setter/旧state6保持状态、默认配置回到旧版本、原生VBR往返通过；旋转开启与关闭得到不同的真实预览PNG，实际90°设备输入写出旋转椭圆像素，起笔后改配置不影响已捕获笔触；关闭并重新创建客户端恢复最低比例/角度来源/大小。没有用QML模拟笔触。
- `pressureCurveEditorPersistsAndExchangesNativeCurves`、`proceduralBrushTipPersistencePreviewCursorAndPixels`、`vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval`、`vbrSourceScopeAndFreshStorePreserveOriginalAfterCurrentTipChanges`共4项旧Qt回归通过；合计5项，记录在本地 `artifacts/brush-device-ui-tests.txt`，无QML警告。
- FFI `brush_source` 4项通过，设备包原生读写与恢复Direction配置实际成功，剩余caller缓冲保持；旧压力与完整来源交换继续通过。
- Release构建及生成头检查、核心/IO/FFI all-target clippy `-D warnings`、C/C++静态/共享4项ABI smoke通过；C测试检查超过32位的新能力标记。

未运行全量tools/check.py、真实数位板/跨平台/性能基准。方向与倾斜的核心/IO像素范围见前两阶段验收，当前Qt新增实际绘画测试专门覆盖旋转通路，不能称已覆盖所有设备交互。画布轮廓仍用基础几何，下一阶段由原生pose查询接实时动态光标；不把本轮设置入口称为完整笔刷系统完成。随机、纹理、散布、双笔刷、颜色、平滑、湿混、ABR动态与分组扩展仍继续。


## <a id="brush-dual-color-ui-validation"></a>双色双笔刷原生与Qt入口验收

2026-10-15，Windows/MSVC/Qt6.8.3 Release，ABI1.48。本轮为相关最小回归，未运行完整tools/check.py。

- Rust paint-ffi：native_dual_color_preparation_capture_and_package_entry通过，准确state16准备、捕获后修改仍保留原配置、关闭值及图片资源库包导入/写入/重开；日志artifacts/brush-dual-color-ui-native.log。
- Qt DPR1：dualColorClosedValuesHighestVersionResetAndPreviewTokens、dualColorControlsTwoColorPreviewCaptureExchangeAndReopen、dualSettingsImportPreviewPixelsHistoryAndExchange，3个用例全部通过。严格字段/state15拒绝、完整基准/最高版本、旧预览票据、实际两色预览、起笔交换色不影响笔触、独立VBR像素及undo/redo、保存关闭重开。
- Qt DPR2：双色入口、图片双笔刷与重置、相对尺寸入口、工具混合缓存，共4个用例通过。真实点击验证双笔刷页重置隐藏，来源与兼容页可见且能恢复完整资源/参数；历史不变。截图artifacts/brush-reset-source-{1,2}.png和brush-dual-color-ui-{1,2}.png。
- 4项静态/共享C/C++ ABI烟雾检查通过；生成头--check通过；Release构建成功；paint-ffi全目标clippy -D warnings通过。

当前模型为整笔隔离双色合成，工具模式预览仍固定正常，实际两色不写入预设。双色橡皮/涂抹明确拒绝。自动描边快捷预设、组合光标、非分隔逐印章模型、真实数位板与跨平台、完整湿混和高级ABR仍未完成。


## <a id="brush-dual-size-ui-validation"></a>第二笔尖相对尺寸原生与Qt验收

2026-10-15，ABI1.47/state15/VBR1.13/behavior12。新能力PAINT_FEATURE_DUAL_RELATIVE_SIZE，生成头更新，无DTO/导出签名变化；解除state准备/库包临时拒绝。Qt严格完整sizing镜像，完全默认省略，关闭/独立保留偏移和规则；snapshot/resetState/原生/包/预览最高版本保持。

- Qt dualSizingRetainedModesHighestVersionAndResetBaselines通过：关闭非默认、独立保留、副本完整重置基准、后续state14平滑行不降低state15、恢复、非法舍入前范围/类型/null及旧state14原子拒绝、VBR行为版本12与完整对象恢复。
- Qt dualSizingControlsPreviewCaptureExchangeAndReopen在DPR1/2通过：真实双笔刷开关与偏移输入、尺寸/宽度下拉的activated路径、窄列居中滑条/有效标称直径；真实例笔触预览变化；库包真实导出/独立客户端导入，同一实际笔触像素一致；中途改变偏移不影响捕获定义、单条历史/撤销重做、关闭配置磁盘保存与重开；QML无警告。
- 截图brush-dual-size-ui-1/2.png已检查，显示相对偏移-8px、有效标称4px、固定宽度与真实预览。没有实体数位板或跨平台交互证据，不把Qt软件窗口测试当作设备测试。
- 原生native_relative_sizing_preparation_capture_and_package_entry通过：准确state15准备/采用、编辑后旧捕获保留、含图片纹理资源导入、公开库包写入/文件恢复保持尺寸。原生测试先发现未绑定资源目录，补完整测试环境后通过。
- 相关Qt DPR2双笔刷图片/预览/像素历史/交换、平滑完整控件与保存、最高版本/重置三项通过。对应结果brush-dual-size-ui-1/2/related.txt；native/header/build/clippy/abi.log记录原生、生成头、Release应用、paint-ffi all-targets Clippy -D warnings及4个C/C++静态/共享ABI烟测通过。
- 应用未运行时更新开发目录exe/DLL，DLL与验证构建SHA256一致。

未运行全仓tools/check.py。界面尺寸与压力只声明灰度第二覆盖能力，双色贡献/上层下层模式/允许溢出/整笔分隔合成、自动描边预设及复合光标仍待完成；收尖、湿混和高级ABR也继续后续。


## <a id="brush-dual-ui-validation"></a>双笔刷原生与 Qt 入口验收

2026-10-14，ABI1.43 / state12 / VBR1.10 / behavior9。设计见 [brush-dual-ui-design.md](../../brush/ui/brush-dual-ui-design.md)。本阶段完成用户设置与原生资源交换，不代表完整笔刷系统完成。

### 已实现

- 双重笔刷分类及笔尖/设备压力/散布/形状抖动四子页；六种覆盖组合、程序与图片、独立路径及配对模型，第二直径/间距/流量与完整动态独立于主笔尖。关闭仍可编辑，图片硬度由图片决定；压力编辑器复用原控件。
- PNG 导入捕获目标预设及第二角色，改选不串预设，删除目标安全失败。主图片与纹理保持独立。完整关闭值、曲线和64位种子经复制/state12/VBR保留；非法模型、范围和第二不透明度/颜色被拒绝。
- 新默认为关闭、独立路径、24px/25%间距；默认对象可省略，显式配对不变成独立路径。旧无双对象像素与预览保持旧行为。
- 启用双笔刷时真实预览使用两者实际尺寸、统一视口缩放，修改主尺寸会改变相对第二覆盖。预览与绘画仍由 Rust 执行，光标明确只显示主笔尖。
- 库包入口解除临时拒绝，导出包含主/纹理/第二及来源基线PNG并集，同源资源只存一次；缺失资源不覆盖目标。无库资源上下文的旧程序导出接口仍明确拒绝双对象。

### 验证证据

Windows 11 / Qt6.8.3 / MSVC / 软件 Qt Quick；相关最小测试，未运行全量 tools/check.py。

```text
cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_dual --test brush_dual_path --locked
cargo test --manifest-path core/Cargo.toml -p paint-io --test brush_dual_io --test brush_dual_exchange --locked
cargo test --manifest-path core/Cargo.toml -p paint-ffi --test brush_source --locked
cargo test --manifest-path core/Cargo.toml -p paint-ffi --lib brush_preparation::tests --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings
```

分别16/6/9/11项通过；默认路径/显式配对、真实覆盖和旧像素、状态/包恢复、第二独占与三角色共享PNG、失败原子性、在途资源捕获与释放重建均有对应回归。cargo fmt通过。生成头由paint-api-gen生成，CMake严格头检查通过。

Qt Release构建通过。新增：

- `dualBrushStateRetainsClosedDynamicsAndRejectsInvalidData`：关闭配置、完整种子/曲线、复制、最高state12、配对null及VBR恢复、非法数据拒绝。
- `dualSettingsImportPreviewPixelsHistoryAndExchange`：实际分类/复选框/关闭数值输入、子页压力点/散布/形状开关；导入捕获与删除目标；真实预览及主第二尺寸比例；笔触中改配置不影响捕获的笔触；不透明度上限/真实条纹/撤销重做；删除输入后在新资源目录导入VBR绘出逐像素相同帧。

DPR1/2上述真实界面测试通过，无QML警告；截图 `artifacts/dual-ui-1.png` / `artifacts/dual-ui-2.png` 已检查，窄列数值不越界、导入/程序按钮可见，底部预览固定。既有纹理、颜色、压力曲线、来源分类回归通过。C/C++静态/动态ABI smoke共4项通过。git diff --check通过。

### 剩余范围

双笔刷组合轮廓、PS双笔刷逐像素/实体数位板手感、跨平台与总体高级组合性能仍未验收。平滑/收尖、完整湿混、ABR高级动态与旧程序/16位采样、VBR分组扩展/最终冻结继续后续；没有用局部测试宣称整个系统完成。


## <a id="brush-follow-color-zoom-validation"></a>平滑收尾、缩放快捷键与色轮保存验收

2026-10-16，按用户确认保留拖绳距离，抬笔停在当前笔画末端、不补线。对应[设计](../../brush/ui/brush-follow-color-zoom-design.md)。无C ABI、state或VBR新版本；已提交画布历史不重算。

原收尾在结束笔触时合成最多512个追赶点并连接原始终点，高参数使这段明显成为直线。现已移除此处理，使用最后实际过滤点完成正常末印章；不额外追赶压力或释放稳定距离。绘画中的位置/压力平滑和高参数延迟继续保持。稳定距离提示同步说明“不补线”。

Ctrl++、Ctrl+=及Ctrl+-在所属CanvasItem原生窗口路由，支持Shift与小键盘，只缩放当前可见画布。文档/像素/历史不变，文本输入和绘画期间不消费。颜色在共享BrushLibrary偏好快照内保存colorState前景/背景，旧字段缺省兼容；最近色统一ARGB表示并保持顺序。所有窗口通过既有单写入者同步；预设重置、原生目录和VBR不保存或回退全局颜色。正常关闭等待偏好保存队列。

最小相关验证：

- Rust平滑8项通过（artifacts/brush-follow-core.log）：新增高参数折线、Paint/Erase/Smudge结束前后真实像素不增长、远端无补线、单历史undo/redo；保留时间拆分一致、独立通道、范围/时间/预算拒绝、禁用旧像素、取消、蒙版/选区/偏移及分页。命令按brush_smoothing名称筛选，其他集成测试未执行。
- IO平滑边界/交换4项通过（artifacts/brush-follow-io.log）：完整关闭参数、非法DTO、state/VBR真实两笔及降级规则。
- paint-core all-targets Clippy -D warnings通过（artifacts/brush-follow-clippy.log）。
- Release及生成头字节检查通过（artifacts/brush-follow-release-final.log），C/C++ static/shared四项通过（artifacts/brush-follow-abi.log）。
- Windows11 / Qt6.8.3 / windows平台、software Quick、环境倍率1，4个功能用例含初始化清理6 passed、0 failed（artifacts/brush-follow-final-qt.txt）。真实鼠标/数位笔进入画布并抬笔，远端无连接；前景/背景交换和alpha、12色顺序正常关闭后重建客户端恢复，非法colorState原子拒绝、旧字段缺省及VBR/目录不含全局颜色；主窗口Ctrl+=/Shift加号/减号、浮窗小键盘及文本输入保护、中心/历史/modified/revision保持，多文档颜色和历史同步；既有平滑控件/真实预览/捕获/交换/重开回归。
- 色轮单/双击与CapsLock光标、颜色动态两色捕获及真实像素交换2个既有功能用例通过，含初始化清理4 passed（artifacts/brush-follow-color-regression-qt.txt）。

首轮测试揭示默认最近色与恢复后字符串表示不一致、QML快捷键别名路径不满足加号往返；已统一默认ARGB并改为一次原生窗口输入消费，最终结果如上。未运行无关全量或其他平台验收。合成数位笔事件不等于实体驱动认证；完整笔刷系统其他未完成范围继续后续。


## <a id="brush-image-ui-validation"></a>图片笔尖 Qt 接入验收

2026-10-13：已接入后台PNG导入（三种覆盖解释）、共享持久资源目录、v3预设草稿/有效状态保存、图片副本、程序笔尖恢复、隔离原生图片预览。导入完成按捕获的预设ID写回；16位转换信息展示在设置页。图片硬度来自覆盖，控件禁用；其他已有笔刷参数共用。

Release增量构建通过。5项相关Qt测试通过（不含init/cleanup）：新增图片导入/切换目标/副本、真实孔洞像素、实际预览、删除原图再启动、恢复程序笔尖、图片VBR拒绝且不生成文件；已有准确修订、程序笔尖、VBR程序包与全局偏好/多文档同步回归。补充资源文件丢失时配置不覆盖后，新增测试与设置页测试再次通过。

日志 `artifacts/brush-image-ui-build.log`、`artifacts/brush-image-ui-tests.txt`、`artifacts/brush-image-ui-final.txt`。Windows Qt 6.8.3软件后端；已查看 `artifacts/brush-image-settings.png.tip.png` 设置页截图。未运行完整仓库检查或跨平台/真实数位板测试。

图片准确光标轮廓、VBR图片资源包、ABR与高级动态/湿混仍未完成。当前图片光标仍沿用标称程序轮廓，不等同实际图片边界；后续原生轮廓阶段替换。图片不通过Qt绘画算法或Qt图片缓存进入文档。


## <a id="brush-library-abr-multiselect-export-validation"></a>ABR 大包兼容、画笔多选与选中导出验收

2026-10-18，Windows，对应[设计](../../brush/ui/brush-library-abr-multiselect-export-design.md)。

- 用户提供的 `MOHAN b1.2.abr` 为 34,236,324 字节，实际经过 Windows Qt 导入成功：485 个画笔、304 个资源全部进入 `MOHAN b1.2` 文件组。
- Rust `abr_conversion` 35 项、`abr_import` 12 项通过；新增极端直径/间距/圆度钳制与报告测试，既有错误范围和批次原子性测试已更新并保持通过。
- Qt `brushMultiSelectionGroupsMixedItemsAndExportsSelectedTree` 通过：Ctrl 多选提示、混选成组、组内去重、选中组子树导出、纯画笔平包导出和再导入。
- Qt `brushMultiSelectionBlocksClientPainting` 通过：多选时 `beginStroke` 被拒绝，恢复单选后可以正常绘画。
- Qt `brushSelectedGroupVbrRoundtrip` 通过：右键组导出所走的选中导出 API 生成实际 VBR，并在新库中恢复组和子画笔。
- Qt `brushLibraryShiftControlSelectionAndRootReorder` 通过：Ctrl/Shift 选择、紧凑右键菜单、无组根级拖动和真实 DropArea 路径无 QML 警告。
- 既有组树/滚动、拖拽滚轮、纹理预览版本和 ABR 来源范围测试通过。Windows Release 完整构建成功。

未运行全量测试、跨平台、实体数位板或 GPU 验收。


## <a id="brush-library-interaction-fixes-validation"></a>画笔库交互修复验收

2026-10-18，Windows，对应[设计](../../brush/ui/brush-library-interaction-fixes-design.md)。

- 使用用户提供的 `未标题画笔.abr` 临时导入验证：该画笔带纹理 `minimumDepth`，修复前预览为空并报告“预览暂不可用”，修复后预览生成成功。诊断文件未加入仓库。
- `brushTexturePreviewStateVersionIncludesDepthFields` 通过：普通纹理为 11，深度字段为 21，advanced 模式为 30，latest 模式为 31。
- `brushGroupsAppearInLibraryTreeAndSearchKeepsParent` 通过：点击组行可收起/展开，搜索保留父组，创建额外组并移动画笔后列表滚动位置保持。
- `brushAndLayerListsWheelScrollWhileDragging` 通过：画笔库与图层列表在拖拽状态接收滚轮并改变 `contentY`，拖拽坐标靠近上缘时自动向上滚动。
- Windows Release 完整构建成功，正式 `drawverse.exe` 与 Qt 测试目标均重新链接；没有运行全量测试、跨平台、实体设备或 GPU 验收。


## <a id="brush-library-validation"></a>画笔库 / 当前画笔设置验收（2026-10-09）

画笔面板按列表选择实际圆笔预设；画笔设置只编辑当前选择，已删除重复预设网格及橡皮擦卡片。停靠、浮窗、自定义画笔参数面板共用 BrushLibrary。大小为直径 1–512px，间距为直径 2.5–50%，不透明度 0–100%；核心仍接收半径、半径间距比例与透明度。修改影响下一笔，当前笔触保留开始时的参数快照。

默认四个圆笔预设，修改按预设保留；“+”可另存为自定义画笔，允许删除自定义预设。颜色、橡皮擦与移动工具保持独立状态。预览使用独立 Rust 异步 session、真实压感和透明度/间距，后台生成透明 240×60 图；半径为展示缩放，不承诺预览尺寸等于文档像素。主画布绘画时延后预览，按 token 拒绝过期结果，失败后不自动循环重试，双击设置页预览可重试。后台配置保存有失败提示。--preview / --benchmark 使用临时偏好配置，防止改变用户画笔参数。

### 通过项

- python tools/check.py：165 项 Rust、生成头检查、四组 C11/C++20 ABI、28 项 Qt 行为及 11 项两倍 DPI 测试完整通过（Qt 日志含初始化/清理为 30/13），六个 CTest 目标全部通过。
- 新增预设独立参数、重命名/复制/删除、持久化、坏 JSON/非有限数、过期预览拒绝及失败停止重试测试。
- 实际跨窗选择、设置页键入大小、名称同步、透明度/间距预览像素变化、半透明笔触真实绘画、退出重开恢复参数通过。预览期间主文档 revision、撤销深度及 modified 不变。
- Windows 原生截图已目视检查：artifacts/brush-final.library.png、brush-final.settings.png；由 Qt 渲染，未使用 PS 截图作为笔刷资源。
- 完整测试结束后单独运行 600 点原生绘画基准：DPR 1.5、输出 1054×703、303 次更新，更新间隔 p50 16ms / p95 17ms，GUI tick p95 9ms，进程累计 CPU 281.25ms，墙钟 6354.7ms，无错误。前模块同分辨率 CPU 234.375ms、p95 17ms；累计 CPU 包含启动、配置及退出且有运行波动，不作逐笔延迟承诺。

日志：artifacts/brush-library-check.log、brush-library-native.txt、brush-library-performance.json。构建/运行/测试命令沿用 README。

本轮 Rust/C ABI 无修改，使用现有 ABI 1.7 及圆笔引擎。纹理、散布、角度/圆度、硬度、混色笔刷和 ABR 尚未实现，因此没有显示对应假控件；后续需核心笔刷模块和格式支持。macOS/Linux 与真实硬件待跨平台验收。Python 插件未开始，不创建虚假 pytest。

### 橡皮擦与画笔共享预设修复（2026-10-10）

画笔库预设点击删除强制 `PaintClient.eraser=false`，选择预设只更新共享 BrushLibrary。橡皮擦/画笔切换仍由工具条决定，预设、大小、透明度与间距共用。

brushPresetClicksKeepEraserAndShareActualStrokeSettings：在透明文档实际画线，启用橡皮擦并通过 QML 点击另一个预设，确认工具仍为橡皮擦；修改共享参数后实际擦除使中心 alpha 降低，再点击画笔工具确认预设/参数保持，实际绘画使 alpha 提升。普通、两倍 DPI 与 Windows 原生后端通过。完整 tools/check.py 全部通过（普通含生命周期 49 项、两倍 DPI 27 项），本轮日志和原生验收见 [menu-blur-layer-validation.md](../interface.md#menu-blur-layer-validation)。Rust/C ABI 无修改，继续使用 ABI 1.8.0。


## <a id="brush-mode-cleanup-validation"></a>双色绘制删除与模式收窄验收

2026-10-18，Windows。对应[设计](../../brush/ui/brush-mode-cleanup-design.md)。

- `paint-core --lib texture_modes_match_ps_style_coverage_combinations` 通过，包含 `height`/`linearHeight` 的 Krita 高度公式对照。
- `paint-core --test brush_texture` 7项、`brush_dual` 11项通过。
- `paint-io --test brush_texture_exchange` 15项、`brush_scatter_io` 9项通过；state/VBR 读写、旧版本门控、扩展模式和真实像素回归保持。
- Windows Qt 最小 8项通过（含初始化/清理）：纹理十模式下拉、双重笔刷八模式下拉、线性高度恢复、旧双色配置剥离和单色湿混回归。
- 双色绘制、自动描边和复合光标双色溢出的旧验收用例已标记跳过；灰度双重笔刷和复合光标的底层代码保留。
- Windows Release 构建、生成头检查和 C/C++ ABI 链接通过。

未运行全量 `tools/check.py`，未做跨平台、实体设备、GPU 或所有旧模式像素等价验收。


## <a id="brush-outline-validation"></a>图片笔尖轮廓验收

2026-10-13：ABI 1.30，Rust固定0.5覆盖轮廓、孔洞/多区域/鞍点判定、外缘闭合、归一几何，资源仓库有界SVG缓存与Qt后台请求已接入。显示按原始比例/圆度/角度变换，双色线宽随界面单位保持；鼠标移动/半径改变不重扫资源。过期资源身份结果拒绝；透明空路径与未准备/出错简化轮廓有区别。

相关验证：4项核心测试通过（含16种2×2阈值布局、准确矩形外边、3个闭合区域、灰度插值、透明/阈值、复杂度明确拒绝）；7项资源IO测试通过（新增同Arc缓存命中、8项淘汰/重建、不持有mask、无效身份/取消）；1项资源FFI集成通过（轮廓buffer需求/完整返回）；4项Qt回归通过，新增真实鼠标移动后的渲染像素、图片孔洞/比例/角度、固定线宽、简化开关与无历史变化。

Qt新增渲染测试在Windows、Qt6.8.3软件后端、QT_SCALE_FACTOR=1/2通过。已查看 `artifacts/brush-outline-ui-1.png` / `artifacts/brush-outline-ui-2.png`，实际显示旋转矩形内部孔洞及分離小区域。初版假hover截图为空，改为真实鼠标移动并要求捕获像素包含描边后重新验证，不能用属性通过替代实际渲染。

Release增量构建及生成头检查通过；C/C++静态/共享4项ABI烟测通过；核心/IO/FFI全目标Clippy -D warnings通过。日志 `artifacts/brush-outline-build.log`、`artifacts/brush-outline-final-build.log`、`artifacts/brush-outline-qt-1.txt`、`artifacts/brush-outline-render-1.txt`、`artifacts/brush-outline-render-2.txt`。未运行完整仓库检查、其他操作系统或真实数位板硬件验证。

复杂纹理超过65536线段时明确提示并显示简化轮廓；精细阈值拓扑是分段线性网格近似。半透明图片悬停预览、屏幕误差受控简化、动态倾斜/旋转、VBR图片资源/ABR/高级动态/湿混继续后续，不能据此认为完整笔刷系统已完成。


## <a id="brush-pressure-ui-validation"></a>压力曲线入口验收

ABI 1.35 声明 `PAINT_FEATURE_PRESSURE_DYNAMICS=1073741824`，DTO 不变。Qt v5 与 VBR1.3 接入尺寸/流量压力曲线及最低比例，形状动态/传递分类采用实际原生预览。来源元数据保持独立。

最小 Qt 回归 `pressureCurveEditorPersistsAndExchangesNativeCurves`：真实面板点击增点、严格拒绝重复 X、配置保存与关掉压力开关仍保留数据、真正后台预览生成、现有原生 VBR 导出导入往返全部通过；无 QML 警告。尚未逐一自动操作拖动/删除/重置和所有数值输入，不能宣称已覆盖全部交互。

FFI `pressure_packages_round_trip_through_native_entry`：原生 package 读写 VBR1.3 实际通过，读出的 JSON 可作为有效 Package 解析，写出的包恢复压力字段。原临时 Unsupported 边界撤销。核心压力动态原有 5 项测试通过；原生 C/C++ 4 项 smoke 和 cbindgen 检查通过。

本阶段与独立尺寸/整笔不透明度一起验收，后者的新规则覆盖旧低不透明度像素兼容声明，见 `brush-stroke-opacity-design.md`。未跑全量验证、未做真实数位板硬件验收；其他动态与湿混尚未完成。


## <a id="brush-preview-roundtrip-validation"></a>笔刷预览轮转与 ABR 间距验收

2026-10-18，Windows。

- 组合传递抖动、关闭状态的双笔刷、平滑、关闭状态的湿混和起收笔后，真实异步笔刷预览通过；预览生成后不再因 `f32` 往返造成的等价数值差异被丢弃。
- `abr_computed_dual_brush_maps_shape_mode_and_spacing` 使用外层 `Spcn=100`、内层 `Brsh.Spcn=30`，转换结果为 `0.3`，通过。
- Windows Release 构建 `qt_ui_tests` 通过；未运行全量测试、跨平台、实体数位板或 GPU 验收。


## <a id="brush-reset-validation"></a>重置预设验收

2026-10-14，设计见 [brush-reset-design.md](../../brush/ui/brush-reset-design.md)，无ABI/执行state/VBR变化。右侧参数列表末尾、固定笔触预览上方的重置预设恢复完整基准，内置出厂/创建副本时/导入成功时配置分别保存；旧自定义以首次记录的有效配置为基准。身份和名称、工具颜色/光标、文档历史保持，基准不随原生目录规范化丢失。

独立resetState持久元数据经已有严格模型验证，当前catalogSnapshot不包含它；当前和基准各2MiB、完整偏好4MiB+16KiB、条目1024限制，递归基准拒绝，坏输入不覆盖有效镜像。删除同时删除基准。参数发布、失败恢复、资源重新验证、后台持久化和真实预览仍走既有原生修订桥。

Windows 11 / Qt6.8.3 / MSVC / 软件Qt Quick，Release构建与生成头检查通过，相关最小Qt Test：

- `resetPresetRestoresFactoryCopyAndImportedBaselinesAtomically`：工厂及完整动态重置、复制/导入/旧状态迁移、重开模型与原生规范化、非法递归基准原子拒绝、删除清理、基准不进入执行目录。
- `resetBaselineSurvivesNativePreferencesReopenAndCapturedStroke`：真实后台配置保存后关闭/重开、恢复创建时8px半径；当前3px笔触在重置后仍绘出3px范围，下一笔使用8px；重置不生成画布历史。
- `dualSettingsImportPreviewPixelsHistoryAndExchange`：真实点击重置按钮恢复第二PNG与大小，不改变已有历史；其他双笔刷真实像素/资源交换回归通过。

上述最终DPR1测试共3项通过；DPR2双笔刷、纹理、压力曲线、工具选择共4项通过，DPR1另有双对象状态回归。截图 `artifacts/reset-ui-2.png` 已检查，窄列按钮可见且参数/固定预览保留；无QML警告。git diff --check通过。Rust相关回归与clippy见 [平滑验收](dynamics.md#brush-smoothing-validation)。未运行全量tools/check.py或跨平台/实体数位板验收。

双色与自动描边的新字段仍待实现；新增字段必须进入同一完整基准。VBR导出仅交换当前预设，重新导入以包定义建立基准，不宣称原重置基准随VBR交换。

按钮移位补充：dualSettingsImportPreviewPixelsHistoryAndExchange在DPR1/2真实滚动并点击参数末尾的重置，恢复资源/半径且历史不变；assert按钮低于参数、高于固定预览并完全位于可视区域。见brush-pressure-smooth-validation.md。


## <a id="brush-scatter-ui-validation"></a>散布原生Qt验收

2026-10-14，Windows 11 / Rust / MSVC / Qt 6.8.3。ABI1.39，state8/VBR1.6/behavior5/scatter-stamps；无DTO布局变化。设计见 [散布入口](../../brush/ui/brush-scatter-ui-design.md)。

完成：PS左侧散布分类，启用/双轴/0–1000%偏移/1–16数量/0–100%数量抖动，通用紧凑输入、滑动条及1秒提示；全部参数沿Rust准确准备，真实预览与绘画共用程序。完整seed字符串、关闭配置、独立预设/复制、后台保存与VBR导入导出保持；目录和多行导入使用最高状态版本，不被后行旧参数降级。默认开关恢复不升级旧状态。解除旧package临时拒绝。

实际验证：

- Qt Release构建和生成头严格检查通过。`scatterSettingsPersistExchangePreviewAndCapturedPixels` 在DPR1/2通过：真实分类/复选框/数量输入，完整seed、关闭值、坏值原子拒绝、默认恢复、混合目录/批量导入、VBR及重开恢复，统一预览真实变化；起笔后关闭散布仍按捕获程序完成，路径外实际像素及40%整笔透明度上限，撤销重做恢复精确图像。
- `scatterImageExchangeKeepsActualPixelsAfterSourceRemoval` 通过：含孔洞图片，散布/seed/透明度包导入到新目录，删除所有原始资源后，真实完整笔触逐像素一致。
- 相关Qt回归通过：`deviceDynamicSettingsSaveExchangeAndExecuteCapturedGeometry`、`pressureCurveEditorPersistsAndExchangesNativeCurves`、`vbrSourceScopeAndFreshStorePreserveOriginalAfterCurrentTipChanges`（加入关闭散布和完整seed，同时保留来源/基线）、`vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval`、`liveTabletPoseTracksTiltRotationPressureAndCapturedStroke`。7个不同UI测试，QML警告检查通过。日志在本地 `artifacts/scatter-ui-*.txt` / `artifacts/scatter-image-source-tests.txt`，不提交产物。
- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --test brush_source --locked` 5项通过，包括公开原生散布包读写、完整种子和关闭数量保持、未使用caller尾部不变、既有来源/设备/压力路径。
- `cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings` 通过，Rust格式化通过。
- C/C++静态/共享ABI smoke 4项通过，新增散布feature位断言。

未跑完整 `tools/check.py`；实体数位板、跨平台及本模块专项性能尚未验证。当前随机落点不移动输入笔尖光标，种子按VBR定义恢复但运行时笔触序号不持久化。随机尺寸/角度/颜色、纹理/双笔刷、平滑收尖、湿混、完整ABR动态兼容与格式冻结仍待后续，本阶段不代表完整笔刷系统验收完成。


## <a id="brush-shape-jitter-ui-validation"></a>形状抖动原生Qt验收

2026-10-14，Windows 11 / MSVC / Qt6.8.3。ABI1.40、state9/VBR1.7/behavior6/shape-jitter，无DTO变化。设计见 [入口](../../brush/ui/brush-shape-jitter-ui-design.md)。

完成：形状动态设备/随机子页、独立启用/大小与下限/角度/圆度与下限、通用紧凑输入滑动条和1秒提示。Qt只展示校验，真实预览和绘画沿统一Rust程序；完整种子字符串/关闭值/复制/恢复、最高目录及批量导入版本保持。解除库package临时拒绝，UI启动至少ABI1.40。

实际检查：

- Qt Release构建及生成头严格检查通过。
- `shapeJitterSettingsPersistExchangePreviewAndCaptureRealPixels` 在DPR1/2通过：真实分类/子页/开关/大小输入，关闭参数和完整种子恢复、略越界和错误种子/旧版本原子拒绝、默认开关恢复不升级、后行旧预设不降级目录/批量导入、复制切换及VBR与重开；预览变化、起笔后关闭仍按捕获配置生成真实路径外覆盖、40%透明度上限和精确撤销重做。
- 相关Qt回归通过：散布设置、设备姿态、压力曲线、图片散布交换（新增启用的形状抖动，删除原始资源后新目录真实完整笔触逐像素一致）、ABR来源范围交换（新增关闭形状参数与完整种子/重开，同时保留完整来源基线）、实时数位笔光标。共7项不同UI测试，QML警告检查通过；本地日志 `artifacts/shape-ui-tests.txt` / `artifacts/shape-ui-dpr2.txt` 不提交产物。
- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --test brush_source --locked`：6项通过。公开形状包读写保留完整种子及关闭参数、caller未用尾部保持、既有来源/压力/设备/散布路径保持。
- 三包all-targets clippy（`-D warnings`）与Rust格式化通过；C/C++静态/共享ABI smoke 4项通过，新增SHAPE_JITTER feature断言。

未跑完整 `tools/check.py`，实体设备/跨平台及本模块专项性能未验证。随机印章不移动输入光标；运行时随机序号不持久化。ABR动态映射、随机颜色、纹理/双笔刷、平滑收尖、湿混与完整格式冻结继续后续；不是完整笔刷系统验收。


## <a id="brush-smoothing-ui-validation"></a>时间平滑原生桥与Qt验收

2026-10-14，ABI1.46/state14/VBR1.12/behavior11，PAINT_FEATURE_PATH_SMOOTHING=2199023255552。既有准确修订、资源目录、两色和模式捕获入口直接复制完整time-grid-v1，解除前阶段临时拒绝。无DTO/导出签名变化；旧无库程序包仍拒绝扩展，不能用正常程序包冒充。

设置新增“平滑”分类、统一紧凑开关/四字段/滑条/1000ms说明，默认关闭、12ms位置/8ms压力/50%速度/0px稳定距离；关闭值可编辑。预设镜像和完整重置基准、共享偏好、native规范化及VBR保存完整对象；最高目录版本不被后续压力或旧行降级。显示整数不在加载时回写舍入值。启用预览使用真实8ms递增时间输入和同一Rust过滤，预览仍固定正常模式，用户文档不变。

最小对应验证：
- native_smoothing_preparation_capture_and_package_entry：启用/关闭准确采用、后续mutate不改变捕获修订、完整库包写/重开参数及旧程序写入不覆盖文件，通过。
- smoothingPresetsKeepClosedValuesHighestVersionAndResetBaselines：关闭24.125ms精确保存、复制基准/重置、state14最高目录、非法舍入前范围/模型/类型原子拒绝、旧state13拒绝、VBR模型往返，通过。
- smoothingControlsPreviewCaptureExchangeAndPreferencesReopen在DPR1/2通过：真实鼠标编辑和开关、实际正常预览发生变化并等待图片Ready/渲染；VBR导入到另一客户端，以同时间输入比较真实像素；起笔后关闭仍使用已捕获平滑，下一笔关闭像素不同；真实历史/后台保存与关闭重开值一致。截图artifacts/brush-smoothing-ui-1.png、-2.png检查窄列与可见笔触。
- DPR2双笔刷资源/历史、PCHIP曲线、普通混合捕获/正常预览和完整基准相关6项通过（不含init/cleanup）。Release Qt及生成头字节检查通过，C/C++静态/动态ABI四项通过，paint-ffi全targets Clippy -D warnings通过。

证据：artifacts/brush-smoothing-ui-native.log、brush-smoothing-ui-1.txt、-2.txt、brush-smoothing-ui-image-1/2.txt、brush-smoothing-ui-build.log、brush-smoothing-ui-clippy.log。没有运行tools/check.py全仓，不报告完整验证通过。未宣称收尖、双色复合/自动描边、湿混或高级ABR已经完成；这些仍在完整目标内继续后续。


## <a id="brush-source-ui-validation"></a>笔刷来源界面验收

2026-10-13：Qt v4/sourceResource已接入状态、原生canonical目录、编辑/改名/副本/程序笔尖恢复、共享状态和后台设置保存。分类面板新增“来源与兼容”，后台ABI读取原名称/版本/转换器、基础快照与逐项报告，长报告使用虚拟列表。报告文本为纯文本；原始ABR不进入GUI。只有打开分类、来源变化或手动刷新才查询；普通参数编辑不重读大来源。切换后以身份与序号拒绝旧响应，错误清空报告并明确显示。

Release构建通过。最小Qt回归5项通过：新增v4模型与真实来源查询2项，原图片导入/持久/目标捕获、跨目录VBR图片、准确原生笔触与坏迁移3项。日志 artifacts/brush-source-ui-tests.txt（包含init/cleanup共7项，0失败）；构建日志 artifacts/brush-source-ui-build.log。真实查询测试使用生成的有合法头部的opaque来源，不声称完整ABR解析；检查了原生JSON/报告、纯文本QML标签、导入快照不随编辑变化、 stale响应拒绝、真实引擎预览、外部原始文件损坏新查询失败、冷恢复失败且保留配置。

模型回归包含来源与后续图片行共存不降级、VBR图片导入现有v4库不回退、改名/副本/图片与程序切换保留来源、旧版本/无效身份拒绝不改变目录。当前VBR1.1缺乏来源表示，有来源预设导出明确拒绝且不产生文件，避免静默丢弃；这只是临时未支持边界，不能算完整VBR来源导出完成。

没有运行全仓库或数位板测试。ABR用户导入/批次来源IO、VBR选择性来源、PS实际效果核对、动态与湿混仍未完成；来源查看并不代表那些能力已经执行。


## <a id="brush-texture-ui-validation"></a>纹理原生与 Qt 入口验收

2026-10-14，ABI1.42 / state11 / VBR1.9 / behavior8 / texture-cover。纹理分类已接原生准确准备与独立真实预览，PNG 后台导入捕获预设和纹理目标；导入不替换笔尖。启用/关闭、文档纸纹/笔尖局部、比例/角度/深度/反相/偏移均按独立对象保存。关闭仍可编辑，移除资源同时关闭。没有资源不能启用。全目录/整包保持最高版本，后续颜色预设不把 state11 降为10。

原生库 package 已解除纹理临时拒绝，导出收集纹理、笔尖与来源基线 PNG 并集。新增 features u64 标志 `PAINT_FEATURE_BRUSH_TEXTURE=137438953472`；无 DTO 布局变化，Qt 最低ABI42。旧无库上下文程序包写入仍明确拒绝纹理；来源基线和原始 ABR 字节不改写。

通过的最小验证：

- Rust `paint-ffi --test brush_source`：8 项。新增入口行为保留关闭且 resource=null 的完整纹理对象，既有颜色/形状/散布/设备/压力/来源交换回归通过。
- Qt Release 构建及生成头检查通过。6 项相关 Qt 用例通过：新纹理完整入口、颜色入口、压力入口、图片导入、同源图片组合交换、ABR 来源跨库交换。记录见本地 `artifacts/brush-texture-ui-tests.txt` 和首次入口运行；布局修复后新纹理用例另行通过，见 `artifacts/brush-texture-ui-layout-tests.txt`。
- 新纹理用例验证真实开关、关闭输入、复制恢复、完整对象与版本拒绝、异步导入切换/删除捕获目标、实际统一预览、起笔后编辑仍保持捕获纹理、密集往返上限、撤销重做、纹理独占资源跨新目录 VBR 重开逐像素相同。图片组合用例加入启用的局部纹理及全部参数，当前图片与纹理同源，删除原目录后恢复像素相同。来源用例加入关闭的纹理引用原基线 PNG，跨库和重开仍保留当前配置和不可变原始来源。
- C/C++ 静态/共享 ABI smoke 4 项通过，包含新能力标志。core/io/ffi all-target clippy `-D warnings`、cargo fmt 和 git diff --check 通过。
- 查看真实 Qt 截图后修复窄设置列的横向裁切；数字输入改为独立行，导入按钮缩短并提供 1 秒注释。新增裁剪祖先范围断言，最终截图 `artifacts/brush-texture-ui.png` 的输入框和按钮均在面板内。图片仅为本地验证产物，不提交。

未运行全量 tools/check.py、跨平台或真实数位板性能验收，未与 PS 纹理输出逐像素对照。本模块实现 periodic-coverage-v1 的两种坐标覆盖，不声称所有 PS 纹理混合/深度动态兼容。双笔刷、路径平滑、湿混、完整 ABR 动态映射及 VBR 分组扩展/冻结继续后续；完整笔刷系统尚未完成。

2026-10-18 补充：纹理设置页增加亮度/对比度滑块，纹理对象可通过 state21/VBR1.26 保存非默认调整；默认值仍按旧 state/VBR 字节输出。

2026-10-18 来源基线补充：“来源与兼容”页增加“恢复到来源基线”，把当前预设的大小、纹理、模式和动态恢复为导入快照，不改变预设身份或组织位置；对应记录 version2/VBR1.27。

2026-10-18 深度动态补充：纹理设置页增加最低深度、深度抖动滑块和深度压感复选框；参数通过 state21/VBR1.27 保存并可由来源基线恢复。


## <a id="brush-toolbar-transfer-validation"></a>工具详细栏传递参数验收

2026-10-16，Windows 11 / Qt 6.8.3 / Release，software Quick，环境倍率 1。对应 [设计](../../brush/ui/brush-toolbar-transfer-design.md)。

画笔和橡皮的工具详细栏直接调整活动 BrushLibrary 的不透明度、流量及各自独立压感，复用通用 CompactSlider / CompactCheckBox。移动工具隐藏这些传递控件。涂抹图标后仅保留 1px 分隔线，笔刷仍由画笔面板选择，既有独立强度与压感不变。无 ABI 或存储格式变化。

Windows Release 构建通过，包含既有生成头一致性检查。最小 Qt 三项通过（含初始化、清理共 5 passed，0 failed）：

- `brushToolbarTransferTracksActivePresetForPaintAndErase`：画笔及橡皮各自通过真实键盘操作两个滑块、鼠标点击压感开关更新当前预设；反向修改与切换预设后数值、开关同步，关闭压感保留曲线；快照保存恢复保持独立参数，无 QML 警告。
- `smudgeSharedBrushParametersInputAndDelayedHelp`：下拉框移除、1px 分隔线可见，通过共用模型选择笔刷后仍为涂抹工具；尺寸/间隔、强度、复选框、一秒注释、真实鼠标和数位笔绘画及历史回归保持。
- `brushPresetClicksKeepEraserAndUseSelectedPresetSize`：从画笔面板选择笔刷不退出橡皮，当前预设参数及真实绘画/擦除像素与历史保持。

日志为 `artifacts/brush-toolbar-transfer-release.log`、`artifacts/brush-toolbar-transfer-qt.txt`，本机产物不入库。未重跑无关全量，未进行跨平台验收。


## <a id="brush-white-preview-validation"></a>固定白色预览验收

2026-10-16，Windows优先。用户明确取消试画，未接入的试画代码/设计及构建更改已删除，无试画入口；总体设计和验收计划移除该要求。对应[设计](../../brush/ui/brush-white-preview-design.md)。

自动预览仍由隔离Rust会话执行真实笔尖和动态，工具混合固定正常；后台240×60结果将RGBA8888预乘RGB替换为原alpha值，alpha字节保持。显示为纯白，透明/半透明及孔洞保留，包括颜色动态、双色和湿混输出。当前两色不再进入预览请求或缓存身份，换色/交换不生成新请求；真实画布仍使用原始两色和颜色动态/混合。颜色偏好保存、预设和文件格式不变。

最小相关验证：

- Windows11 / Qt6.8.3 / windows平台、software Quick、环境倍率1：新增实际工作区用例通过，含初始化清理3 passed、0 failed（artifacts/brush-white-preview-final-qt.txt）。程序、HSV颜色动态、双色溢出、湿混与真实PNG孔洞图片五类，逐像素检查所有可见像素RGB255，透明与半透明都存在；主文档generation/revision/modified/历史保持，当前两色/交换/工具混合不改变缓存或触发额外请求。
- 五个相关既有功能用例通过（artifacts/brush-white-preview-qt.txt中各自PASS）：双色关闭值/版本/基准及过期token、双色实际两色绘画/捕获/交换/重开、颜色动态实际颜色/alpha/历史、湿混手动载色/清洗/真实像素与预览工具隔离、全局颜色及历史色重启。旧“换色使预览变色”和有色湿混缩略图断言按新用户规则更新；真实画布颜色断言保持。
- 首轮新增用例只创建独立客户端，未走实际QML预览去抖/原生规范化后的重请求流程，没有收到最终预览。改为创建真实工作区，五类配置全部通过；未降低像素或缓存检查。
- Release及生成头字节检查通过（artifacts/brush-white-preview-release.log）；C/C++ static/shared四项通过（artifacts/brush-white-preview-abi.log）。无Rust算法或C ABI/格式变化，无关全量测试未运行，跨平台后置。

完整笔刷系统继续进行，起收笔/其他高级动态、完整ABR/16位、湿混双色与橡皮、VBR分组等仍待后续；试画不再属于目标范围。


## <a id="qml-ui-validation"></a>Qt Quick / QML UI 验证

此文件保留首版同步 ABI 适配的历史验收。现已接 Rust 任务与 CPU 视口、ABI 1.1 和大画布；最新验证见 [task-render-validation.md](../platform.md#task-render-validation)，当前设计见 [qml-ui-design.md](../../brush/ui/qml-ui-design.md)。

2026-10-08，Windows 11 x64，Rust/Cargo 1.99.0 MSVC、MSVC 19.51、CMake 4.3.1/Ninja、Qt 6.8.3 MSVC2022 x64（项目内 `.tools/qt/6.8.3/msvc2022_64`）。生产 Qt/C++ 代码要求 C++20，编译启用 /W4 /WX /utf-8。本轮没有改变 Rust ABI、内核或生成头。

### 模块

- PaintCoreClient / BackendWorker：只在 worker 调用稳定 C ABI，FIFO 顺序、ABI/能力校验、显示转换、错误回传、关闭撤订阅与句柄释放。队列压力过大回滚整笔，不提交缺点笔触。
- CanvasItem：QQuickItem/scene graph 纹理显示，纹理拥有权留给 node；缓存未改变时仅更新位置。鼠标/数位板映射统一，左键绘画、空格/中键平移、指针锚定缩放。
- WorkspaceManager / QML：标签组/左右列分割/原生 MIME 跨窗口拖放/单面板和整组浮动、关闭归回、版本化布局校验、自定义笔记/色板/画笔面板。

### 已执行验收

Qt Test 五个实际场景：后台绘画/图层/撤销/重做/关闭；压力粗细/整笔取消/尺寸拒绝；工作区序列化/浮窗越界修正/合并/坏配置；输入队列过载回滚；真实 QML 加载/鼠标与模拟 tablet/指针缩放与平移/浮窗与真实 MIME DropEvent/关闭归回/应用退出。最后场景另在 QT_SCALE_FACTOR=2 下运行。QML 加载与操作没有 QQmlEngine 警告。

Windows 测试用 offscreen + software scene graph，平台 DLL 独立部署，测试字体使用 Windows 已安装字体。实际应用默认使用 Windows 平台插件；不能把测试 offscreen 环境变量设置给普通启动。已修正此前仅部署 qwindows 导致 offscreen 无法初始化的问题，并补了独立部署 qoffscreen 的构建步骤。软件帧更新回归捕获并修复了 node 拥有纹理时重复释放旧纹理的问题。

完整入口 `python tools/check.py` 验证 Rust 47 项单元/集成测试、fmt、Clippy、doc tests、release 构建、cbindgen 漂移检查、C11/C++20 static/shared 四个 ABI 程序、Qt Test 与两倍 DPI 场景。日志保存在本机忽略目录 `artifacts/qml-full-check.log`，Qt 逐场景报告在 `build/verify-ui/qt-ui-tests.txt` 和 `qt-ui-highdpi.txt`。

真实 Windows 窗口通过 `--preview` 模式以同一 PaintCoreClient 画三笔压力渐变曲线，保存 `artifacts/qml-workspace.png` 与 `artifacts/qml-workspace-floating.png`，并完成异步关闭。截图检查主窗内容、画布、图层/颜色面板以及浮窗笔记的对比度；默认启动仍是空白文档。

### 运行与测试

从项目根目录，在配置好 MSVC/Rust/CMake PATH 的 Developer PowerShell 中：

```powershell
# 首次可选，或者使用已有 Qt SDK
powershell -ExecutionPolicy Bypass -File tools/setup-qt.ps1
cmake -S . -B build/qt -G Ninja -DCMAKE_BUILD_TYPE=Release -DDRAWVERSE_BUILD_UI=ON -DCMAKE_PREFIX_PATH=.tools/qt/6.8.3/msvc2022_64
cmake --build build/qt --config Release
./build/qt/bin/Release/drawverse.exe
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
python tools/check.py
```

`python tools/check.py --qt-prefix <SDK>` 可指定已有 Qt，`--core-only` 只验证核心。CMake 不启用 UI 时不要求 Qt。Qt Test 启动失败时逐场景文本会保留在 build 目录，CTest 返回失败，不跳过它。Windows build 自动部署 Qt runtime/QML/qwindows/qoffscreen；这些是开发阶段本地启动目录，正式安装器/签名/许可证分发在打包模块验收。

### 尚未验证或实现

实际数位板硬件、Windows Ink/Wintab 切换、macOS/Linux、多屏硬件迁移仍未完成验收。Qt 默认 scene graph 呈现不代表 Rust GPU 引擎；本轮未宣称 <8ms 或 60–120fps 已达标。ICC/HDR、Rust task/render、文件保存/格式、任意嵌套分割树、SplitView 分隔比例持久化、Python 插件继续按模块实施。


## <a id="reference-ui-validation"></a>参考图 QML 与停靠验收（2026-10-09）

### 原生模糊圆角与红色关闭按钮（2026-10-09）

主窗以实际 DPR 将 10px 外轮廓转换为 Windows 原生窗口区域，裁掉界面和原生模糊的上方两角；尺寸、屏幕 DPI 与最大化/还原通知通过合并的 Qt.callLater 更新，不抓帧、不轮询。最大化移除裁剪。关闭按钮默认 #d8323e、悬停 #f04450、按下 #b5222c，图标白色，只有右上角圆；其他按钮和子菜单保持既有样式。

python tools/check.py 完整通过（artifacts/menu-corners-final-check.log）：35 项 Qt 测试、14 项两倍 DPI 测试、不计初始化/清理，六组 CTest 全通过。回归覆盖表面角像素、真实按钮三种状态与最大化/还原。Windows 实窗测试通过（artifacts/menu-corners-final-native.txt），直接查询原生区域的四边、DPR 半径及缩放/最大化更新；自建条纹背景的锐边与高斯扩散仍通过，实际合成图 artifacts/menu-corners-final.png.title.png 已检查。原生区域外显示背景和 Windows 系统阴影，启用效果时阴影略暗，不能将外角颜色误判为必须等于未启用效果的原始背景值。

验证目录已生成更新后的应用。常用 build/qt/bin/Release/drawverse.exe 正在运行，链接器拒绝覆盖；保留正在运行的应用，更新版本另存为同目录 drawverse-next.exe。Rust、C ABI、停靠模型和布局格式未修改。

### 不透明直角菜单、真实背景模糊与最大化铺满（2026-10-09）

普通菜单、浮动面板菜单及菜单项高亮改为直角，#1c1e21 底色完全不透明；浮动菜单的原生窗口本身也使用实色表面，不透出画笔选项、文档标签或后方窗口。保留 6px 文字行距及左右侧边翻转。应用内点击菜单外关闭并消费鼠标按下，避免关闭菜单时在画布上留下笔触；失去激活、Esc 或菜单动作同样释放侧边窗口。旧窗口关闭只撤销自身跟踪，不影响刚打开的新菜单。

主窗不透明背景从菜单栏下缘开始，菜单栏最终 RGBA 像素 alpha 为 128（约 50%），工作区为 255。Windows 原生合成器通过动态 user32 接口执行实时背景模糊，没有菜单/桌面截图缓存或轮询。实测自建绿色/紫色条纹背景，关闭效果时保留锐边，启用后锐边跨像素扩散；真实合成区域截图 artifacts/menu-opaque-final.png.sharp.png / menu-opaque-final.png.blur.png 已视觉检查。Qt 的 grabWindow 单独捕获应用渲染内容，不包含系统合成背景，因此模糊验收使用当前测试窗口区域的屏幕合成画面。其他平台及 offscreen 不声称支持原生模糊，接口返回 false。

最大化原问题是 x/y 绑定随窗口宽高重新计算，实窗变为屏幕尺寸后又挪到 (16,16)。初始位置改为启动时一次设置，原生最大化几何严格等于所属屏幕 availableGeometry，保留任务栏；还原恢复原尺寸与位置。

python tools/check.py 完整通过（artifacts/menu-opaque-final-check.log）：35 项 Qt 测试、14 项两倍 DPI 测试（不计初始化/清理），六组 CTest 均通过。新增实际画面底色、后方控件变化不透入、普通及侧边菜单重复截图、空白处关闭且不绘画、旧弹窗跟踪释放、最大化/还原几何回归。Qt offscreen 的 RGB32 小数 DPI 读回右/下各有最多一个逻辑像素的未初始化边带，软件截图重复比较按 DPR 向上取整排除该边带；Windows 完整 RGBA 画面与四角检查保留。完整入口使用 CMAKE_BUILD_PARALLEL_LEVEL=1，避免构建工具测试的共享日志并发追加丢记录，不修改构建工具实现。

Windows 原生模糊/菜单/外部点击定向测试通过（artifacts/menu-opaque-native.txt）。实际普通及侧边菜单截图 artifacts/menu-opaque-final.png / menu-opaque-final.png.side.png 已检查，背景为实色直角，无后方控件叠影。build/qt 启动目录已同步更新；Rust/C ABI、布局格式和文档像素未修改。

### 普通菜单与浮窗侧边菜单（2026-10-09）

删除菜单抓帧、高斯模糊与缓存，子菜单使用原 #1c1e21、75% 不透明度和 6px 文字行距。菜单栏使用原 #202226、50% 不透明度，文字高亮为矩形，上角圆、下角直；最大化取消圆角，还原恢复。MenuSurface 每次绘制先清空透明表面，圆角切换不会保留旧形状。

浮动面板的面板菜单使用独立 Qt.Popup 窗口，优先放在右侧，相隔 4px；屏幕右边缘向左弹出，可用空间不足时收窄并限制高度。继承所属浮窗的字体和调色板，保留菜单键盘交互与动作。关闭后恢复 Menu 原父项并销毁弹出窗口，不修改工作区保存格式或绘画内核。

python tools/check.py 完整通过（artifacts/menu-flat-final-check.log），全部六组 CTest 通过，包含 33 项 Qt 测试、14 项两倍 DPI 测试（不计初始化/清理）。新增回归连续开关菜单六次，截图与首次一致；同一画面从直角重绘圆角后透明角不残留。真实 QML 检查 50% 底色、矩形焦点、6px 行距、最大化/还原、侧边菜单不重叠、右边缘翻转、Esc 释放及返回工作区动作。

Windows 原生定向测试通过（artifacts/menu-flat-final-windows.txt），包含专用弹窗显式激活后的键盘焦点与 Esc 关闭。实际主窗和侧边菜单截图 artifacts/menu-flat-final.png / menu-flat-final.png.side.png 已目视检查，无旧菜单叠影，侧边菜单字号正常。build/qt 常用启动目录已同步构建；Rust/C ABI 未修改。

### 普通高斯菜单与紧凑行距（2026-10-09）

菜单栏底色恢复 #202226，子菜单恢复 #1c1e21，底色不透明度 75%。去掉高光和亮边；菜单栏上方两角圆角、下方直角，最大化时无圆角；子菜单四角圆角。菜单项随文字高度布局，上下各 3px，总文字行间距 6px，保留字号与 1.1 倍缩放。

FrostedSurface 对打开前的 Qt 所属窗口显示帧执行有界、可分离高斯模糊；缓存最长边 512px，菜单关闭即释放，没有持续抓帧。Qt 6.8+ 显式使用 Popup.Item，旧版本保留同窗弹出路径，主窗和浮窗共用材质。窗口拖动、系统按钮及原有菜单动作保留。

python tools/check.py 完整通过（artifacts/gaussian-menu-final-check.log）；随后修正 Windows 自动化测试需先激活工具浮窗的前置条件，最终六组 CTest 全通过（artifacts/gaussian-menu-final-ctest.log）。34 项 Qt 测试、14 项两倍 DPI 测试通过，不计初始化/清理；包含高斯核扩散、常色保持、缓存上限、75% 底色、上下角形状、6px 行距、菜单缓存释放与键盘回归。两项既有像素断言临时断开 CanvasItem，让手动 128px 读帧独占视口槽，消除与实时 DPR 请求的竞争，不修改应用绘画行为。

实际 Windows 菜单交互单测通过（artifacts/gaussian-menu-final-windows.txt），工作区菜单截图 artifacts/gaussian-menu-final.png 已检查。build/qt 常用启动目录已同步构建；Rust、ABI、文档像素与布局格式未修改。

### UI 整体放大 1.1 倍（2026-10-09）

应用与 Qt Test 在创建 QGuiApplication 前共用 UiScale.h，将 Qt 全局缩放乘以 1.1，保留系统 DPI、外部倍率和现有 QML 逻辑布局。新增真实 QML 回归覆盖主窗、颜色浮窗、工具浮窗的 DPR、截图物理尺寸和布局保存恢复。普通 offscreen 为 1.1，两倍 DPI 为 2.2，原有鼠标/数位板、选区、图层及跨窗口拖放全部通过。

python tools/check.py 完整通过：31 项 Qt 测试、13 项两倍 DPI 测试（不计初始化/清理），Rust、严格生成头与四组 C/C++ static/shared ABI 检查均通过，六个 CTest 目标无失败。日志：artifacts/ui-scale-check.log。Windows 主窗截图由 2220×1170 增至 2442×1287，宽高均为原来的 1.1 倍；artifacts/ui-scale-before.png / ui-scale-after.png 已视觉检查，文字、控件和排布正常。build/qt 常用启动目录同步构建；Rust/ABI 与布局文件格式未修改。

### 原参考图与停靠验收

以用户 HTML、预览-PS化面板.png、编辑页.svg 和最新停靠示意为视觉依据。设计见 reference-ui-design.md。单面板平直标题，多面板上沿圆角标签；选中标签与内容同色，非选中更暗。Logo 保持原图，图标为 Qt Quick Shapes 自绘矢量。主窗无白色系统标题栏；系统移动、缩放、最大化/还原仍由 Qt 原生窗口接口处理。

新启动使用参考图布局：右侧历史/图层，颜色独立浮窗、画笔与画笔设置折叠两行。工作区菜单可切换参考图或双列布局；新版保存的自定义布局保留，旧版迁移保留自定义面板并清理笔记。颜色支持色相环、三角选择、HSB 数值和双击色块 HEX 输入。历史列表点击按真实深度逐步异步撤销/重做，当前仍用“操作 N”，不虚构操作名称。

原生 QDrag 跨窗口合并、标签排序、上下拆分、整组移动、关闭/重开、图标列临时展开及浮窗尺寸恢复已覆盖。浮窗按 ID 保持实例，不随无关面板结构变化重建。工具条顶部握柄可拖出，左侧边缘接收归位；双击握柄浮动/归位、窗口菜单归位和关闭归位均可用。Ctrl/Command 暂停停靠，Esc 取消；布局 v4 保存工具条位置。

### 验证

- `python tools/check.py` 完整通过：165 项 Rust 测试、cbindgen 头漂移检查、C11/C++20 static/shared 四组 ABI、26 项 Qt 测试及 10 项两倍 DPI 测试（Qt 日志含初始化/清理为 28/12）。六个 CTest 目标全部通过。
- Windows 原生 Qt 定向测试通过：参考图预设、工具条实际浮动/跨窗 DropEvent、切换工具、布局恢复、标签颜色、历史点击以及最大化/还原，无 QML 警告。原有蒙版、剪贴、拖放、鼠标/数位板、保存流程完整回归。
- `artifacts/reference-final.composite.png` 为实际主窗与两个实际原生浮窗按屏幕坐标合成的预览；独立窗口截图为 `.color.png` / `.brush.png`。并非设计稿或完整桌面截图。已目视检查比例、HSB/色轮、直角内容与圆角标签、图层可见性图标。
- `python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/reference-ui-performance.json`：600 点，DPR 1.5，301 次画面更新，更新间隔 p50 16ms / p95 17ms，GUI tick p95 9ms，进程累计 CPU 234.375ms，墙钟 6506.9ms，无错误。输出 1054×703，与旧布局 1529×1019 不同，因此不作严格 CPU 百分比对比。缓存和异步绘画路径未修改。

构建/运行使用 README 中命令。Windows 启动 `build/qt/bin/Release/drawverse.exe`；统一检查输出在 `artifacts/reference-ui-final-check.log`，Qt 详情在 `build/verify-ui/qt-ui-tests.txt` / `qt-ui-highdpi.txt`。

### 当前边界

Windows 本机验证完成，macOS/Linux 尚待 CI 与硬件验证。停靠是左右列纵向组、独立浮窗和浮动标签组，尚不支持任意二维停靠树或多个浮窗联动移动。仅圆形压感笔刷已接核心；用户补充的“画笔库选择 → 对应画笔设置”将作为下一独立模块完成，当前不声称拥有截图中的复杂笔刷。未改 Rust/C ABI，不创建虚假 pytest。
