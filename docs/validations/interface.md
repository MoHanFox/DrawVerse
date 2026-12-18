# 界面验收汇总

本文合并自原 `docs/validations/interface/` 下的 25 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [紧凑菜单验收](#compact-menus-validation)
- [画布预设与退出](#canvas-presets-validation)
- [首选项与快捷键验收](#settings-dialog-validation)
- [工作区字体验收](#workspace-typography-validation)
- [紧凑工作区交互验收](#compact-workspace-interaction-validation)
- [交互按需唤醒验收](#interactive-edit-wakeup-validation)
- [画笔与图层面板响应验收](#panel-list-performance-validation)
- [自定义快捷键验收](#custom-shortcuts-validation)
- [无文档欢迎工作区验收](#welcome-workspace-validation)
- [大范围像素滑条指数调节验收](#pixel-slider-exponential-validation)
- [折叠列弹出面板合并验收](#collapsed-panel-flyout-merge-validation)
- [平滑导航与自适应轮廓最小验收](#canvas-navigation-adaptive-cursor-validation)
- [自由停靠验收（2026-10-09）](#flexible-docking-validation)
- [图标列与画布标题修复验收（2026-10-09）](#icon-rail-validation)
- [菜单底层圆角模糊与最大化拖动验收（2026-10-10）](#menu-blur-layer-validation)
- [菜单悬停与多选建组验收](#menu-hover-grouping-validation)
- [面板分组与统一内容验收（2026-10-10）](#panel-categories-validation)
- [面板折叠尺寸验收（2026-10-11）](#panel-fold-sizing-validation)
- [面板状态与紧凑信息栏验收（2026-10-10）](#panel-presentation-validation)
- [面板细化与悬停预览验收（2026-10-10）](#panel-refinement-validation)
- [面板标签双击收回验收（2026-10-10）](#panel-tab-collapse-validation)
- [常驻图标面板列验收（2026-10-10）](#persistent-panel-rails-validation)
- [任务栏与原生窗口恢复验收（2026-10-10）](#taskbar-window-validation)
- [窗口恢复 / 边缘吸附 / 标签排序验收（2026-10-09）](#window-recovery-validation)
- [工具列、稳定视口与交互验收（2026-10-10）](#workspace-tools-validation)


## <a id="compact-menus-validation"></a>紧凑菜单验收

Windows D3D11，QT_SCALE_FACTOR=0.85。Release 构建成功。首次下拉遮挡测试两种模式均因底色变化失败，恢复原主题 surface 后重跑。categorizedMenusHoverIntoCompactNativeSubmenus 和 toolComboDropdownStaysAboveNativePanels 各两种窗口模式通过，含初始化与清理共 6 项通过。截图核对编辑菜单、图像子菜单和工具下拉。未单独截图 GPU 设置页。


## <a id="canvas-presets-validation"></a>画布预设与退出

Windows Qt 6.8.3 Release。新建命令 15 使用 ABI 1.97，不改变 PaintCommand 布局。原新建命令保持 72 dpi。Rust 公开接口新用例验证白底和透明在 300 dpi 下零历史。Qt 实际预设保存、重开、创建 396 × 165、300 dpi、名称、零历史、关闭及标题拖动通过。选项仅提供核心支持的线性 sRGB、RGBA32F、方形像素和两种背景，无画板功能。

UI 开发阶段 D3D11 与软件设置各 6 项、D3D11 工作流 9 项通过。旧加号点击夹具失败，改为在测试控件里显式提供点击区，保留去重断言。D3D11 手绘与任务等 4 项通过，两项析构有异步创建警告。软件任务状态曾预期 2 得到 1，未完成最终复测。未跑总检查。

退出保留未保存文档确认，避免对正在退出的线程再次阻塞调用，文档管理器停止后显式结束主循环。隔离配置启动实际进程，发送窗口按钮鼠标消息，新建后标题未标题-1，点击关闭正常退出 0。未定位用户截图中旧进程的具体等待栈。最后用户指定三个窗口外框 10px，更新标准 Release，未追加圆角验收。


## <a id="settings-dialog-validation"></a>首选项与快捷键验收

Windows 11、Qt 6.8.3 Release。原生 Windows 平台的 D3D11 和软件后端分别通过工作流 4、变换输入 2、界面 6 项功能测试。Qt 汇总含初始化及清理分别为 6、4、8。生成头校验和 75 份 QML 缓存与源码对照通过。原运行程序保留，另链接 drawverse-settings.exe。

- 真实窗口检查首选项与快捷键。初版首选项导航挤占内容，限制宽度后复核截图，并检查右区和目录宽度。测试进入暂存盘、打开和关闭快捷键、回到原页、保存并重开、错误目录修复、任务延迟、手绘板和笔刷隔离。
- 36 条命令的渲染、F8 录入、搜索与仅看修改、单项恢复、Esc 取消、重置前确认、持久化与冲突校验通过。图层锁定检查真实按钮亮像素为灰阶并验证浮窗交接。
- 早期图层测试查找未完成加载的输入框、固定全局窗口数量失败。改为等待可视项、按实际分离前后窗口数增减及原窗口身份验证。控制台点击等待弹窗和宿主就绪。直接继承命令终端时开发者控制台开关信号断言失败，独立进程运行原生两后端均通过。离屏插件手绘板后端报告系统默认，改用 Windows 平台运行原断言通过。未运行总检查或实体笔测试。


## <a id="workspace-typography-validation"></a>工作区字体验收

Windows 11、Qt 6.8.3 Release。D3D11 和软件离屏各通过 14 个工作流、11 个 UI 功能测试，含初始化和清理的 Qt 汇总分别为 16 和 13。离屏插件有既有键盘抓取和窗口抬升警告。

- workspaceTypography 读取实际 QML 标签字体的混排字形。英文 Segoe UI Variable，中文 Noto Sans SC，测例无缺字。Windows 原生后端英文样式为 Regular，离屏为 Regular Display。Cascadia Mono 数值框 1111 和 8888 等宽，2000 和 -180 宽度满足 66 像素控件。羽化输入框继承标签字体，1000 像素完整显示。早期使用 undefined 重置字体产生 QML 警告，改为绑定标签字体后消失。
- 复核窄栏、滚动、键盘输入、QML 打包、笔刷与图层、历史、选区选项和状态栏缩放。状态栏字号从 8 调至 9。实际 D3D11 临时预览确认纯数值框字体一致、笔尖页完整。
- 原程序占用标准文件，Release 输出另命名为 drawverse-type.exe。未安装或打包字体，缺失字体环境、其他平台、完整 tools/check.py 未实测。


## <a id="compact-workspace-interaction-validation"></a>紧凑工作区交互验收

Windows 11、Qt 6.8.3 Release，软件离屏和 Windows D3D11 各运行 13 个工作流用例、9 个 UI 用例，均通过。Qt Test 含初始化和清理的汇总分别为 15 和 11。离屏插件报告键盘抓取和窗口抬升不支持。未运行完整 tools/check.py、实体笔、多屏或性能基准。

- brushPanelAdaptsWithoutLosingCategory 实测 170、320、135 逻辑像素，检查笔尖圆盘边界、鼠标点分类、改变宽度后保留分类、菜单 Home 返回和滚动位置 60 → 0 → 60。初版测试在 Loader 卸载后沿用旧圆盘指针导致访问异常，已重新查找。
- pixelSlidersMapSignedRangesAndKeepExactEdits 验证方向键、Shift 十步、Home/End、Esc、再次输入负值及按钮增量。初版 Esc 使用随输入变化的 displayText，现按已提交值格式化并恢复绑定。
- 回归 QML 字节码与源码、列表身份、大小和百分比、主副笔尖、资源滚动与缩略图、笔刷搜索多选、图层拖放和滚轮、剪贴板焦点、Ctrl 拾取、历史跳转及分类按需创建。
- 资源复用测试初次在两后端均因拒绝角色 4 的旧断言失败。PaintCoreClient 和描边选择器已使用 4 表示自身笔刷纹理，补测有效纹理与模型、缺失资源、越界角色 5，保留损坏文件、重开和跨库像素检查。未改核心或 ABI。
- 原进程占用 drawverse.exe，标准链接报 LNK1104。通过本地 Ninja 构建清单副本更改输出名为 drawverse-style.exe，保持 Release 参数，生成头检查通过。D3D11 --preview 临时配置截图确认默认笔尖页文字及圆盘完整、活动工具和图层标记可见。抓图时底部预览仍在生成，另有实际预览就绪测试。

### 灰阶选中状态

D3D11 实际窗口预览确认工具、复选框、分类、图层与面板标签均无新增蓝色强调，保留笔尖操作点。对照上一轮之前的 QML，无新增 accent 或焦点样式引用。D3D11 工作流 13 项、UI 9 项通过。软件 UI 9 项通过，首次并行工作流有一次画笔库就绪等待超时，单独复跑原组 13 项通过，超时原因未确定。两个旧程序均在运行，另生成 drawverse-neutral.exe。未跑总检查。


## <a id="interactive-edit-wakeup-validation"></a>交互按需唤醒验收

基线 122c0de 加相同测试，Windows 11、Qt 6.8.3、Release，两个静态链接的 qt_workflow_tests 可执行文件交替运行 interactiveEditRoundTrips。每版五个独立进程，每进程九轮。表中为每进程中位数再取中位与全部 45 次的最大值，单位为 ms。原始本机日志位于 .tools/wake-pair-{old,new}-1…5.txt。

| 客户端操作 | 之前中位 | 之后中位 | 之前最大 | 之后最大 |
| --- | ---: | ---: | ---: | ---: |
| 移动目标确认 | 1.983 | 0.091 | 14.905 | 0.851 |
| 移动释放到历史确认 | 6.479 | 0.089 | 16.390 | 2.298 |
| 自由变换启动到 16 控制点 | 16.108 | 0.082 | 17.110 | 1.532 |
| 变形更新与检查点 | 6.842 | 1.400 | 10.697 | 2.577 |
| 取消变换 | 8.524 | 0.088 | 12.037 | 1.278 |
| 新视口取色帧就绪 | 17.294 | 1.972 | 19.501 | 2.849 |
| 撤销 | 16.202 | 0.083 | 24.195 | 1.357 |
| 重做 | 16.196 | 0.085 | 20.947 | 1.432 |

128×128 白底，±1px 交替移动，撤销重做核对深度，改变一个变形节点后检查点并取消。主视口 96…104px 逐轮变化，等待有效帧后另校验中心白色。软件 offscreen，测试进程处理事件并让出线程，计时不含实体输入、屏幕、完整 QML、冷盘、变形最终栅格化或大图持续帧率。取色项测新帧准备，未包含已有帧读单像素。未得出整机万倍结论。

### 功能

- Rust Release paint-task 1，paint-ffi 单元 80 通过、原忽略 1，async_session 83 通过。fmt 全工作区、涉及两个 crate 的严格 Clippy、生成头、嵌入 shader、四种 ABI 和 Release 应用构建通过。
- Qt 软件与 D3D11 各通过客户端往返和跨编辑历史两项、移动与变形八项。实际 Ctrl 拖动及撤销重做、鼠标与模拟笔吸色环、历史标签两后端通过，D3D11 置入图与快捷键通过。D3D11 按需镜像、快速 Alt 采样、移动故障提交与取消 3 项；移动与精确变换 43 项；缓存、纹理级别与提前关闭 25 项。另有 145×145 网格 36 个组合逐项与旧全扫描比较、矩形转置索引测试通过。数字均不含套件初始化与清理，纹理级别测试在多次运行中有重叠。
- 1536×1024 不透明 PNG 合成测试图，D3D11 控制点 6ms、源 27ms、上传与节点观察均 81ms，首输入时源未到，共 10 次早期更新，最后坐标通过。原图和 1538×1026 带保护边源最大 RGBA8 差 0。单次等待式测试，无冷启动前后配对。
- 失败记录：首次 Rust 编译命令类型推断失败已显式指定。旧选区测试期望不支持，现行接口可读选区双源，补充校验容量、代际与两次读取一致后 83 项通过。首次两项 UI 在默认 GPU 模式等待被抑制的 CPU 帧失败，显式参考帧通过，随后分别改为检查显示节点修订和进入吸色后等待原取色帧，默认 D3D11 与软件复验通过。冷入口缺图片跳过及小 logo 未走大图缓存而失败，改用上述超过 1M 像素的图验证，保留小图精确合成回归。静态 ABI 初链缺 WaitOnAddress 等符号，补同步库后四项通过。
- 未执行仓库总 check。主动唤醒与短时轮询增加的 CPU 时间、复杂历史与超大图冷准备、真实设备输入和物理显示延迟仍需单独量测。


## <a id="panel-list-performance-validation"></a>画笔与图层面板响应验收

基线为 73e37bb。Windows 11、Qt 6.8.3，Release 使用标准 build/bin/Release。保留原深色主题、行高、列表虚拟化、键盘返回画布及核心编辑契约。没有 ABI、存档或 Rust 修改。

### 性能口径

独立 QQmlEngine 以同步调用外部高精度计时。每组首轮预热，表中为后续轮次中位数。使用相同构造输入，未计入委托布局、合成、屏幕、文件和驱动开销。

| 操作 | 之前 ms | 之后 ms |
| --- | ---: | ---: |
| 100 组移动目标判断 | 102.5607 | 0.0895 |
| 300 组移动目标判断 | 3445.5491 | 0.3420 |
| 500 组移动目标判断 | 15699.9355 | 0.7110 |
| 1000 行筛到末 10 行再恢复，画笔旧同步循环与共享模型 | 38.203 | 8.120 |
| 同一组行数据，图层旧同步循环与共享模型 | 15.648 | 8.120 |

移动目标判断复现方法：N 个组按 g0 至 g(N-1) 排列，g0 包含 g1 至 g(N/2-1)，其余无子项。目录先加载，每轮先清空上下文，再计时设置 g0 和遍历每个候选的可见条件，验证恰有 N/2 个可用。旧版逐候选递归 groupContains，每次递归重建全组索引。新版目录变化建一次 Map，上下文变化遍历一次子树，各项查 Set。500 组旧版三次为 15889.5016、15699.9355、12429.1997 ms，初版每次重建一次 Map 为 1.7642、1.1553、1.2382 ms，最终复用目录索引为 0.7110、0.7058、0.7795 ms。这个极端形状下的局部比值不代表菜单展开、常见小库或整机速度。

行同步取相同的 kind=preset、id=p0…p999、depth=0、parent 为空、index=序号的 JS 行，动态 ListModel，分别执行旧两处同步循环及 PanelRowModel.synchronize 五次往返。没有计入构造搜索结果和旧画笔签名序列化。新模型连续删、插各一个通知，等值刷新零写入。额外固定种子 42 的 500 轮随机增删、交换、同 ID 异类型、字段变化逐行核对一致。任意大规模逆序仍可能需要多次移动，未声称任意重排线性。

### 功能及边界

- qt_workflow_tests 覆盖 panelRowsPreserveIdentityAndViewport、打包字节码与来源、画笔面板载入、跨隔离档选择。单独的面板夹具使用模拟发布与预览请求，产品交互另跑 qt_ui_tests。
- 基线原 QML 源码加载与原 UI 测试加观察日志，软件后端复现三项旧失败。展开后列表计数先于委托，原立即查找失败，现等待同一 ID。首支画笔默认已选，两次 Ctrl 点击观察为 1→0→1，现先断言取消后再验证原双选。分离面板时存在隐藏的 selectionEditWindow 和 adjustmentWindow，现仅排除这两个具名隐藏窗，仍检查异常窗口及归位。
- 初次夹具重复声明 Item.stateChanged，删除重复信号。搜索框清空焦点曾失败，补充弹窗关闭、实际点击搜索框、清空后文本与焦点检查，清空和按下用同一窗口激活路径。
- 两项蒙版像素测试在默认 D3D11 等待 CPU frameRevision 失败。显式 DRAWVERSE_GPU_COMPOSITION=0 后通过，保持 D3D11 并设 DRAWVERSE_CPU_DISPLAY_REFERENCE=1 后也通过。未改产品默认策略或像素断言。

### 最终复验

标准 Release 应用、qt_ui_tests、qt_workflow_tests、生成头和嵌入 shader 校验成功。Qt 6.8.3 打包字节码和源码 73 对。排除 init/cleanup 后，软件 offscreen 工作流 4、UI 8 通过（插件提示不支持抓键盘和 raise）；原生默认 D3D11 工作流 4、UI 6 通过，另两项 D3D11 显式 CPU 参考帧通过。初次默认 D3D11 的两项 CPU 帧等待失败仍保留。未运行全仓 check、实体笔或整机延迟测试。

UI 复验用例为 brushGroupsAppearInLibraryTreeAndSearchKeepsParent、brushLibraryShiftControlSelectionAndRootReorder、expandedGroupLowerDropInsertsFirstForBrushesAndLayers、brushAndLayerListsWheelScrollWhileDragging、layerContextClipboardFocusShortcutsAndLowerEdgeDrop、groupsCollapseMoveUndoAndSaveWorkAcrossFloatingPanels，另两项为 masksDefaultsDepthAndDragDropWorkAcrossFloatingPanels、inlineMasksClippingAltClicksAndOpaquePreviewsWorkInFloatingPanels。


## <a id="custom-shortcuts-validation"></a>自定义快捷键验收

- Qt 单元验证：规范化、冲突拒绝、清除、默认恢复、持久化重载及保留交互键。
- Qt QML 验证：编辑菜单打开可编辑列表，真实渲染无警告。
- 构建 UI 与运行定向测试，结果在完成后记录；不以定向验证宣称全量通过。

### 2026-10-29 结果

- `cmake --build build --config Release --target qt_ui_tests` 在 MSVC x64 开发环境构建通过；生成 ABI 头与 shader 检查通过。
- `QT_QPA_PLATFORM=offscreen`、`QT_QUICK_BACKEND=software` 下运行 `qt_ui_tests customShortcutsPersistAndRejectConflicts editMenuOpensKeyboardShortcutList bucketOptionsMouseTabletAndFloatingCanvasFillOnce wandOptionsSelectRealMaskOnceAcrossMouseTabletAndFloatingCanvas textFieldsKeepSpaceAndHistorySelectsDirectly`：5 个功能测试通过，加初始化/清理共 7 passed、0 failed。
- 验证窗口真实录入 F8、动态绑定更新；画笔改为 F6 后 B 不再切换工具，F6 生效。验证冲突、固定键拒绝、录入暂停、清除、恢复默认、重新构造对象读取持久化配置。油漆桶/魔棒含鼠标、数位板与浮动画布既有回归通过；文本空格与历史回归通过。
- 初次缺 MSVC 标准头环境构建失败，切换 VsDevCmd 后解决；初次重载因 Delete/Del 规范化误判失败，已修复。UI 夹具先后遇到 QVariantList 类型与虚拟化委托查找失败，纠正夹具；真实录入发现赋值刷新销毁委托后 root 引用失效，改为稳定对话框函数完成赋值，最终通过。原失败日志保留于 build/shortcuts-tests*.txt。
- 标准 `build/bin/Release/drawverse.exe` 被运行进程占用，链接 LNK1104；保留用户进程。复用 CMake 生成的实际链接命令，将 exe/pdb 输出重定向到 `build/bin/ShortcutReview`，运行库沿标准包复制，最终链接成功。独立包 `--profile-dir` + `--preview` 软件渲染冒烟退出 0，生成有效 PNG。
- 未跑统一 `python tools/check.py`、全部 UI 测试或实体键盘/D3D11 验收；不宣称全量通过。未修改用户实际快捷键配置、文档格式与 ABI。同期其他任务的代码修改保留。

### 2026-10-29 套索快捷键补充

新增 L 激活上次套索子类、Shift+L 切换自由/多边形套索；两项可配置且工具提示动态更新。命令目录共 36 项，既有窗口测试的数量断言同步更新。新增默认键避让已保存的用户绑定。按用户明确要求，本轮未运行测试或应用冒烟，仅构建 UI 并重新编译/链接独立 `build/bin/ShortcutReview/drawverse.exe`；标准 Release 程序仍在运行，未覆盖或关闭。此前 34 项的测试结果不等于本次变更已测试。


## <a id="welcome-workspace-validation"></a>无文档欢迎工作区验收

日期：2026-10-21。对应[设计](../interface/welcome-workspace-design.md)。

### 已通过

- 新 Qt 工作流 `welcomeProgressUsesExplicitReadiness`：实际阶段文本、错误文本与完成后按钮切换。
- 新 Qt 工作流 `welcomeWorkspaceDocumentLifecycle`：正常启动零文档；没有工具详情、编辑工作区及浮动面板；等待当前笔刷 preparation 成功；新建/打开按钮实际鼠标点击打开各自对话框；新建的真实客户端绑定首 CanvasPane；第二文档；关闭最后文档；折叠栏弹出窗收起；浮动布局保持；再次打开 PNG；打开失败回欢迎页；关闭全部服务。
- 这两项及既有目录等价/跨文档偏好两项在 Windows 软件后端和真实 D3D11 各通过4项（含初始化清理6项）。D3D11 由 rendererInterface 断言确认。最新按钮为126×34胶囊形，D3D11截图已检查；软件前一版截图也检查，最新软件流程重跑通过。
- 软件变换回归2项：完成变换/液化后的快捷键焦点；空变换/取消状态。
- 首轮软件扩展 UI 回归中，偏好持久化、文档状态/缩放、停靠边缘、无效存储修正4项通过。
- 四个 C/C++ 静态/动态 ABI 生命周期程序顺序通过，生成头检查通过。完整 Release 及 Qt 工作流、UI、变换目标构建通过，输出 `build/qt/bin/Release/drawverse.exe`。最后按钮调整后重新构建 drawverse 与工作流通过。

### 未通过及范围

首轮扩展 UI 的另4项失败：`floatingCanvasAndToolsDockAcrossNativeWindows` 在模拟点击后 undoDepth 为0而非1；`panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation` 收到 LayerLock Connections 和 LayersPanel.mask 的警告；`editMenuOpensKeyboardShortcutList` 期望26项而实际35项；`brushLibrarySettingsAndEnginePreviewsShareSelectionAcrossWindows` 尺寸断言实际3而期望20。未完成同提交基线比对，不能声称这些是既有失败或全量回归通过。面板项将在后续合并任务中复核。首轮泛化的 flyout 隐藏监听已收窄为显式无文档状态，欢迎页专项再次通过。

欢迎页生命周期退出时 Qt 另报告有2个异步对象仍在创建；专项流程断言通过，incubationController计数已归零，但该退出警告仍未消除。

没有运行全量 check/跨平台/实体设备或首次加载时延基准。欢迎页显示真实阶段，不等同于消除同步偏好恢复的全部阻塞。Rust算法、ABI1.74、state44、VBR保持。

本地证据：`artifacts/welcome-workflow-{software,d3d11}.txt`、`welcome-transform-software.txt`、`welcome-ui-software.txt`、`welcome-d3d11.png`；构建记录 `history-build.txt` / `interaction-build.txt`，不入版本库。

### 2026-10-21：移除通用文件成功通知

Main原来把每次文件成功回执写为“文件操作完成”，跨文档切换后仍保存在窗口fileNotice，并被欢迎区当错误显示。成功现在清空通知；失败通知和保存后继续关闭/并发修改保护仍保留。

新增 `closingCanvasKeepsWelcomeFreeOfSuccessNotices` 白底/透明两行，软件及D3D11各通过：真实新建后直接关闭无通知；另建画布实际保存ORA、检查成功回执/文件存在，再关闭，欢迎区仍无成功文字；真实打开不存在文件仍显示失败。日志 `artifacts/welcome-notice-{software,d3d11}.txt`。Release及Qt目标构建通过，ABI/state不变。D3D11透明行退出仍报告1个异步创建对象，属于U5未解决范围，没有屏蔽或称作零诊断；功能断言及QML警告收集通过。


### 2026-10-21：U5 关闭孵化与窗口透明状态

原有欢迎生命周期的软件与 D3D11 回归均通过，关闭后显式检查所有窗口的 panelContentLoader 均不激活，并检查孵化控制器归零。对原始残留计数、DelegateModel::cancel 与交换链 alpha 诊断启用 failOnWarning，未使用 ignoreMessage 或屏蔽日志。图层列表等外层异步创建完成后再填充，卸载正在 Loading 的内容前完成已开始的 deferred 控件；浮窗固定透明 surface，背景仍由矩形绘制。此前仅取消 Loader 的候选出现 DelegateModel::cancel，仍有两个遗留计数，已改正。

候选三软件：欢迎生命周期及拖动合并三行通过；D3D11 追加白底/透明保存关闭两行共六行通过，零上述诊断。证据 artifacts/lifecycle-candidate3-{software,d3d11}.txt。最终显式隐藏 Loader 断言、六行软件和 D3D11 均通过，日志 artifacts/batch-workflow-{software,d3d11}.txt；完整 Release 构建通过，输出 build/qt/bin/Release/drawverse.exe。ABI/state/VBR 不变；未跑全量或跨平台。


### 2026-10-21：U1 浮动画布真实绘画与 GPU 跨窗迁移

原0/1失败实际位于重做：测试使用Ctrl+Y，当前界面及快捷键表为Ctrl+Shift+Z，鼠标笔触和撤销本已完成。修正为当前快捷键并检查重做后红色像素；缩放等待实际1.15终值，平移先验证12/8再以静止中键停止惯性，继续验证跨窗保留状态，不加固定sleep。

继续跑D3D11发现真实产品错误：切换浮窗标签时park先修改parent、后隐藏，自适应轮廓ShaderEffectSource尚绑定旧窗口，出现Cannot use same item/不同窗口source提示，画布停在主窗口。CanvasPane现在先隐藏解绑，再改变parent并重新显示。完整原测试软件及D3D11均通过，含真实鼠标绘画/撤销/重做、缩放与惯性停止、多文档标签/保存重开/手写笔/跨窗停靠及关闭保护。日志 artifacts/canvas-window-{software,d3d11}.txt；原两个GPU窗口归属诊断消失。测试有两条故意将捕获鼠标坐标送到窗外的QtTest提示，未屏蔽，不属于QML/GPU警告。

首开80层面板软件与D3D11各通过，异步属性保持，最长心跳20/27ms、实显5行；完整Release构建通过，输出标准drawverse.exe。未跑全量/跨平台/实体输入。

### U5 补充：快速收起分类的直接销毁

附加共享面板回归发现，快速双击图层标签收起分类仍在退出留下两个创建计数，功能断言通过不代表生命周期通过。PanelContent 销毁时补齐 Loading 完成和 Loader 卸载，覆盖未先触发 requested 的父级直接销毁。原 panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation 增加残留/cancel/alpha 的 failOnWarning；候选软件与D3D11无上述诊断，D3D11共享笔刷设置窗口也通过。最终构建、原用例与欢迎/拖动共享回归记录于 remaining-fixes 验收末节。


## <a id="pixel-slider-exponential-validation"></a>大范围像素滑条指数调节验收

2026-10-21，Windows / Qt6.8.3 Release。设计见 [像素滑条](../interface/pixel-slider-exponential-design.md)。

验证范围：0起点、正数、15000px、正负百万像素及±511px范围，端点精确、单调、正反映射、正负零点；真实鼠标点击轨道、键盘1px/Home/End、外部模型更新；真实负数输入与加号1px。共享参数控件小范围像素/百分比保持线性。另复核整数单位、主/第二笔尖角度圆度、资源列表滚轮及工具百分比；真实跨窗口笔刷编辑、预览、像素与保存恢复、液化选项事务。

软件与D3D11下7项均通过（含初始化清理各9 passed），无QML警告；日志 `artifacts/pixel-slider-software.txt` / `artifacts/pixel-slider-d3d11.txt`。独立模型测试逐页检查像素单位与跨度启用规则，401px直径回传200.5px半径、外部更新246px同步、液化15000px提交后再外部改37px同步。跨窗口笔刷原测试软件/D3D11均通过；旧液化事务软件通过、D3D11等待CPU frameRevision失败，另记在[统一验收](planning.md#2026-10-21-remaining-fixes-validation)，不作为本项通过证据。

额外D3D11浮面板拖放3行功能通过，透明交换链提示仍存在，由U5跟踪；没有屏蔽提示。完整Release、Qt及四ABI目标构建通过、生成头一致，`git diff --check`通过。未跑全量、跨平台及实体数位板；无Rust/ABI/存储变化。


## <a id="collapsed-panel-flyout-merge-validation"></a>折叠列弹出面板合并验收

日期：2026-10-21。Windows 11、Qt 6.8.3，Release；[设计](../interface/collapsed-panel-flyout-merge-design.md)。

### 结果

- `collapsedFlyoutMergesMimeDropsAndKeepsTabOrder`：Qt MIME 单面板拖入内容区追加；新旧侧栏图标复用同一窗口，标签换序同步图标，保存/恢复保持同组、顺序与折叠状态。
- `collapsedFlyoutMergesNativeWindowDrag` 的 single-panel、one-group、whole-column 三行：真实窗口拖动命中浮面板标签插入点，单面板/整组/多组整列按来源顺序合并；Ctrl 禁用吸附，Esc 恢复来源，最终保持折叠。单面板拖入不携带同组其他面板。
- 上述四行，加欢迎页准备/文档生命周期两行、资源列表快速滚轮一行，在软件与 D3D11 分别通过：各 7 个功能用例，含初始化清理各 9 passed。欢迎生命周期断言实际硬件后端；已检查 D3D11 整列合并截图，标签顺序为画笔、画笔设置、颜色。
- Release 应用及工作流测试构建通过；之前本轮完整 Qt/四 ABI 构建通过。无 Rust、ABI、state、VBR 或工作区格式变更。产物：`build/qt/bin/Release/drawverse.exe`。

### 记录与边界

日志为本地 artifacts/flyout-merge-software.txt、flyout-merge-d3d11.txt；截图为相同前缀的单面板/整组/整列 PNG。移除了排查期间的临时日志。

独立复核 `panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation` 仍失败：交互断言完成，但最终要求零 QML 警告，实际收到 LayerLock 的 Connections 信号警告与 LayersPanel 的 selected.mask 未定义警告（7 条）。日志为 artifacts/flyout-shared-panel-software.txt。未做同提交基线对照，不能判定为既有问题；欢迎页验收中另三项扩展 UI 失败仍未解决。

欢迎生命周期退出仍报告两个异步创建对象；D3D11 原生拖动测试报告交换链 alphaBufferSize 提示。没有屏蔽这些日志。本轮不声称全量 UI、跨平台或实体持续拖动验收通过。


## <a id="canvas-navigation-adaptive-cursor-validation"></a>平滑导航与自适应轮廓最小验收

日期：2026-10-19；分支 `feat/wgpu-support`。设计见 [导航/轮廓](../interface/canvas-navigation-adaptive-cursor-design.md)，接入规则与代码示例见 [GPU 加速](../platform/gpu-acceleration-design.md)。

### 环境与改动

Windows 11，Qt 6.8.3，RTX 4060；Qt 显示使用 RHI/D3D11，wgpu 自动设备配置保持。仅修改 Qt/C++ 显示与导航、QML、shader 与文档；Rust 算子、C ABI 1.62、VBR 与文档格式未变化。

- 平滑缩放约 140ms，对数倍率、三次缓出，连续输入累积目标；拖动直接跟手、松手指数减速，再按下/绘画/隐藏/失活停止。
- 128 屏幕像素周边预取，最多 360 像素方向前瞻；view1 默认 512 长边整图概览，复用已有导航器帧。四条带仅填充高清 ROI 外部，保留透明度与旧帧。
- 圆形、实际图片轮廓和液化轮廓共用局部 GPU 黑白自适应 shader；取消亮度和自定义颜色控件。软件显示黑白线回退。既有副笔尖几何接入共用 alpha 源，但不恢复已退役的双色溢出功能。
- 巨大椭圆完全包住窗口且边界不在窗口时，跳过背景捕获。资源以像素/边长和窗口裁剪限额约束。
- 纹理替换先移除引用节点再释放纹理，新增节点先设有效纹理再挂入树，兼容硬件与软件渲染器的同步节点通知。

### 最终结果

| 检查 | 结果与覆盖 |
| --- | --- |
| RHI/D3D11 Qt 最小 5 项 | 5 业务用例全部通过（含初始化/清理共 7 PASS），约 6.70s |
| 软件 Qt 最小 6 项 | 6 业务用例全部通过（含初始化/清理共 8 PASS），约 6.82s |
| C/C++ 静态/动态 ABI | 四项通过 |
| 完整 Windows Release | 通过，包含 Qt 部署、许可与 shader 烘焙 |
| 生成头文件一致性 | Release 构建中的 `paint-api-gen --check` 通过 |
| 补充文档链接/补丁空白检查 | 通过 |

硬件用例：

```text
qt_ui_tests canvasNavigationAnimatesAnchorsAndInertiaWithoutHistory
  overviewKeepsTransparentPixelsAndCoversFastPan
  adaptiveCursorContrastsBothSidesAndTracksLiquifyPreview
  cursorLegacyBrightnessIsIgnoredByAdaptiveDisplay
  liquifyResidentMeshRendersAndCommitsWithoutCpuFrames
```

使用 `QT_QPA_PLATFORM=windows; QT_QUICK_BACKEND=rhi; QSG_RHI_BACKEND=d3d11`。真实像素断言同一轮廓在黑侧为白、白侧为黑；验证普通圆形、带孔图片笔尖、灰度双笔刷不产生退役溢出光标、液化网格、15000px 不可见轮廓捕获跳过及隐藏，不写绘画历史。显示用局部 GPU 纹理；只有验收抓图会将图像读回 CPU。

2000/15000px 液化用例分别约 73/71ms，包括 50ms 测试轮询与异步抓帧；不能当作实际连续帧延迟。会话源身份复用、撤销重做、取消和完成物化均通过。

软件用例：

```text
qt_ui_tests canvasNavigationAnimatesAnchorsAndInertiaWithoutHistory
  overviewKeepsTransparentPixelsAndCoversFastPan
  cursorLegacyBrightnessIsIgnoredByAdaptiveDisplay
  maximumLiquifySizePublishesPixelsAndKeepsLocalAndDocumentHistory
  compactStatusReflectsDocumentAndZoomControlsPreserveCenter
  navigatorTracksVisibleDocumentAndSharesContentAcrossWindows
```

使用 `QT_QPA_PLATFORM=windows; QT_QUICK_BACKEND=software`。覆盖动画中间帧与最终锚点、连续缩放/缩小、惯性中断、预取/概览限额、透明快速平移无重复 over、设置移除、软件液化与导航器跨窗口。导航器断言等待缩放和松手惯性结束后再保存视图，适应新的交互时序。

命令中的换行只用于排版，实际工具参数为同一命令行。日志位于本机忽略目录 `artifacts/gpu-navigation-rhi-tests.txt`、`artifacts/gpu-navigation-software-tests.txt`、`artifacts/gpu-interaction-ui-build.txt`，真实 GPU 图例为 `artifacts/adaptive-cursor.png`。

### 构建产物与边界

当前 Release 为 `build/verify-ui/bin/Release-wgpu-navigation/drawverse.exe`。既有 `Release-wgpu` 程序运行中并锁定 EXE，构建采用新目录，未终止用户进程。系统盘空间不足，测试进程 TEMP/TMP 使用仓库忽略的临时目录，没有改全局配置。

扩展检查 `canvasZoomKeysAndGlobalColorsWorkAcrossDocumentsAndFloatingWindows` 在颜色同步断言失败：主文档 `#ff2ea99d`、另一文档 `#80336699`。用改动前 `Release-wgpu/qt_ui_tests.exe` 和新产物分别独立运行，均得到相同失败，属于既有问题。本轮不修改该颜色同步行为，也不宣称全量 UI 通过。其缩放部分之前已通过，独立的导航/状态/导航器用例最终全部通过。

未运行全量 `tools/check.py`、跨平台或实体输入测试；连续滚轮/数位板手感、实际 GPU 占用、多硬件与极端窗口尺寸仍待实机复核。普通栅格图层合成与绘画算法仍使用既有 CPU 路径；不把 Qt 纹理显示写成所有功能已完成 wgpu 加速。


## <a id="flexible-docking-validation"></a>自由停靠验收（2026-10-09）

设计见 flexible-docking-design.md。移除固定 DockColumn 和独立 ToolStripWindow：主窗/原生浮窗都按有内容的分割树渲染，画布、工具条和面板组共用边缘停靠，空分支自动收缩。拖动工具条顶部握柄可放在工作区或任意面板左右侧；拖动画布文档标签可浮动，双击标签可浮动/归位。布局 v5 保存实际树和浮窗，兼容转换 v1–v4。

### 回归证据

- `python tools/check.py` 完整通过，日志 `artifacts/flexible-dock-final-check.log`；包含真实 Git 检出测试、Rust fmt/clippy/测试、生成头字节校验、C11/C++20 static/shared 四组 ABI 和全部 Qt 检查。37 项 Qt 测试、15 项两倍 DPI 测试通过（不计初始化/清理），六个 CTest 目标无失败。
- `flexibleDockTreeSupportsFourEdgesAndValidatesPersistence` 覆盖全部四边、工具条在各面板左右侧/画布右侧、浮窗混合树、移走最后一组后无空栏，以及 v5 恢复、损坏布局原子拒绝和 v4 迁移。原浮窗根叶再次独立拖出时使用新窗口 ID，原窗口中的其他叶不丢失。
- `floatingCanvasAndToolsDockAcrossNativeWindows` 在真实 QML 中双击浮动画布，通过原生 DragEnter/Move/DropEvent 将颜色面板、工具条和画布组合、再次拆分/合并。始终保留同一 CanvasItem 和已有窗口/控件；鼠标/数位板压感绘画、撤销/重做、缩放、平移、分隔条调整、切换工具、选区和关闭组合浮窗后归位均通过。
- Windows 实窗三个定向测试全部通过：上述浮动画布回归、菜单栏实时高斯背景与原生圆角、菜单反复开关无鬼影及浮窗侧面菜单。日志 `artifacts/flexible-dock-final-windows.txt`，无 QML 警告。实窗截图 `artifacts/flexible-dock-final-windows.png` 已目视检查：颜色面板左侧、画布中间、工具条右侧，棋盘格/鼠标和压感笔迹正常；菜单截图 `artifacts/flexible-dock-final-menu.png` 无残留重叠。

测试等待 QML 几何布局完成后才测量分隔条，先激活原生窗口，再测试悬停/键盘；菜单测试窗口限制在可用屏幕内，防止桌面光标无法到达屏幕外的标题按钮。这些前置条件适用于真实窗口和高 DPI 测试，不改变应用绘画或按钮逻辑。

常用启动目录 `build/qt/bin/Release/drawverse.exe` 已同步构建。代码修改限于 C++/QML UI 与对应文档/Qt Test；Rust、C ABI、文档格式和绘画引擎未改。Windows 本机及普通/两倍 DPI 验证完成，macOS/Linux 原生窗口仍需对应平台验证。


## <a id="icon-rail-validation"></a>图标列与画布标题修复验收（2026-10-09）

设计见 icon-rail-design.md。本次仅修改 C++ / QML UI，Rust 和 ABI 1.8.0 未修改，布局继续使用 v6。

### 结果

主工作区边缘在目标判定中优先于浮动工具窗，解决其他浮窗矩形抢占归位目标的问题。左右 36px 接收带及外侧 12px 容差持续显示预览；仅画布和无文档时都可以把真实浮窗拖回主窗口。画布主体仍不接收工具，文档留空区保留。

只保留图标折叠。上下插入的整组、单个标签拆分、新建自定义面板、返回工作区与布局恢复都保持接收列的图标状态。旧布局标签折叠转为图标，并补全整列状态。删除小导航栏和菜单里的“折叠为标签 / 展开面板组”。图标可拖出为展开的原生工具面板，来源仍是图标列；列顶部仍可整体拖动。

图标临时窗从当前组状态读取活动面板；历史、图层和导航点击可切换，内部标签切换后再次点击图标也保持一致。再次点击活动图标或 Escape 关闭；点击主画布空白关闭并消费点击，不产生笔触。临时窗沿来源列侧边上下滑动，横坐标和屏幕/主工作区边界保持约束；展开列或开始实际拖动时销毁临时窗。

移除文档条的新建加号，文件菜单新建入口保留。单画布浮窗只有一行标题；多个文档组合后增加窗口标题行，标题随此浮窗活动文档及修改状态变化。文档从多项减少到一项恢复单行；TextMetrics 测量标签，不产生宽度绑定循环。

### Qt 回归与视觉证据

iconRailsSwitchSlideDismissAndDragPanels 覆盖整组和单标签加入图标列、自定义面板、同一临时窗图层/历史切换、内部标签切换、侧边滑动、空白/Escape/重复图标关闭、图标真正拖出与归位、持久化和旧标签状态迁移。

panelsReturnToCanvasOnlyAndEmptyWorkspaceEdges 用真实浮窗鼠标抓取在仅画布主区左边缘归位，再关闭全部文档并在右边缘归位，保留大于 320px 的空文档区域。floatingCanvasAndToolsDockAcrossNativeWindows 补充单/多画布标题、活动窗口名、移除加号和删除其他标签后恢复单行，并保留原有独立绘画/视口/历史/ORA/关闭任务验收。

Windows 11 / Qt 6.8.3 / MSVC 实窗三个测试槽全部通过（含初始化/清理共 5 项），QML 警告为空。日志 artifacts/icon-rail-native.txt。截图已检查：artifacts/icon-rail-native.main.png、artifacts/icon-rail-native.history.png、artifacts/icon-rail-documents.png.single.png、artifacts/icon-rail-documents.png。跨窗口 Qt Test 坐标警告表示鼠标离开源窗口，不是产品 QML 警告。截图和构建产物不提交。

最终源码 `python tools/check.py` 完整通过：Python 真实 Git 检出与工具测试、Rust fmt/clippy/工作区与文档测试、Release 构建、cbindgen 头严格字节检查、C11/C++20 静态/动态 ABI、Qt 普通与两倍 DPI 六项 CTest 全通过（40.52 秒）。普通 Qt 40 个测试槽（含生命周期共 42），两倍 DPI 18 个测试槽（含生命周期共 20）；两倍 DPI 根据可用屏幕方向拖动，并验证临时窗在主工作区与屏幕交集内。日志 artifacts/icon-rail-final-check.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

最终源码 Windows 实窗再次通过三个交互测试槽（含生命周期共 5，5004ms），以上截图已重新生成检查。`cmake --build build/qt --config Release` 及 Qt 部署通过，日志 artifacts/icon-rail-launch-build.log；可运行 build/qt/bin/Release/drawverse.exe。`git diff --check` 通过；全部修改及新增文本为 LF；构建输出不提交。

macOS/Linux 原生窗口与真实数位板硬件仍待对应平台验收。布局不自动保存或重开文档像素，其他未实现的核心模块与 Python 插件范围不变。


## <a id="menu-blur-layer-validation"></a>菜单底层圆角模糊与最大化拖动验收（2026-10-10）

设计见 [menu-blur-layer-design.md](../interface/menu-blur-layer-design.md)。仅修改 Qt/QML；Rust、ABI 1.8.0 与布局 v6 保持。

主 HWND 停用全窗口 Accent。独立、禁用输入、不激活、不进入任务栏的原生 HWND 只覆盖菜单高度，并始终紧随主窗处于其下方。Windows UI Composition HostBackdropBrush 提供实时背景模糊，RectangleClip 裁剪视觉的实际上方圆角，下面保持直角。没有桌面截图缓存。最小化命令到达前先隐藏背景 HWND，移动、缩放、DPI 和窗口状态变化同步尺寸/位置/裁剪，主窗销毁时释放视觉及辅助 HWND。要求 Windows 11 的 HostBackdropBrush 属性；初始化失败返回 false 并保留透明色材质，不回退为矩形 Accent。

失败复现：单独的 Accent 背景 HWND 即使设置了圆角 SetWindowRgn，圆角外的 2px 黑白格边缘强度仍从 765 降至 9；仅测纯色角点、QML 截图或区域形状均不能发现该泄漏。改为合成视觉裁剪后，圆角外边缘恢复为 765，与背景一致；菜单内条纹边缘从 270 降至 5，证明模糊仍存在。以上强度为相邻像素 RGB 差绝对值之和。

通过的原生回归：

- nativeMenuBlurLayerFollowsWindowAndHidesBeforeMinimize：辅助 HWND 样式、无所有者、位置、28px 菜单高度、上圆下直区域及 Z 顺序；普通/最大化各三轮最小化恢复、移动/缩放、隐藏/显示、关闭/开启模糊与销毁，无 iconic 背景窗口。
- nativeMenuBarBlursLiveBackdropWithoutMenuSnapshots：普通/最大化各三轮恢复，真实合成屏幕上的菜单模糊、圆角、红色关闭 hover，以及恢复前后菜单像素（最多两级通道舍入）；另各三轮恢复后还原正常状态，黑白格圆角外保持清晰。
- 初版 maximizedMainWindowIgnoresTitleBarDrag：当时验证最大化/全屏拖动保持状态；用户后续澄清应恢复普通窗口并跟随鼠标，此断言已由下方新回归替代。
- 原有无边框恢复、快速再次最小化、灰黑分隔和新增橡皮擦共享预设的实窗回归一并通过。

Windows 11 / Qt 6.8.3 / MSVC 原生六槽全部通过（含初始化/清理 8 项，61869ms），日志 artifacts/menu-layer-native-final.txt。屏幕像素证据 artifacts/menu-layer-final.png.corner-source.png、.sharp-corner.png、.sharp.png、.blur.png、.title.png，已检查。诊断图片/日志不提交。

最终源码 `python tools/check.py` 全部通过：Python 工具与真实 Git 检出、Rust fmt/clippy/工作区和文档测试、release、cbindgen 严格字节检查、C11/C++20 static/shared ABI、Qt 普通和两倍 DPI。六项 CTest 全部通过，50.00 秒；Qt 普通 47 槽（含生命周期 49 项），两倍 DPI 25 槽（含生命周期 27 项）。日志 artifacts/menu-layer-full-check.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

`cmake --build build/qt --config Release` 与 Qt 部署通过，程序为 build/qt/bin/Release/drawverse.exe，日志 artifacts/menu-layer-launch-build.log。文本 LF，git diff --check 通过。macOS/Linux 原生窗口尚需相应平台实机验证；本轮没有自动点击 Explorer 任务栏按钮，沿用原有系统最小化/恢复命令和任务栏能力回归。

### 用户澄清后的最大化拖动（2026-10-10）

上述初版“保持最大化”的行为已替换。最大化菜单空白区按下仍保持最大化，移动越过系统拖动阈值后恢复此前普通窗口尺寸；按标题栏按下点的水平比例和垂直偏移对齐当前鼠标，沿用同一个 MouseArea 抓取持续移动，松开/取消结束。恢复当下同步主窗和模糊视觉的圆角。普通窗口沿用系统移动，全屏仍不移动，显式还原和双击保留。

maximizedTitleBarDragRestoresAndFollowsPointer 在普通/两倍 DPI 验证两处标题位置、阈值内保持最大化、越过阈值恢复尺寸与鼠标锚点、后续位移连续跟随、松开停止、最小化后仍恢复普通几何及双击/全屏行为。两倍 DPI 离屏显示面积小于应用最小宽度时，使用 Logo 左侧真实空白拖动区，避免误点击菜单项。

Windows 原生测试还使用 SendInput 的真实按下/松开与 SetCursorPos 移动，确认上述恢复和跟随行为，主 HWND 与模糊 HWND 均恢复圆角且位置同步。失败退出也会释放测试注入的鼠标按键。原有普通/最大化最小化恢复、菜单实时模糊与黑白格圆角外像素回归一并通过：原生三槽，含生命周期 5 项，54375ms；日志 artifacts/maximized-drag-native-final.txt。

最终 tools/check.py 全部通过，六项 CTest 47.58 秒；普通 47 槽（含生命周期 49 项），两倍 DPI 25 槽（含生命周期 27 项），无跳过或失败。日志 artifacts/maximized-drag-full-check.log。启动程序与 Qt 部署重新构建通过，日志 artifacts/maximized-drag-launch-build.log；程序仍为 build/qt/bin/Release/drawverse.exe。Rust/C ABI 和模糊实现保持不变，文本 LF/no-BOM、git diff --check 通过。


## <a id="menu-hover-grouping-validation"></a>菜单悬停与多选建组验收

### 修复与专项验证

- 共享 CompactComboBox 使用列表上的 HoverHandler 统一计算目标行，避免相邻行进入/离开相互清除预览；打开、列表变化及恢复启用时也更新。显式锚定指针坐标到列表视口，保留真实 CanvasItem 连接的 Qt 回归在停靠与浮动面板中覆盖首次悬停、连续换行、静止鼠标下列表重新定位、关闭恢复、点击单次提交，整个过程不发送滚轮事件。
- 两处新建组入口共享 PaintCoreClient.groupSelectedLayers，ABI 1.14 在 actor 中一次建组。Rust 覆盖非连续选择的原顺序、蒙版和像素保持、跨父组的最近公共父级、祖先/后代去重、内外剪贴基底、非法/锁定选择、最大深度及 ID 原子性。大量元数据使用磁盘历史时可完整撤销/重做，暂存写入失败保留结构、活动图层、修订、redo 和后续 ID。
- 新 ABI 回归验证 ID/名称立即复制、无效指针清零 sequence、实际父级与名称、一次历史和撤销/重做。现有 ABI 符号与 DTO 保留，头文件由 cbindgen 生成。
- Qt 6.8.3 原生鼠标路径复现首行向右移动 3–4 个逻辑像素即关闭父菜单，旧测试仅直接移到子窗口，漏掉了弹窗抓取后的路径。Qt 的原生弹窗转发修改 scenePosition 而保留原 position；现在共享 WorkspaceManager 在弹窗转发前按全局坐标重建事件，两个坐标一致。菜单从显示时即参与路由，包含创建过渡期，返回顶部切换菜单也重新映射。
- 主菜单栏显式启用 hover；沿弹窗的实际瞬态父窗口链查找所属菜单栏，不依赖可选的 Windows 背景层。离屏平台和独立宿主也保留正确的顶部菜单切换。
- 原生普通与两倍缩放专项各 7/7，含原生菜单与独立宿主回退、Qt Test 逐像素路径和真实 QCursor 原生路径、返回顶部切换、关闭/外部点击、置顶、两种面板预览和两处建组入口。已检查实际子菜单截图，没有文字或边界溢出。Qt 6.5 回退由 Qt 6.8.3 强制选择独立宿主验证；未安装实际 Qt 6.5 SDK。

### 最终验证（2026-10-11）

- `python tools/check.py` 完整通过：真实 Git 检出/工具测试、Rust fmt / Clippy / workspace 全目标与文档测试、Release 构建、生成头严格字节检查、C11/C++20 静态/动态 ABI 链接运行；CTest 6/6，无失败或跳过。
- Qt 6.8.3 普通回归 86/86，两倍 DPI 57/57；Windows 原生普通与两倍缩放专项各 7/7。Rust layer_batch 13/13，新增暂存失败单元回归和 ABI 批量建组回归也在完整检查中通过。
- `cmake --build build/qt --config Release` 部署当前程序和 ABI 1.14 DLL。实际 `drawverse --preview` 启动、三笔绘制、截图和正常退出通过；已检查主窗与子菜单截图。

诊断：`artifacts/hover-group-release-check.log`、`artifacts/hover-group-native-release.txt`、`artifacts/hover-group-native-dpi-release.txt`、`artifacts/hover-group-release-app.png`。诊断和构建输出不提交。


## <a id="panel-categories-validation"></a>面板分组与统一内容验收（2026-10-10）

设计见 [panel-categories-design.md](../interface/panel-categories-design.md)。仅 Qt/QML 修改，Rust 和 C ABI 1.8.0 不变；布局 v6 增加可选水平 row 角色，旧的普通水平节点继续表示独立列。按用户后续要求保留历史每 20ms 逐条撤销/重做的跳转行为，此次仅删除历史面板底部按钮。

外侧左右边吸附完整列，内侧左右边把完整组与新面板组成并列组，垂直插入在整组之前/之后。拖动预览为整列窄边发光，包含图标列的空白高度；鼠标附近目标优先，窗口边缘接触为无指针目标时的后备。回归用“导航并列历史/颜色标签，图层为下方另一组”的真实结构验证树角色、最外侧与内侧识别、独立新列、整列从主窗拖出、Escape 取消、吸附另一列外侧、保存恢复，左右结构均不被摊成上下排列。

图标折叠把同组左右内容汇成一列图标；不同组之间留 8px 分隔槽，居中的 18px × 1px 横线为 #1B1C1F。同组任一图标打开整个左右/标签树，其他成员图标切换活动内容并置顶；当前活动图标再次点击收回。不同组允许同时打开，空白/失焦不关闭，宽高和偏移记住。双击展开窗顶部只关闭该窗，来源列仍为图标状态，其他组不受影响。测试读取真实 QML 项、操作鼠标与窗口，检查字号/调色板一致，历史内容没有 undo/redo 图标。

展开主窗、原生浮窗和侧边窗继续共用 PanelContent/PanelGroup；PanelWindow 统一浮窗调色板，避免默认 Controls 把按钮绘成白色。为避免 DockWorkspace→DockTile→PanelFlyout→DockWorkspace 的静态 QML 类型循环，图标列按需加载侧边窗，内部仍使用同一 DockWorkspace 和同一内容组件；活动画布属性采用实时绑定，切换文档不保留旧画布引用。

浮动列仅最上方拖动/标签栏背景 75% 不透明，下方标题/标签栏 #05080A 完全不透明；顶栏之后正文背板 #1C1E21 遮住全部空白。读取顶部 alpha、下方栏颜色及实际 grabWindow 像素，验证下方栏与靠近底部空白 alpha=255。侧边组和单面板浮窗顶部透明回归也保留。

导航只保留填满内容区的缩略图，删除尺寸、百分比、适配/实际像素按钮和下方空白。红框为画布视口映射到文档后裁剪的区域，平移、缩放、适配、多文档切换、独立文档浮窗均同步；仅视图变更不增加绘画历史。测试精确比较预览映射的框位置和大小，检查旧按钮消失。Windows 实窗截图 artifacts/panel-categories-native-final.main.png / .row.png 已人工检查，诊断图片不提交。

Qt 普通回归含生命周期 57 项、两倍 DPI 33 项，无失败/跳过；两项 CTest 共 51.18 秒。Windows 11 / Qt 6.8.3 / MSVC 实窗六个行为槽含生命周期 8 项通过，5100ms，覆盖鼠标拖动/取消、同组整窗、红框、顶部/下方像素和 Win32 SendInput 调整侧边窗尺寸；日志 artifacts/panel-categories-native-final.txt。跨窗坐标警告来自拖动时向目标窗口发送全局坐标的 Qt Test 路径，不影响行为断言。

完整 python tools/check.py 通过：Python 工具与真实 Git 检出、Rust fmt/clippy/工作区与文档测试、release、cbindgen 严格字节检查、C11/C++20 static/shared ABI、Qt 普通/两倍 DPI，6 项 CTest 无失败，共 52.45 秒。日志 artifacts/panel-categories-final-check.log 与 build/verify-ui/qt-ui-tests.txt / qt-ui-highdpi.txt。已重新构建 build/qt/bin/Release/drawverse.exe 并完成 deploy_qt，日志 artifacts/panel-categories-deploy.log。所有文本 LF/no-BOM，git diff --check 通过，构建输出不提交。macOS/Linux 原生透明与拖动仍需对应实机验证。


## <a id="panel-fold-sizing-validation"></a>面板折叠尺寸验收（2026-10-11）

设计见 [尺寸保持](../interface/panel-fold-sizing-design.md)。

### 问题与修复

- 真实回归基线：工具栏与画笔列同处浮窗，收起画笔列后，工具栏从 36px 膨大为 389px。紧凑图标列分配覆盖了工具栏的固定宽度。
- 工具栏宽度最终优先应用，仍受 36–72px 用户宽度约束；收起前共享布局记录相邻面板尺寸，浮窗按新内容宽度收窄，保持位置和高度。展开恢复原宽度，纵向余量不分给其他面板。
- 保存/恢复浮窗的通用几何函数曾强制最小 150px，导致 67px 的工具栏/图标列组合恢复后变宽；读取已验证浮窗几何时允许 36px 下限，实际窗口仍按内容最小值限制。
- 布局 v6 的可选 retainedWidths 与既有 retainedHeights 配合；未知/越界尺寸忽略，旧布局不要求这些字段。取消拖动恢复尺寸快照。用户主动调整窗口或分割线解除对应方向的尺寸保持；工具栏和图标列仍保持自身规则。
- 旧的已折叠布局从保存的展开宿主宽度重建缺失尺寸，加载时就将膨大的组合窗收窄；已有展开尺寸不覆盖。收起状态下调整工具栏宽度，宿主同步改变，图标列保留空间。
- 新 Qt 用例覆盖三种工具栏宽度、反复收起/展开、窄窗保存恢复、独立并列面板宽高保持、两个列依次收起与展开、手动调整后展开保持新尺寸。原生窗口为整数尺寸，分割比例的亚像素尺寸允许小于 1px 的舍入差。

### 验证结果

- `python tools/check.py` 完整通过：6 项工具/真实 Git 检出测试、Rust fmt / Clippy / 全目标及文档测试、Release 构建、生成头严格字节检查、4 项 C11/C++20 静态/动态 ABI；CTest 6/6，无失败或跳过。ABI 保持 1.13。
- Qt 6.8.3 普通界面 84/84，两倍 DPI 54/54。新用例验证三种工具栏宽度（含折叠后的主动修改）、反复展开、当前布局和旧布局恢复；独立面板保存宽高、主窗关闭高度及工具列覆盖、画布像素定位等旧回归保持通过。
- Windows 原生专项 9/9，原生两倍 DPI 专项 6/6；包含收起尺寸、旧布局迁移、实际浮窗列拖动与取消、图标列常驻状态。原生测试在请求窗口调整后等待叶布局生效再记录基线，避免读取尚未更新的旧尺寸。
- 默认工具栏 36px、图标列 28px，加分割线和窗口边界，组合窗为 67px；55px 和 72px 工具栏分别对应 86px 和 103px。窗口位置/高度保留，展开恢复原宽度。已检查 `artifacts/fold-sizing-native.36.png`，呈现用户图三的窄列效果。
- `cmake --build build/qt --config Release` 完成程序/DLL 部署；`drawverse --preview` 启动、真实三笔绘制、截图及退出码 0 均通过。

本地日志与截图：`artifacts/fold-sizing-full-check.log`、`artifacts/fold-sizing-native-final.txt`、`artifacts/fold-sizing-native-highdpi.txt`、`artifacts/fold-sizing-app.png`。构建与诊断产物不提交。


## <a id="panel-presentation-validation"></a>面板状态与紧凑信息栏验收（2026-10-10）

设计见 [panel-presentation-design.md](../interface/panel-presentation-design.md)。仅 Qt/QML 修改，Rust、C ABI 1.8.0 不变；布局 v6 增加可选 panelViews，老布局可恢复。

图标首次点击打开、再次点击收回对应面板，其他面板仍打开；新打开的面板置顶，空白和失焦仍不收回。宽高与相对来源列的导航偏移按面板 ID 独立保存，侧边滑动或调整大小后收回/打开继承，布局保存/恢复同样继承。新屏幕与工作区边界会约束恢复位置。Qt 回归验证正常恢复、无可选字段的旧布局、非法宽高/极端偏移/未知面板不会污染布局，以及重置默认布局清除状态。分数 DPI 坐标统一取整，避免收回/打开偏移一个像素。

控件、面板与分隔描边统一 #1B1C1F，选中/焦点由填充与文字表达；拖放与几何选区的语义提示仍保留。工具标签顶部圆角 3px。停靠顶部拖动栏/标签栏背景 #05080A，浮动时背景 75% 不透明；原生工具窗口与面板根不再垫不透明背景，正文仍 #1C1E21 不透明。回归读取属性并检查实际像素：Qt 软件渲染 grabWindow 返回 RGB32，顶部半透明色预乘后为 (4,6,7)，其他保留 alpha 的后端按 (5,8,10,191) 验证；正文像素不变。检查了 Windows 实窗截图 panel-presentation-native.main/color/brush.png，诊断图片不提交。

底栏实时显示工具、共享画笔预设、画布尺寸和非蒙版图层数量，右侧缩小/百分比/放大/适配。验证橡皮擦选笔刷保留橡皮擦、移动/椭圆工具名称、图层新增、多文档切换及全部关闭的占位/禁用；中心放大/缩小文档点不漂移，范围和非法缩放输入有界，适配有效，视口操作不增加绘画撤销。工具条的适合窗口入口移除，菜单/F 保留；文件任务取消与状态提示仍可达。

Windows 11 / Qt 6.8.3 / MSVC 原生实窗四个行为槽通过，含生命周期共 6 项，3349ms：panelPresentationRemembersFlyoutsAndPaintsActualHeaderAlpha、compactStatusReflectsDocumentAndZoomControlsPreserveCenter、iconRailsSwitchSlideDismissAndDragPanels、floatingIconRailsKeepBackgroundSidePanelsAndReturnState。最后一项包含 Win32 SendInput 实际边框调整宽高与展开/收起列归位。连续重建窗口的测试筛选可见窗口并等待曝光，避免抓到延迟销毁的旧窗；实际跨窗拖动坐标提示不代表失败。日志 artifacts/panel-presentation-native-final.txt。

完整 python tools/check.py 验证包含 Python 工具/真实 Git 检出、Rust fmt/clippy/工作区与文档测试、release、cbindgen 字节检查、C11/C++20 static/shared ABI、Qt 普通及两倍 DPI。Qt 普通含生命周期 53 项、高 DPI 30 项，6 项 CTest 通过，50.06 秒，无失败/跳过。日志 artifacts/panel-presentation-final-check.log 与 build/verify-ui/qt-ui-tests.txt / qt-ui-highdpi.txt。已重新构建 build/qt/bin/Release/drawverse.exe 并运行 deploy_qt，部署日志 artifacts/panel-presentation-deploy.log。文本 LF/no-BOM、git diff --check；构建输出不提交。macOS/Linux 原生透明与窗口操作仍需相应实机验证。


## <a id="panel-refinement-validation"></a>面板细化与悬停预览验收（2026-10-10）

设计见 [panel-refinement-design.md](../interface/panel-refinement-design.md)。完成本轮 1–10 项界面反馈与数位板轮廓反馈，历史名称单独在后续模块处理。共享 PanelContent、CompactComboBox、CompactSlider 和 LayersPanel 同时用于停靠、浮窗及侧边展开。

- 浮窗四个方向移走相邻叶后，剩余窗口尺寸与位置等于移走前剩余叶占用矩形；保留纯工具列宽度约束及拖动取消恢复。主窗仍铺满工作区。
- 色块单击立即交换，断言无需等待双击间隔；不存在 brushColorHex 控件，也删除对应提示与详情栏色块。
- ABI 1.9 新增完整合成混合预览，Rust 验证原快照像素不变及瓦片 Arc 共享；FFI 检查两个合成槽像素、非法参数、旧世代、替换/取消恢复和修订/历史/图层元数据不变。Qt 真实悬停同时更新画布/导航，退出/关闭恢复，点击只新增一个正式历史记录。
- 下拉组合框条目 20px、字号 9px、统一深色；百分比弹出宽 127.5px、padding 7.5px、滑动条高 16.5px、滑块 6.75×9px，均为原尺寸 75%。HSB 白色向上三角位于渐变下方。
- 主窗 1px #63666B、50% 不透明外描边使用独立透明、输入穿透、不取焦点窗口；原生几何为主窗向外各扩 1px，最大化隐藏、还原重新显示，顶部菜单仍高于浮窗。画布标签左侧 8px，10px 上圆角，底色与工具详情栏一致；类别横线 #3B3D42 居中，控件描边 #1B1C1F 保持。
- 数位板 TabletMove 无按键悬停及窗口/画布项两条路径均按全局坐标更新笔刷轮廓，支持小数坐标，未新增笔触历史；大写十字、离开感应范围隐藏、鼠标和空格平移保持。测试使用正常 QML 生命周期验证，避免把合成设备/独立栈窗口的 Qt 清理问题计作通过。

最终验证：完整 python tools/check.py 通过，Rust fmt/clippy/tests、生成头严格字节检查、真实 Git 检出构建和 C11/C++20 静态/共享 ABI 检查、普通 Qt 与两倍 DPI Qt 共 6 个 CTest 全通过（55.76s）。Windows 原生专项 7 个测试槽加初始化/清理共 9 项通过（4.348s），无 QML 警告。日志位于 artifacts/panel-refinement-final-check.log 与 artifacts/panel-refinement-native.txt。

Qt 6.8.3 / MSVC 2022 / Windows 11；真实硬件由用户测试反馈，本轮验证为 Qt 数位板事件接入回归，未宣称完整硬件矩阵验收。


## <a id="panel-tab-collapse-validation"></a>面板标签双击收回验收（2026-10-10）

设计见 [panel-tab-collapse-design.md](../interface/panel-tab-collapse-design.md)。本轮修复用户第 6 条残留缺口，并补齐第 11、25、27 条此前实现但缺少断言的共享行为；Qt/QML、CanvasItem 的空格平移状态查询与 Qt Test 有改动，Rust、C ABI 1.10、布局 v6 结构、设置格式与历史语义不变。

### 修复

`ui/qml/PanelGroup.qml` 的标签 `panelTabGrip` 双击原先写 `setColumnCollapsed(id,!root.flyout)`：在侧边展开窗（flyout）里等于“展开来源图标列”。现改为 `flyout ? dismissRequested() : setColumnCollapsed(id,true)`，与页头拖动栏双击一致——只收回当前呈现，绝不展开来源列。停靠/浮动列双击标签仍折叠为图标。正文继续共用 `PanelContent`，页头/标签/正文容器继续共用 `PanelGroup`，未新增第二套渲染路径（全仓只有 DockTile 一处 `PanelGroup`、PanelGroup 一处 `PanelContent` 实例化）。

### CanvasItem 改动

`spaceHeld` 是应用级“按住空格”状态，原先只有测试不可见的可写变量。为让“文本输入时按空格不误平移”可被真实断言：

- `ui/src/CanvasItem.h` 增加只读 `spacePanning`（`m_space || spaceHeld`）与 `spacePanningChanged`，取值实现保持在 .cpp，应用级 `spaceHeld` 仍为文件内部符号；
- 所有写入统一经 `setSpacePanning(bool)`（全局态）与 `setKeySpace(bool)`（聚焦画布的按键态），两者都按合并后的 `spacePanning` 值判断变化并发射信号，满足 Q_PROPERTY 通知契约；`WindowDeactivate` 现在也清空空格平移状态（此前会残留）；
- 按键、失活、释放、自动重复抑制的既有语义不变。

### 新增回归（ui/tests/ui_tests.cpp）

- `panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation`
  - 默认右侧同类别列折叠为图标列；点击图标打开类别展开窗；展开窗顶层标签栏 alpha≈0.75（第 11 条顶部浮动栏 75% 不透明），停靠栏 alpha≈1。
  - 同时打开颜色类别展开窗，双击导航展开窗页头只收回该窗口：整列仍为图标态、图标列可见、另一个展开窗不受影响（设计中的“其它已打开展开窗不受影响”）。
  - 再次打开后双击面板标签 `panelTab:layers`：窗口消失、整列仍为图标态——本次修复的行为。
  - 关闭另一个展开窗后颜色列仍为折叠状态；停靠列恢复展开后双击标签仍折叠整列，保持既有语义。
  - 红/绿证据：把该行临时还原为 `!root.flyout` 后重编译，本用例在“双击标签后整列仍为图标态”断言处失败（`ui_tests.cpp:2226`，`icons` 为 false：来源列被重新展开）；恢复修复后通过。日志 artifacts/panel-tab-collapse-red.txt。
- `textFieldsKeepSpaceAndHistoryReplayStaysStepped`
  - 第 25 条：真实聚焦的 `TextField` 按空格只输入空格（“78” → “78 ” → 退格回 “78”），同一时刻画布 `spacePanning` 为 false、撤销深度不变；用后删除该临时控件。
  - 第 27 条：以 4 笔真实历史点击深度 0 条目，定时器 `interval == 20`，点击后按 5ms 采样深度序列必须依次经过 4→…→0（`seen.size()>=3`，首尾为 4 与 0），即逐条回放而非瞬间跳转；随后定时器自行停止。该断言在“瞬间跳转”实现下会因看到 4 与 0 两段而失败。

### 独立复核

verifier 队友核对了完整 diff、单渲染路径、生成头/构建输出未污染、两级 DPI 重复运行无抖动，并指出三处需要加强：`spacePanning` 通知不完整、设计文档未写明 CanvasItem 改动、逐条回放断言无法区分瞬间跳转。三处均已按上面内容修正后重新验证。

### 验证结果

- 改动文件：`ui/qml/PanelGroup.qml`、`ui/qml/PanelContent.qml`（仅给历史回放 Timer 增加 objectName）、`ui/src/CanvasItem.h/.cpp`、`ui/tests/ui_tests.cpp`、`ui/CMakeLists.txt`（两倍 DPI 列表加入两个新用例）、`docs/*`。
- Qt Test：普通 DPI 68 项、两倍 DPI 39 项全部通过（0 失败、0 跳过，无 QML 警告）。日志 build/verify-ui/qt-ui-tests.txt、qt-ui-highdpi.txt。两个新用例再加 `-repeat 6` 共 24 项通过，无抖动。
- 完整 `python tools/check.py` 通过：Python 工具与真实 Git 检出、Rust fmt/clippy/tests/doc、release、cbindgen 严格字节检查、C11/C++20 static/shared 共 6 项 CTest 全通过。日志 artifacts/panel-tab-collapse-final-check.log。
- 部署：`cmake --build build/qt --config Release --target deploy_qt` 更新 build/qt/bin/Release/drawverse.exe，日志 artifacts/panel-tab-collapse-deploy.log。

环境：Windows 11 / Qt 6.8.3 / MSVC 2022。Qt 6.5–6.7 未在本机运行验证，macOS/Linux 原生行为仍需各自实机验证。


## <a id="persistent-panel-rails-validation"></a>常驻图标面板列验收（2026-10-10）

后续验收见 [panel-presentation-validation.md](interface.md#panel-presentation-validation)：同图标再次点击现为收回，本文记录前版已验证的行为；多开与空白不关闭仍保留。

设计见 [persistent-panel-rails-design.md](../interface/persistent-panel-rails-design.md)。仅修改 Qt/QML；核心、ABI 1.8.0 与布局 v6 不变。按本次用户说明，取代之前“全应用唯一临时窗、空白/失焦收回”的行为。

每个图标对应独立原生工具窗，内容只显示对应面板；同组/不同组可同时打开，改变来源活动标签不改变其他已打开面板。重复点击已打开图标调用 raise/requestActivate，Windows 原生 Z 顺序断言验证最近点击位于其他面板之前。空白和窗口失去激活保持打开，收回按钮与面板内 Escape 仅关闭该窗；图标拖出、展开列、移除来源或销毁工作区清理对应窗口。

图标列背景与空白统一 Theme.surface (#1C1E21)：布局为紧凑图标节点补充完整列背景，浮动列保留高度、允许调高。Qt 截图像素断言确认主窗附着列与独立列空白同色。短浮动列旁的展开面板不按列高裁剪；导航沿侧边锚定、移动父窗同步位置，正文底部可超出列底部。面板边框使用真实 startSystemResize，支持独立宽高与面板最小尺寸。Windows SendInput 回归在边框角区中心注入真实按下、移动和松开，验证宽高均改变而列高保持不变；等待边框布局后注入，分数 DPI 下避开窗口最外侧的透明读回边缘。

整个浮动列以独立列归位，保留自身展开/图标状态。菜单返回保留整个工具树；真实主区边缘拖动验证两种状态，保存/重开也保持。明确插入接收列时仍继承接收列状态；单个图标拖出为展开面板。原普通主窗/浮窗标签排序、面板菜单空白关闭保留。

回归覆盖：iconRailsSwitchSlideDismissAndDragPanels、floatingIconRailsKeepBackgroundSidePanelsAndReturnState、panelTabsSwapWithinTheirBarBeforeDetaching、panelColumnsUseOneHeaderAndDragTheActualWindow，以及原菜单和工具条回归。工具条浮动会重建控件，测试现在查询浮动后的新拖动柄，避免访问已销毁的旧控件。Qt 软件截图在分数 DPI 的右/下侧最多一个逻辑像素的未绘制读回边缘，也在原生 RGBA 窗口上裁除；菜单角形状/颜色及重开完整正文比较仍保留。

Windows 11 / Qt 6.8.3 / MSVC 六个实窗槽全部通过，含初始化/清理 8 项，4855ms；日志 artifacts/persistent-rails-native-final.txt。已检查 artifacts/floating-native.rail.png、.layers.png、.history.png 和 artifacts/persistent-native.main.png：短图标列背景一致，面板正文高于来源列且内容完整。诊断图片与日志不提交。

最终源码 `python tools/check.py` 完整通过：Python 工具与真实 Git 检出、Rust fmt/clippy/工作区和文档测试、release、cbindgen 严格字节检查、C11/C++20 static/shared ABI、Qt 普通与两倍 DPI。六项 CTest 全部通过，49.02 秒；Qt 普通含生命周期 50 项，高 DPI 28 项，无失败或跳过。日志 artifacts/persistent-rails-final-check.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

当前用户正在运行 build/qt/bin/Release/drawverse.exe，链接器无法覆盖该文件。已将本轮完整验证构建的 build/verify-ui/bin/Release/drawverse.exe 复制为 build/qt/bin/Release/drawverse-panel-rails.exe，并执行 windeployqt 部署；SHA-256 两者相同。未关闭当前程序。部署日志 artifacts/persistent-rails-deploy.log，测试与部署程序使用同一实现资源。文本 LF/no-BOM，git diff --check 通过；macOS/Linux 原生操作仍需相应实机验证。


## <a id="taskbar-window-validation"></a>任务栏与原生窗口恢复验收（2026-10-10）

设计见 [taskbar-window-design.md](../interface/taskbar-window-design.md)。仅修改 Qt/QML，ABI 1.8.0 与布局 v6 保持。

主窗显式声明系统最小化/最大化/系统菜单能力；Window | FramelessWindowHint 单独组合不会得到 Qt Windows 后端的默认最小化标志。保留 QML 标题栏，通过主窗 HWND 限定的 native filter 阻止非客户区标题框绘制，其他窗口与系统状态消息仍由 Qt 处理。

Windows 原生后端单独保存普通窗口位置和尺寸，最大化/最小化过渡不覆盖记录；离屏和其他后端保留 Qt 自身几何恢复行为。最大化延迟恢复检查当前显示状态，快速恢复后再次最小化不会被旧请求打开。

旧代码新增回归先失败于 WS_MINIMIZEBOX 缺失；仅补标志后，原生截图继续复现用户报告的小标题框覆盖菜单，QQuickWindow::grabWindow 和 WS_CAPTION 检查均不能发现它。加入非客户区绘制过滤后，恢复前后真实合成截图的菜单区域一致。DWM 对文字混合偶有单通道一级舍入，回归允许各通道最多两级差异，保留全部区域像素检查。

mainWindowRestoresWithoutNativeFrameOrClippedContent：普通/最大化各三轮系统命令或 QML 按钮最小化，SC_RESTORE 恢复；系统窗口能力、iconic 窗口移出工作区、正常窗口无 caption、完整客户区与内容、几何和圆角区域。恢复后从最大化还原普通窗口仍回到原位置/尺寸；另检查恢复与再次最小化连续到达时保持 iconic。

nativeMenuBarBlursLiveBackdropWithoutMenuSnapshots：普通/最大化各三轮真实原生恢复；菜单中部保持实时模糊，正常上角保留外部背景，最大化无圆角；同一显示状态下恢复前后左侧菜单全部像素比较，直接覆盖系统标题框残留。每种状态单独采样基线，避免把不同圆角/窗口尺寸下的 DWM 模糊核差异作为残影。

dockSeparatorsUseThinDarkGrayAcrossMainAndFloatingColumns：主窗面板列及组合工具浮窗的分隔统一一像素 #2B2D31，普通边框仍采用 Theme.line。菜单测试先移开鼠标再验证默认关闭按钮颜色，避免继承前一个实窗测试的 hover。

Windows 11 / Qt 6.8.3 / MSVC 原生三槽通过（含生命周期 5 项，14956ms）：恢复与快速再次最小化、灰黑分隔、普通/最大化重复恢复后的真实合成模糊/圆角/菜单像素。日志 artifacts/taskbar-native-final.txt。另有菜单与图标临时面板实窗二槽通过（含生命周期 4 项，42382ms），日志 artifacts/taskbar-native-interaction.txt。截图 artifacts/taskbar-final.png.title.png 已检查，普通窗口上角正确、实时模糊保留、关闭 hover 红色，未出现原生标题残留。截图和日志不提交。

最终源码 `python tools/check.py` 全部通过：Python 工具与真实 Git 检出、Rust fmt/clippy/工作区及文档测试、release、cbindgen 头严格字节检查、C11/C++20 静态/动态 ABI、Qt 普通与两倍 DPI。六项 CTest 全通过，45.28 秒；普通 44 个测试槽（含生命周期 46 项），两倍 DPI 22 个测试槽（含生命周期 24 项）。日志 artifacts/taskbar-all-checks.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

`cmake --build build/qt --config Release` 与 Qt 部署通过，日志 artifacts/taskbar-launch-build.log，更新的程序为 build/qt/bin/Release/drawverse.exe。修改文本保持 LF，git diff --check 通过。原生任务栏能力与系统最小化/恢复命令路径均回归；未自动点击 Explorer 的任务栏按钮。macOS/Linux 原生窗口尚需相应平台实机验收。


## <a id="window-recovery-validation"></a>窗口恢复 / 边缘吸附 / 标签排序验收（2026-10-09）

设计见 [window-recovery-design.md](../interface/window-recovery-design.md)。仅修改 Qt/C++/QML，Rust 和 ABI 1.8.0 未修改，布局继续使用 v6。

任务栏能力与恢复后的原生标题框残留后续修复见 [taskbar-window-validation.md](interface.md#taskbar-window-validation)，新增真实合成菜单像素比较。

### 实现结果

主窗跳过最小化/隐藏时的圆角裁剪，C++ 同时检查 IsIconic，避免对 Windows 的最小化小矩形设置区域。QML 记录最小化前的显示状态并恢复最大化，解决 Qt 无边框最大化的原生恢复丢失状态。文档与工具浮窗最小化期间不记录临时几何。

图标临时窗全应用唯一；替换时立即隐藏旧窗，关闭旧窗不清除新窗登记。鼠标、触控和数位笔外部按下关闭并消费输入；Escape 和失焦关闭。失焦延迟回调用窗口身份及显示修订保护新打开/重新激活的临时窗。新窗主动激活，跨列/同列切换仍可用。

工具面板四边与主工作区左右边缘统一 24px 内外容差，选择最近可见边；拖动窗边界参与计算，排除源宿主和同一拖动列。Windows 按本应用原生窗口的前后次序排除被其他本应用浮窗遮挡的目标。只有标题标签区接收标签合并，正文不再默认合并。DockEdgePreview 统一显示窄边发光，删除大面积覆盖和中央文字提示。普通拖放也使用就近边规则；同组标签排序保留。

单画布浮窗窗口背景、标题、最小化及关闭按钮共用 #202226，关闭仅 hover/按下变红。图标列改用 #1c1e21 面板表面色，图标文字色保持区分；删除工具条拖动说明。参考图布局 API 与启动自动应用已删除，菜单只保留“默认布局”，新用户使用双列停靠；保存的用户布局仍恢复。

标签在当前栏内拖动时显示目标下沿，在松手时交换源/目标位置并保留活动面板；8px 容差内不创建浮窗，越出标签栏才拆出。普通面板和图标临时窗均支持，顺序经布局 v6 持久化。

### 回归与视觉

mainWindowRestoresWithoutNativeFrameOrClippedContent：普通/最大化各三轮系统命令或 UI 按钮最小化、原生 SW_RESTORE 恢复；校验显示状态、几何、Win32 客户区/窗口尺寸一致、区域中心可见、完整渲染尺寸与不透明像素、画布仍存在。

iconRailsSwitchSlideDismissAndDragPanels：同列及跨列替换保持唯一临时窗、历史内容切换、侧边滑动、鼠标/触控/数位笔关闭不绘画；Windows SendInput 实际点击画布空白关闭；失焦、Escape、反复打开、图标直接拖出及继承状态。

draggingPanelsSelectsNearestExposedEdgeAndShowsEdgeGlow 与原有列/空工作区交互：实际窗口拖动在四边内外范围选择对应目标，正文无合并，发光模式和最终停靠一致；自身/整列排除，画布独占和无画布归位仍通过。

panelTabsSwapWithinTheirBarBeforeDetaching：普通面板及临时面板内横向拖动交换标签，不创建浮窗，活动页不丢失；保存恢复保持顺序；离开标签栏真正拆出，Escape 还原。defaultLayoutRestoresTwoDockedColumnsAndMenuEntry：菜单无两个旧名称，默认命令恢复两列并保存恢复。多文档原有测试增加单画布标题背景一致校验。菜单残影检查比较内部全部文字/背景像素，排除 1.1x 缩放最外侧的一个像素覆盖边界，保留不透明度及连续重开检查。

Windows 11 / Qt 6.8.3 / MSVC 实窗最终九个测试槽全通过（含初始化/清理 11 项，57124ms），含原生模糊与圆角验收，无 QML 警告。日志 artifacts/window-recovery-native-final.txt。截图已检查：artifacts/window-recovery-edge.png、window-recovery-rail.main.png、window-recovery-rail.history.png、window-recovery-documents.png.single.png。原生跨窗口 Qt Test 坐标提示属于测试鼠标离开源窗。截图与日志不提交。

### 完整验证

最终源码 `python tools/check.py` 全部通过：Python 工具/真实 Git 检出、Rust fmt/clippy/工作区与文档测试、release 构建、cbindgen 头严格字节检查、C11/C++20 静态/动态 ABI，Qt 普通与两倍 DPI。六项 CTest 全通过，44.44 秒；普通 43 个测试槽（含生命周期 45 项），两倍 DPI 21 个测试槽（含生命周期 23 项）。日志 artifacts/window-recovery-full-check.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

`cmake --build build/qt --config Release` 与 Qt 部署通过，日志 artifacts/window-recovery-launch-build.log；可直接运行 build/qt/bin/Release/drawverse.exe。修改文本均为 LF，git diff --check 通过。核心/ABI 与构建输出未提交。macOS/Linux 原生窗口及真实数位板硬件仍需相应平台验收。


## <a id="workspace-tools-validation"></a>工具列、稳定视口与交互验收（2026-10-10）

设计见 [workspace-tools-design.md](../interface/workspace-tools-design.md)。本轮完成用户 1–18 项界面反馈；仅 Qt/QML 修改，Rust/C ABI 1.8 保持，布局 v6 增加可选 toolWidth，笔刷设置 JSON v1 增加可选 toolRadii。历史每 20ms 逐条跳转保留。

工具列侧向停靠围绕整个面板列，测试构造图层/颜色上下两组，工具列高度覆盖两组。混合浮窗拆走面板后剩余工具窗立即缩回；正文宽度 36–72px，纯工具浮窗含边框 38–74px，能放大后缩回，高度可调，宽度保存恢复。停靠分隔线同样调整工具宽度。

拖动吸附只按鼠标到目标边距离 24 逻辑像素判定，窗口边接触不触发；回归明确让拖动窗边贴到目标、鼠标仍远离，检查目标不被选择。主窗边、独立列外侧和浮窗边统一显示独立非交互透明提示窗，窄高亮位于目标边外；检查四边几何、输入穿透和释放销毁，Ctrl 抑制/取消保留原有回归。折叠列展开按钮单击展开、按住拖动整列，Escape 取消后仍折叠，拖动松开不展开。

左右列展开/收起均保持文档原点场景坐标和缩放，新的画布范围只裁剪；不同原生窗口移动及文档切换保留原有行为。文档标题上圆角 10px、下平边，详情栏高 36px；实际 QML 和原生截图检查通过。画布偏移阴影已删除，画布外像素为 #17191C。主导航栏为 #05080A、75% 不透明，主窗最外 1px 描边 #63666B，内部描边 #1B1C1F。

画笔/橡皮各自记住大小，同一工具跨预设保留大小，真实笔触/擦除仍共享活动预设。大小修改不重新生成列表预览，所有预览使用固定中等大小；间距/不透明度仍按预设生成异步引擎预览，旧 token 被拒绝。两工具大小保存回读、旧设置兼容和错误数据验证通过。前景/第二色块单击交换、双击输入对应 HEX，双击不先交换；第二颜色由同一 PaintCoreClient 提供。

CapsLock 关闭显示实际工具大小×视图缩放的黑白双线笔刷轮廓，开启显示十字；移动/选区/空格的光标保持。点击笔刷后焦点仍在面板时，首次空格拖动画布平移 30×20px，撤销深度仍为 0；文字输入保留空格。顶部菜单采用独立窗口最高层，原生检查 WS_EX_TOPMOST 以及再次 raise 浮动面板后菜单仍在其上，反复打开没有残影；小数倍 DPR 的软件截图未绘制边缘按原有侧边菜单策略裁去，仍比较实际菜单像素。

原生标题栏单击/双击不提前进入系统移动，普通窗口越过阈值后才调用 startSystemMove，最大化拖动继续恢复普通尺寸并跟随鼠标。Windows 排队系统消息可能不给 nativeEventFilter 的 result 指针，已检查非空后写入。回归使用 PostMessage 验证队列过滤；同步 SendMessage 绕过全局过滤器、进入系统移动循环后的人工退出不计为通过。

最终验证：

- Windows 11 / Qt 6.8.3 / MSVC，原生 10 个行为槽（含生命周期 12 项）全部通过，17036ms，无失败、跳过或 QML 警告；日志 artifacts/workspace-tools-native-final.txt。包括工具整列/缩回/保存、按钮拖动/像素固定、颜色/轮廓/空格、菜单置顶/像素、四边提示/鼠标判定、最大化恢复跟随、无边框恢复、底层模糊 HWND 和真实桌面圆角模糊像素。
- 普通/最大化各多轮最小化恢复、移动/缩放、模糊开关和销毁，最底层圆角外的黑白格保持清晰，菜单内部仍真实模糊；本轮颜色和外描边更改后原生回归继续通过。
- 完整 python tools/check.py 全部通过：Python 工具/真实 Git 检出、Rust fmt/clippy/工作区及文档测试、release、cbindgen 严格字节检查、C11/C++20 static/shared ABI、Qt 普通和两倍 DPI。6 项 CTest 无失败，共 56.38 秒；Qt 普通含生命周期 61 项、两倍 DPI 37 项。日志 artifacts/workspace-tools-final-check.log、build/verify-ui/qt-ui-tests.txt / qt-ui-highdpi.txt。
- cmake --build build/qt --config Release --target deploy_qt 通过；程序 build/qt/bin/Release/drawverse.exe 已更新，日志 artifacts/workspace-tools-deploy.log。
- 原生截图 artifacts/workspace-tools-native-preview.main.png 已检查：工具列从顶到底，半圆角标题、较高详情栏、无画布阴影及外描边显示正确；诊断图/日志不提交。文本 LF/no-BOM、git diff --check 通过。

Qt 6.8 的独立 Popup.Window 路径经过上述实测；Qt 6.5–6.7 提供 SideMenuWindow 下方锚定回退，本机没有该版本 SDK，未做运行验证。macOS/Linux 原生透明与层序仍需各自实机验证。
