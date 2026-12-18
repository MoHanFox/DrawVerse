# 工具验收汇总

本文合并自原 `docs/validations/tools/` 下的 32 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [统一调整画布验收（2026-10-30）](#canvas-resize-validation)
- [选区右键操作验收（2026-10-30）](#selection-context-menu-validation)
- [画布90度旋转验收（2026-10-30）](#canvas-rotation-validation)
- [几何选区验收（2026-10-09）](#selection-validation)
- [自由变换常驻纹理预览验收](#transform-resident-preview-validation)
- [图像调整验收（2026-10-28）](#image-adjustments-validation)
- [图层移动实时预览验收](#layer-move-preview-validation)
- [主线 C3 — Move Start & Tracking Responsiveness](#move-start-tracking-validation)
- [主线 C2-B — Exact Tile Cache Reuse 验收](#exact-tile-cache-reuse-validation)
- [主线 C2-B — Guarded Tile Translation Reuse 验收](#guarded-tile-translation-reuse-validation)
- [主线 C2-A — Move Completion Attribution 验收](#move-completion-attribution-validation)
- [主线 C1 — Layer Move Latency Baseline 验收/调查](#layer-move-latency-baseline-validation)
- [长任务资源预算验收（2026-10-21）](#long-task-resource-budget-validation)
- [复杂移动有界交互采样验收](#layer-move-bounded-fallback-validation)
- [液化常驻纹理预览验收](#liquify-resident-preview-validation)
- [长任务真实进度验收（2026-10-20）](#long-task-progress-validation)
- [常驻选区蚂蚁线验收](#selection-resident-ants-validation)
- [Warp折叠预览与确认一致性验收](#transform-fold-consistency-validation)
- [套索、魔棒与油漆桶性能验收](#selection-complexity-performance-validation)
- [GPU 算子与弹性液化验收](#liquify-gpu-operators-validation)
- [大尺寸液化有界并行验收](#liquify-bounded-parallel-validation)
- [大尺寸液化采样验收](#liquify-large-brush-performance-validation)
- [油漆桶验收（2026-10-11）](#bucket-validation)
- [Ctrl 选层、搜索焦点与紧凑变换输入验收](#ctrl-layer-pick-validation)
- [吸色取色环验收（2026-10-12）](#eyedropper-ring-validation)
- [共用选区与套索验收（2026-10-11）](#lasso-selection-validation)
- [液化会话历史最小验收](#liquify-history-validation)
- [液化性能最小验收](#liquify-performance-validation)
- [液化验收](#liquify-validation)
- [框选与套索绘画/擦除性能验收（2026-10-11）](#selection-performance-validation)
- [图片模型与自由变换验收](#transform-validation)
- [魔棒验收（2026-10-12）](#wand-validation)


## <a id="canvas-resize-validation"></a>统一调整画布验收（2026-10-30）

实现与约束见 `docs/tools/canvas-resize-design.md`，ABI 真值为 Rust DTO 和生成头。

### 定向验证

- `cargo test -p paint-core canvas_resize --lib --locked`：4 项通过。跨瓦片裁剪、保留画外像素再扩展恢复、删除后不可恢复、默认白/所选色扩展、非法输入原子性、尺寸与 DPI 撤销重做、磁盘历史及注入写失败、组/隐藏锁定层/蒙版与历史跳转恢复。
- `cargo test -p paint-io --test canvas_resize --locked`：2 项通过。ORA 重新打开后保留画外内容及 300 DPI，PNG pHYs 的 300 DPI 往返。
- `cargo test -p paint-ffi --test async_session canvas_resize_publication_dpi_history_and_rejected_input --locked`：1 项通过。非法宽度拒绝且序号清零，真实 actor 发布尺寸与同 publication DPI，撤销恢复尺寸/72 DPI。
- `cargo clippy -p paint-core -p paint-ffi -p paint-io --all-targets --locked -- -D warnings` 通过；格式化与生成头检查通过。
- `qt_ui_tests` Release 构建通过。软件/offscreen 与实际 Windows/D3D11 的画布交互、选区右键和两种级联菜单共各 4 个功能行通过（含初始化/清理为各 6 passed）。真实边角拖动、取消无历史、扩展与 DPI 确认、撤销重做，以及默认不删除；右键绑定所属文档且不进入历史；图层/图像/选择进入编辑开头，旧裁剪/图像大小不再出现。日志 `build/canvas-resize-ui-final.txt` / `build/canvas-resize-ui-d3d11.txt`。
- 四种静态/共享 C/C++ ABI CTest 通过。`cargo test -p paint-core history_travel --lib --locked` 6 项通过，覆盖跳转/损坏回滚和调整画布恢复。

### 调查及限制

补充 UI 用例曾误用仅 QWidget 提供的 QTest::keyClicks，改成 QWindow 的逐键 keyClick 后重建。首轮 UI 用例本身通过，但菜单用例收集到错误的 QML Connections 信号（onFailure）警告；修正为 onErrorChanged 后复验通过。先前 `inputsValid` 警告为构建过程中两个资源版本不一致，最终一起重建后消失；首轮日志 `build/canvas-resize-ui-first.txt` 保留。第一次 QML validator 后的分号语法错误已修正，构建输出保留。共享 build 曾与另一任务的 Ninja 生成并发导致 failed recompaction/Permission denied，待其结束后重新构建。

宽泛的 `cargo test -p paint-core history --lib --locked` 选中了与此次修改无关的 saturated mix 全算子长测试；运行约 20 分钟后主动中断该测试进程，不作为整个 history 入口通过。未执行总 check、实体数位笔、所有手柄/DPR组合、大图性能矩阵或 JPEG/WebP DPI 验收。选区右键菜单当前五项实际能力与其余参考项边界见 `docs/tools/selection-context-menu-design.md`。

标准 Release EXE 正在运行而保留，交付独立 `build/bin/CanvasResizeReview/drawverse.exe`，静态链接本次核心与 UI。

### 最终收尾复验（2026-10-30）

在暂存提交 4c44cea 上完成最终 Release 重建并重新静态链接独立包。新增命令序号回执的最终资源与 C++ 一致加载：软件及实际 Windows/D3D11 各 6 passed / 0 failed（四个功能行），包含比例 0:0、交换、DPI 输入未失焦直接 Return、真实边框拖动、取消/确认/撤销重做、选区右键及两种级联菜单。日志 `build/canvas-resize-ui-receipt-software.txt` 与 `build/canvas-resize-ui-receipt-d3d11.txt`；旧日志保留。

`build/bin/CanvasResizeReview/drawverse.exe --preview ...` 在 D3D11 环境下完成三笔绘画与窗口抓图，退出 0，产物 `build/canvas-resize-app-smoke.png`。标准正在运行的 EXE 未替换。该冒烟不代替实体输入或所有调整组合验收。

工具栏对齐续修：交换按钮的原生隐式高度抬高布局，取消/确定亦使用了未限定高度的默认按钮。现统一在36px栏内垂直居中，三按钮固定26px；取消/确定为close/check矢量图标加文字。参数区可横向滚动，为右侧操作留固定空间。Qt用例补充按钮/单位/DPI的中心及上下边界断言，并确认contextDistort/contextPerspective不存在。软件与实际D3D11各4 passed（两功能行），日志canvas-resize-alignment-software.txt与canvas-resize-alignment-d3d11.txt，截图canvas-resize-alignment.png；独立CanvasResizeReview已重新链接。

冷历史续修：调整画布进入现有 prepare_result_in，Canvas 命令引用前后不可变瓦片，计账尺寸/选择/图层元数据与瓦片引用；像素按文档 PagePool 的驻留/暂存预算换出，不额外编码完整历史。元数据超预算或存在非本池瓦片时仍走原编码后备。新增1/16驻留瓦片、保留/删除裁剪的重复跳转测试，检查 Arc 身份、注册瓦片不增长、暖缓存零额外 page read、尺寸/DPI/选区及驻留上限；故障测试显式降低元数据预算以覆盖编码后备。首轮不合理1字节历史预算触发既有减法下溢，改用有效1024字节；并发 scratch maintenance busy 改串行复验，未据此更改生产缓存策略。

最终串行 canvas_resize 5项、history_travel 6项及 paint-core --lib 严格Clippy通过；保留初始失败记录，不作端到端耗时或全量验证结论。


### 2026-10-30 三侧描边、调整草稿隔离历史与导航验收

- 核心 `cargo test --manifest-path core/Cargo.toml -p paint-core --lib selection_actions -- --test-threads=1`：7 passed。新增内/外/中覆盖范围、中心空白、原图恢复验证；既有羽化、填充、复制/剪切、冷页和编码历史保持。
- 公开 `paint-ffi --test async_session selection_pixels_public`：1 passed，循环七种 kind；非法值改为 7，FIFO、单历史及撤销/重做通过。ABI 1.96 追加两种描边 kind，结构不变。
- `paint-core` / `paint-ffi --lib` 严格 Clippy、全工作区 fmt --check、生成头 --check 通过；四 ABI CTest 全通过。
- 最终 `selection-resize-existing-controls-{software,d3d11}.txt` 各 5 passed（3 功能及初始化/清理）。菜单测试改为真实右键菜单项与实际弹窗按钮鼠标点击，确认填充显示像素及历史；调整测试涵盖拖动、参数独立撤销重做、Ctrl+Z/Ctrl+Shift+Z、原工具条按钮、中键/空格平移、滚轮缩放、取消不改文档历史、确认单条冷历史与 DPI 恢复。断言无额外历史列表或调整栏撤销按钮。
- 初始失败日志保留：首次导航测试使用修改前的 CanvasItem 对象，禁用绘画时动画缩放被停止，最终即时导航分支重编后通过；延迟 forceActiveFocus 抢走 DPI 输入焦点，改同步；空格由原 CanvasItem 全局过滤器先消费，调整层改观察既有 spacePanning 状态后通过。公开头注释更新后 --check 曾报 drift，重新生成后通过。
- 用户明确不需要新增历史界面，最终删除尝试中的悬浮列表和调整栏新按钮，仅复用原有工具条、编辑菜单和快捷键，草稿记录不混入文档历史。
- Release UI 与核心构建通过。标准 EXE 被用户现有进程占用，未关闭进程或覆盖该 EXE；独立 `build/bin/SelectionCanvasReview/drawverse.exe` 静态链接新 UI/核心并附运行依赖，实际 D3D11 `--preview` 冒烟退出 0，日志及 PNG 在 build/selection-canvas-review-smoke.*。

未运行总 check；未作实体输入、物理显示或新性能宣称。羽化/填充无反应的用户症状本轮未复现，用户随后确认正常；不把它描述为已定位的生产缺陷。


### 2026-10-30 缩放动画、空格与越界遮罩回归

用户指出上一版即时缩放、空格导航失效和角落黑块。删除即时分支，resizeNavigation 只允许调整会话在绘画禁用时运行原动画；禁用 Canvas 不截获空格，覆盖层自行处理并失焦释放。遮罩裁剪到视口，四块互斥分割。

Release qt_ui_tests 构建、头检查及 diff --check 通过。扩展原 canvasResizeInteractiveCancelCommitDpiAndUndo：缩放开始值保持、40 ms 中间值及最终值；空格按住 250 ms 后仍由覆盖层持有并成功拖动；整图移出左上视口后逐块检查遮罩非负、位于视口内及两两不相交。原中键、独立历史、取消/确认和 DPI 检查保留。最终软件与实际 D3D11 各 3 passed（1 功能加初始化/清理），日志 resize-nav-{software,d3d11}-final.txt。测试首版误认为 captureLayoutPosition 返回值，编译失败保留，改用原无返回值接口后通过；早先 initial 日志未包含全部新增断言，不作为最终证据。

标准 EXE 仍被用户进程占用；更新独立 build/bin/SelectionCanvasReview/drawverse.exe，实际 D3D11 --preview 冒烟退出 0，resize-nav-smoke.* 保留。未关闭用户进程，未新增历史界面。ABI/核心算法不变，未跑总 check，未作实体笔/物理显示或新性能结论。


## <a id="selection-context-menu-validation"></a>选区右键操作验收（2026-10-30）

范围：滤镜首项调整子菜单；选区羽化、复制/剪切建层、填充、内部描边；所属画布客户端与模态窗口；单步历史及失败原子性。

新增定向检查：

- paint-core --lib selection_actions：颜色/透明度、负偏移、内侧描边、组合选区孔洞羽化、复制/剪切逐像素 coverage、重复撤销恢复、锁和瓦片预算失败、精确距离场/滤波、冷热分页与编码后备。
- paint-ffi async_session selection_pixels_public：公开入口非法参数、FIFO、五项操作单历史及撤销/恢复。
- Qt selectionContextOperationsModalCancelApplyAndSingleUndo：通过实际 Action 打开模态窗口；取消无历史，填充像素，复制/剪切层数与单历史，羽化不改工具参数，描边确认，错误/绑定循环检查。
- categorizedMenusHoverIntoCompactNativeSubmenus：调整首项归属滤镜、真实菜单与侧窗后备、旋转仍在编辑→图像；原 selectionRightClickMenuUsesOwningDocumentAndDeselects 回归。

初始失败保留：测试首版错误使用不存在的 Layer.locks（实际 appearance.locks）；偏移复制断言错误使用局部 pixel 而非 canvas_pixel，修正坐标后原覆盖断言通过。新窗口 minimumHeight 绑定 height 触发循环，改独立 preferredHeight。首轮 UI 新操作及原右键通过，级联两行在从旋转悬停文件时失败：测试从滤镜迁移后直接 invoke 编辑 open 未更新顶层跟踪，改真实点击编辑入口后复验。首次误在新测试链接完成前运行旧 EXE，报告 unknown test，非功能通过证据。

未运行总 check，不提供实体输入/物理显示延迟或新性能结论。工作区同期画布旋转与翻转/变换历史修改独立保留，不计为本次新操作实现。

补充失败及修复：低预算强制编码首次报 HistoryStorage（原 LayerEdit tag 11 只存一个图层数并要求同 ID），为完整森林新增内部 tag 14 和两份长度/结构校验，保留 tag 11 原约束；六项核心测试最终通过，包含驻留 1/16、历史预算 1024/131328、复制/剪切及三轮恢复。冷页测试首次用 Document::pixel 交替读取两层导致无意义逐像素换页，改逐层行读取，首轮耗时/失败不作为性能数据。首次新编码错误用了核心 Error 作为 io::Error，修正为 InvalidInput。尝试 --test history_travel 指向不存在集成目标，随后按 --lib history_travel 六项实际通过。

独立导出暂存变更到 build/SelectionOperationsStagedCheck：paint-ffi check、selection_actions 六项和生成头 --check 均通过，证明未依赖同期旋转工作区改动。第一次零上下文暂存补丁因排除同期行导致插入错位，隔离编译发现语法错误；改按 HEAD 原始行坐标精确构造暂存内容后重新独立检查通过。

最终 UI 首轮软件 7 passed（含五功能行及初始化/清理）；D3D11 同期六行通过，新操作行在 sampleDocumentPixel 断言失败。该入口读取主 CPU view0，而 GPU 按需策略可暂停该视图；测试改为抓取实际 Canvas 场景图并断言填充像素，不为测试强制 CPU 或更改生产策略。初始失败日志 selection-operations-d3d11-final.txt 保留，后续复验另存。

最终结果：

- 核心新增六项通过；原 selection_pixels 三项、--lib history_travel 六项通过。
- 公开 selection_pixels_public 一项（循环五种操作）通过；paint-core / paint-ffi --lib 严格 Clippy、fmt --check、生成头 --check 通过。
- 最终软件与实际 D3D11 各 7 passed（五功能行，含新操作、原右键、级联两后备、画布调整，另初始化/清理）：selection-operations-software-recheck.txt / selection-operations-d3d11-recheck.txt。确认实际画布抓图为白色填充及历史名称；保留初始失败日志。
- 四 ABI CTest 通过；标准 drawverse 与 qt_ui_tests Release 构建通过，标准 build/bin/Release/drawverse.exe 已更新。实际 D3D11 --preview 应用冒烟退出 0，selection-operations-app.png 与 out/err 日志保留在 build。
- 三个模态窗口抓图 selection-dialog-{feather,fill,stroke}.png；检查内部边距、标题、输入和底部确认取消。标准应用当时无运行占用，未关闭用户进程。

未做总 check、实体输入或性能宣称。独立暂存内容的代码/头检查与核心六项通过；标准运行包包含工作区同期已构建的其他改动，本提交仅包含选区操作及调整菜单迁移。


### 2026-10-30 三侧描边、调整草稿隔离历史与导航验收

- 核心 `cargo test --manifest-path core/Cargo.toml -p paint-core --lib selection_actions -- --test-threads=1`：7 passed。新增内/外/中覆盖范围、中心空白、原图恢复验证；既有羽化、填充、复制/剪切、冷页和编码历史保持。
- 公开 `paint-ffi --test async_session selection_pixels_public`：1 passed，循环七种 kind；非法值改为 7，FIFO、单历史及撤销/重做通过。ABI 1.96 追加两种描边 kind，结构不变。
- `paint-core` / `paint-ffi --lib` 严格 Clippy、全工作区 fmt --check、生成头 --check 通过；四 ABI CTest 全通过。
- 最终 `selection-resize-existing-controls-{software,d3d11}.txt` 各 5 passed（3 功能及初始化/清理）。菜单测试改为真实右键菜单项与实际弹窗按钮鼠标点击，确认填充显示像素及历史；调整测试涵盖拖动、参数独立撤销重做、Ctrl+Z/Ctrl+Shift+Z、原工具条按钮、中键/空格平移、滚轮缩放、取消不改文档历史、确认单条冷历史与 DPI 恢复。断言无额外历史列表或调整栏撤销按钮。
- 初始失败日志保留：首次导航测试使用修改前的 CanvasItem 对象，禁用绘画时动画缩放被停止，最终即时导航分支重编后通过；延迟 forceActiveFocus 抢走 DPI 输入焦点，改同步；空格由原 CanvasItem 全局过滤器先消费，调整层改观察既有 spacePanning 状态后通过。公开头注释更新后 --check 曾报 drift，重新生成后通过。
- 用户明确不需要新增历史界面，最终删除尝试中的悬浮列表和调整栏新按钮，仅复用原有工具条、编辑菜单和快捷键，草稿记录不混入文档历史。
- Release UI 与核心构建通过。标准 EXE 被用户现有进程占用，未关闭进程或覆盖该 EXE；独立 `build/bin/SelectionCanvasReview/drawverse.exe` 静态链接新 UI/核心并附运行依赖，实际 D3D11 `--preview` 冒烟退出 0，日志及 PNG 在 build/selection-canvas-review-smoke.*。

未运行总 check；未作实体输入、物理显示或新性能宣称。羽化/填充无反应的用户症状本轮未复现，用户随后确认正常；不把它描述为已定位的生产缺陷。


## <a id="canvas-rotation-validation"></a>画布90度旋转验收（2026-10-30）

实现：双向整数置换，交换宽高、DPI不变；整文档层树、隐藏/锁定、蒙版、置入源几何、选区一并旋转。单次Canvas历史保留前后选区，超内存历史预算沿原编码/暂存盘路径回退，未加入结果引用缓存白名单。内部暂存tag13扩展双选区，暂存不跨进程持久化；ORA/PNG格式不变。ABI1.94追加transform11/12和history47/48，DTO布局不变。

通过：
- `cargo test -p paint-core --lib quarter_turn`：4项，含非方形跨瓦片精确像素、四次还原、低驻留/最小合法历史预算的Encoded命令与历史跳转、灰度选区、失败原子性、隐藏锁定嵌套蒙版和偏移、置入源身份。
- 核心canvas_resize 5项、history_travel 6项（有重叠）。
- 公开async_session双向旋转1项及原翻转1项：像素、单历史、撤销重做、参数验证。
- Qt软件及Windows D3D11：旋转尺寸/历史、两行菜单、画布调整各4功能行通过（含初始化/清理共6）；日志build/canvas-rotation-software.txt与canvas-rotation-d3d11.txt。
- paint-core/paint-ffi all-targets严格Clippy、fmt、生成头、四项C11/C++20静态/动态ABI通过。
- 标准build/bin/Release/drawverse.exe和Qt测试构建更新。

调查失败记录：首次测试使用非法1字节历史预算，改为最小合法预算后通过；首次ABI夹具沿用旧视口造成像素失败，改为按旋转尺寸请求并等待对应request_id后通过。最初fmt缺--all、生成器--help及构建目标名错误；首次Qt构建缺MSVC标准库环境，加载vcvars64后通过；第一次UI执行命中尚未重链接的旧测试程序，重链接后通过。初始Release测试使用旧非法夹具失败，最终核心定向结果为Debug。

未跑总check、性能或实体输入/物理屏幕验收。


## <a id="selection-validation"></a>几何选区验收（2026-10-09）

本模块为 ABI 1.8.0。矩形/椭圆、添加/减去/相交、全选/取消/反选已接入 Rust 历史与 Qt 输入；None 与启用但空覆盖不同。选区按文档坐标约束笔刷、擦除及像素蒙版，图层移动后仍正确。选区本身不裁剪显示/导出。OpenRaster 扩展 v4 保存有界步骤并读取 v1–v3；PNG/JPEG/WebP 导出仍为完整画布，ORA 仍使用既有8位像素编码。

M 为矩形，Shift+M 切换椭圆；拖动时 Shift 添加、Alt/Option 减去、Shift+Alt/Option 相交，松手提交一次。Esc 取消当前拖动；Ctrl/Command+A 全选、D 取消、Shift+I 反选。选择菜单及浮动工具条均可用。静态黑白虚线随缩放/平移更新，未使用持续全画布动画；无选区时 Loader 不创建 QQuickPaintedItem，笔刷通过 const 专用路径消除逐像素几何判断与额外乘法。

### 验证

完整 python tools/check.py 已通过（artifacts/selection-final-check.log）：171项 Rust、生成头漂移、四组 C11/C++20 静态/动态 ABI、30项 Qt 行为和12项两倍 DPI（含初始化/清理为32/14），六个 CTest 目标无失败。

新回归覆盖几何抗锯齿/布尔组合、百万画布不分配像素瓦片、64步骤限额与失败保护、无变化历史、磁盘历史回环/截断、绘画/擦除/移动后坐标/蒙版、FFI非法参数/过期publication/FIFO/活动笔触拒绝不取消、ORA保存与坏选择拒绝、导出不裁剪、实际鼠标和数位笔选区、组合键、Esc、缩放、工具浮窗、保存回读和轮廓未启用时对象不存在。

Windows 原生截图 artifacts/selection-native.png 已目视检查透明棋盘、受限笔触和椭圆轮廓；最终按需创建版本原生测试也通过（artifacts/selection-final-native.txt），无 QML 警告。截图来自 Qt 实际程序。

### 性能调查

完整测试与编译之外按顺序运行600点绘画，DPR1.5、输出1054×703。初次累计进程 CPU453.125ms，重复500ms；画面p95为17–18ms。独立检出并构建上一个提交96eb256，在同环境重测 CPU265.625ms，确认需要优化。Qt线程观察显示增加主要位于界面/场景图线程，Rust绘画/合成没有相应增加。

改为轮廓按需创建并保留笔刷专用快路径后：artifacts/selection-lazy-performance.json 中 CPU265.625ms、墙钟6355.5ms、301次更新、p50 16ms/p95 17ms、GUI tick p95 9ms、追赶16ms，无错误。同环境旧版本为 CPU265.625ms、p95 17ms。进程 CPU包含启动/关闭和所有线程；结果是本机固定无选区工作负载，不承诺逐笔<8ms或所有选区复杂度相同。已移除性能对照临时工作树，基准报告保留在主工作区 artifacts。

### 命令与边界

构建：cmake --build build/qt --config Release。运行：build/qt/bin/Release/drawverse.exe。完整测试：python tools/check.py。性能：python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/selection-performance.json。

选择步骤最多64；替换清空旧步骤，超限报错并保留旧状态。自由套索、羽化、魔棒、选择变换后续实施；边界为静态虚线。Windows本机及合成数位笔输入已验收，macOS/Linux和真实硬件仍待跨平台模块。Python插件最后，不创建虚假pytest。

### 2026-10-30：从图层透明度载入选区

交互方案保留全选/Ctrl+A的整画布语义，增加选择菜单“选取不透明像素”；Ctrl点击内容/蒙版缩略图替换像素选区，叠加Shift添加、Alt减去、两者相交，保持活动图层及图层多选。普通内容读取原图alpha（含隐式白底、偏移和裁剪），不受隐藏/锁定/自身显示属性或自身蒙版影响；组使用独立子树合成，蒙版使用白色可见覆盖1-alpha。保留8位半透明与孔洞。空层为启用的空选区，避免把空层误当作取消选区后允许全图编辑。

实现：核心逐行分页、实际内容边界收紧，完整不透明矩形保留几何表示，9000×9000隐式白底无需整图蒙版。其余沿现有16MiB蒙版/1MiB文本编码预算，不新增4096边长门槛；超预算或源读取失败原子拒绝。ABI1.92新增`paint_session_select_layer_alpha`和历史kind45，四种组合复用既有选区运算及一次历史，选区历史往返继续复用合成像素。原DTO、文档/state45及全选ABI不变，Qt最低ABI1.92。

实际定向证据：
- `build/layer-alpha-core-final.txt`：新增核心5项通过，覆盖半透明128/255、孔洞、隐藏/锁定/属性隔离、负偏移裁剪、空层/9000²隐式白底、四组合、蒙版191/255与组子树、超预算不改revision/历史、撤销重做。
- `build/layer-alpha-public-final.txt`：公开selection相关7项通过，含新FIFO/参数校验/未知ID失败原子性/历史/原全画布命令，以及原选区、剪贴和历史跳转回归。
- `build/layer-alpha-final-ui-d3d11.txt`与`build/layer-alpha-final-ui-software.txt`：各5功能（加初始化/清理共7）通过。真实PNG菜单选区精确alpha字节8000ff、孔洞和边界、ORA保存重开、全选与撤销；真实缩略图鼠标四组合、不改变编辑目标/多选、Ctrl+Shift点击蒙版不误切显隐、普通点击保留；原蒙版链接/魔棒及68份打包QML源与字节码配对通过。
- `build/layer-alpha-clippy-final.txt`严格Clippy，fmt、生成头检查、`build/layer-alpha-abi.txt`四项C/C++静态/共享ABI通过；`build/layer-alpha-build.log`最终Release库/工作流测试与应用对象构建通过。
- 标准EXE由既有PID28584运行，保留进程与原文件。`build/layer-alpha-review-link.log`独立`build/bin/LayerAlphaReview/drawverse.exe`链接当前静态核心；`artifacts/layer-alpha-smoke`实际D3D11冒烟退出0，qt.log为空，生成preview.png。

失败记录保留：初次9000²夹具误把Document::new透明背景视作隐式白底，改为显式white初始化后原断言通过，摘要`build/layer-alpha-initial-fixture.txt`；公开测试初次把last_error当作每次成功自动清除，原错误记录`build/layer-alpha-public-initial.txt`，按协议检查保留错误sequence及新revision后通过，未改变生产错误语义。初次QML编译访问拒绝日志`build/layer-alpha-build-initial.log`保留，同期另有Qt构建，不作统一归因，最终重建通过。同一工作区另有菜单整理/右键选择菜单等未提交修改；本模块提交仅包含自身改动，测试/运行包使用当时完整工作区。未跑总check、实体键鼠或大图性能对比，不以定向通过代表全量。


## <a id="transform-resident-preview-validation"></a>自由变换常驻纹理预览验收

### 2026-10-20：无关组和蒙版的共享常驻源

- 原判据整栈禁用组/蒙版，现按真实根层边界检查；下方完整复杂栈、上方 Normal/穿透组及蒙版保留为静态资产。目标自身蒙版、组内目标、多目标、选区和上方剪贴/特殊混合仍回退，未宣称全部复杂栈性能完成。
- Rust 新增 2 项：半透明嵌套组/图层蒙版/组蒙版三层合成与原图误差 <1e-6；变换八次 Warp 更新复用源与原瓦片、移动和液化同享快路径，最终整图逐行与 CPU 路径相等，历史/撤销/重做保持。
- 既有 deferred 4 项、layer_move 7 项通过；严格 paint-core Clippy 通过。
- `qt_transform_tests::transformResidentPreviewFollowsAndCompositesTransparentStack`：原平坦栈及新增上下组/蒙版两行，真实 D3D11 通过；覆盖 100 次更新、静态资产身份、半透明合成、最终确认和取消。
- 同两行与已修复快捷键回归在软件后端通过。Release 目标 drawverse/transform/selection/workflow 构建和生成头检查通过，输出 `build/qt/bin/Release`。
- ABI 1.71 不变。未做本项 4K 实体连续拖动性能测量、全量、跨平台或实体设备验证，不将结构复用测试当作 UI 延迟数据。

2026-10-19，Windows 11 / Qt 6.8.3 / RTX 4060 Laptop GPU，分支 `feat/wgpu-support`，ABI 1.64。设计与调用见[设计](../tools/transform-resident-preview-design.md)，加速职责见[GPU总入口](../platform/gpu-acceleration-design.md)。

后续强折叠一致性修复替换了本文初版的Warp Newton定位路径，见[折叠回归](tools.md#transform-fold-consistency-validation)。本文基准保留为初版历史记录。

### 实现与参考

比较本地 PhotoCraft `d95fdf3181c01ad41e95456091a394b105a9afb2` 的 `crates/ui-egui/src/transform_tool.rs`、`transform_tex.rs`、`warp_preview.rs` 与最终取样路径。采用不可变原图、CPU前向有界细分、GPU常驻纹理显示、确认独立物化的架构；保留DrawVerse的4×4插值Catmull节点和既有最终Newton逆向取样，没有移植Bezier控制语义或最终三角栅格算法。

兼容无选区、单一Normal栅格或置入图片、平坦普通混合栈。拖动仅更改几何并发布至多145×145顶点，Qt使用常驻原图和上下层在有界视口合成；确认才执行原全精度取样器。控制点由CPU计算，Qt RHI负责显示，wgpu计算偏好不控制这一显示路径。旧ABI开始入口保持像素预览；新增入口/显式启用供支持常驻显示的客户端使用。

### 最小回归

- `cargo test -p paint-core --locked --lib deferred_transform`：3项通过。验证拖动不替换原始瓦片/源身份、控制点实际映射、局部撤销重做、完成与旧路径逐像素一致、永久历史；取消画布外变换、置入原始模型与自动会话接入、选区回退；超16Mi目标预算物化失败保留会话、原像素和历史。日志 `artifacts/transform-core-new.txt`。
- `cargo test -p paint-core --locked --test transform`：6项通过，覆盖组/多选、选区、取样、置入模型与保存/历史。日志 `artifacts/transform-core-regression.txt`。
- `cargo test -p paint-ffi --locked --test async_session transform`：2项通过。新增用例覆盖1000次绝对几何更新与最终最新位置、静态源身份、旧revision网格拒绝、容量不足不写入、局部checkpoint/完成单历史、真实像素与撤销、旧入口加显式启用。日志 `artifacts/transform-api-final.txt`。
- Actor最小4项、液化常驻包1项、移动常驻包1项通过。日志 `artifacts/transform-{actor,liquify,move}-regression.txt`。以上Rust正确性测试为debug配置，性能另用Release。
- `cargo clippy -p paint-core -p paint-ffi --lib --locked -- -D warnings --emit=metadata`、格式、cbindgen生成头检查通过。metadata参数沿用本机Rust链接诊断规避方式，不改工具链。日志 `artifacts/transform-{clippy,fmt,header-check}.txt`。
- C/C++静态/动态四ABI检查通过，日志 `artifacts/transform-abi-final.txt`。

Qt Release最小用例：

- 新 `qt_transform_tests::transformResidentPreviewFollowsAndCompositesTransparentStack` 在Windows真实D3D11和软件场景图各通过1项功能测试。96×96三层半透明图实际抓取窗口，检查100次绝对更新后红色内容实时移动、旧位置/外侧显示正确上下层、源资产身份保持、局部撤销、Warp改变画面、确认帧接管、永久撤销与取消。日志 `artifacts/transform-qt-focused-{hardware,software}.txt`。
- 新测试在注册的offscreen/software CTest配置通过，日志 `artifacts/transform-ctest.txt`。
- 真实D3D11既有3项通过：`placedImageFreeTransformRasterizeAndShortcuts`、`liquifyResidentMeshRendersAndCommitsWithoutCpuFrames`、`layerMoveFollowsBeforeReleaseAndCancelsWithSingleHistory`。日志 `artifacts/transform-qt-hardware-final.txt`。
- Windows软件既有3项通过：置入/变换/栅格化、移动、液化画布外起笔。日志 `artifacts/transform-qt-software-final.txt`。

测试取帧曾遇到两项夹具问题：`canvas.grabToImage()`只捕获源项目，遗漏Qt layer.effect的最终合成，改为抓取真实窗口；软件窗口图像的devicePixelRatio元数据与实际尺寸不一致，裁剪按图像宽/窗口逻辑宽计算比例。原始帧与实际窗口均用于核对，修正后两后端通过；没有为通过测试修改产品颜色或软件渲染行为。自动化包含取帧与轮询，不能用整项测试时间推断输入到显示延迟。

### 固定性能

Release示例 `cargo run -p paint-core --release --locked --example transform_performance -- <size> <pixel|mesh> <warp|affine>`。同机白色正方形原图，六次绝对更新，Warp额外移动节点5/10，三遍取中位数。包含CPU更新和发布几何生成，不含初次源/代理准备、Actor/Qt调度、GPU显示、最终物化或历史。

| 场景 | 原逐像素路径 | 新CPU几何路径 | 顶点数 |
| --- | ---: | ---: | ---: |
| 512×512 Warp，六输入 | 1189.722ms | 1.832ms | 7744 |
| 512×512 仿射平移，六输入 | 449.099ms | 0.352ms | 7744 |
| 2000×2000 Warp，六输入 | 未测 | 5.708ms | 21025 |
| 2000×2000 仿射平移，六输入 | 未测 | 1.212ms | 21025 |

日志 `artifacts/transform-pixel-before.txt`、`transform-mesh-after.txt`、`transform-affine-before.txt`、`transform-affine-after.txt`。后两份早期调用的第三参数写作 `projective`，示例将所有非warp值解析为普通四边形路径，实际几何是仿射平移，不能据此声称透视基准。数据仅说明固定路径移除了交互逐像素计算，不代表端到端帧率、任意复杂图片或实体连续拖动已通过。

### 构建与限制

完整Windows Release构建通过，产物 `build/verify-ui/bin/Release-wgpu-transform/drawverse.exe`；同目录包含最新 `paint_ffi.dll`。没有终止用户运行中的旧程序。构建日志 `artifacts/transform-ui-build.txt`。

- 有选区、组/多层目标、蒙版/剪贴/特殊混合及软件场景图继续走原逐像素预览，本轮未解决这些场景的交互成本。
- 原图代理最长边2048、视口纹理每轴上限2048，预览RGBA8/有界三角细分；极端放大、透视和自交折叠与最终精确逆向取样可能存在差异。完成使用完整源与原六种取样，不以预览像素烘焙。
- 初次代理准备、最终确认仍需后台计算；未移植PhotoCraft完整GPU合成器或mip缓存，不声称PS/PhotoCraft逐像素等价。
- C盘空间不足默认暂存余量，测试子进程TEMP/TMP定向D盘 `artifacts/resident-test-temp`，未改变全局配置或清理用户文件。
- 未运行全量 `tools/check.py`、跨平台、实体鼠标/平板持续手感或长时间GPU占用验证。


### 完整链接子树变换预览（2026-10-20）

- 捕获用户选择的根ID及原始图层/蒙版，复用移动的完整子树分割；带链接自身蒙版的根层、完整Normal/独立穿透根组和连续根多选可常驻。普通置入仍保留原始模型。直接单层入口没有捕获蒙版、固定蒙版、组内单层、非连续多选、复合置入与外部混合依赖保留回退。
- 核心新2项通过：三类目标×普通/Warp，初始分割真实合成、不同offset的世界坐标UV、8次更新静态源与原始瓦片身份、局部undo/redo、最终像素与CPU基线逐像素一致、单历史和取消；CPU已更新后才启用仍使用原始蒙版/图层，低预算提交失败保留源与会话并可取消，固定蒙版/组内/非连续/不完整目标拒绝。
- 变换预览整组8项、共享移动2项、绝对蒙版变换1项、无关组共享工具1项及长任务像素/低预算事务1项通过；原生 deferred_transform_packets_and_latest_geometry_commit 1项通过。
- 真实D3D11和软件Qt各5行通过：原平坦/无关子树，以及链接所有者蒙版、完整带蒙版组、连续多选。100次合并输入，确认前显示新位置、旧位置恢复背景；真实Warp变化、sourceId/image cacheKey保持、局部撤销、确认后撤销、取消与无QML警告。D3D11行显式要求窗口gpuDisplay为真。
- 同机Release固定白色组（图层蒙版+组蒙版）、Warp六输入×3次：512px CPU中位540.091ms→mesh2.035ms（7744顶点）；2000px CPU8625.200ms→mesh5.633ms（21025顶点）。2000px begin约9.242/10.078ms，只含核心会话捕获；不含实际代理纹理生成/上传、窗口显示或最终确认，不代表实体连续手感。
- ABI1.74、state44/VBR不变，生成头/格式、严格Clippy、四ABI消费者和Release构建通过，产物 `build/qt/bin/Release`。没有新GPU计算，CPU几何/Qt GPU显示职责保持。

复合预览先合成蒙版/层，再对2048代理采样；最终分别重采样原始层/蒙版，半透明边缘、局部Warp细分和极端放大仍允许近似差异。首次资产构建、选区、组内单层、固定蒙版和非连续目标继续待优化，未跑全量/跨平台/实体4K持续时延。

### 2026-10-21：控制框不合并附带蒙版

核心新增attached_masks_never_define_transform_handles通过：普通/常驻、根层/组、链接/固定共8组合，全遮挡且范围更大的蒙版不改变原内容控制点；取消保留像素/历史，显式蒙版独立编辑仍用自身范围。共享变换预览整组9、公开transform7、原生deferred_transform_packets_and_latest_geometry_commit1通过。

真实Qt客户端新增attachedMaskDoesNotChangeTransformHandles在软件与D3D11各通过：开启/取消原图变换，添加大白色遮挡蒙版后再次开启，16个控制点相同且无错误。四ABI依次、严格Clippy、格式与Release通过。原运行EXE锁定，新程序为build/qt/bin/Release/drawverse-next.exe；ABI1.74保持。未跑全量/跨平台/实体持续手感。

### 2026-10-21：4K 局部选区常驻变换（T1）

进入普通Normal根层的选区变换时，一次分割原始选中像素与静态余像素；原位另用原图合成资产，避免羽化/alpha边界出现切缝。原始图层瓦片和选区留在会话，拖动只发布CPU网格，Qt GPU显示，确认才按原六种取样生成最终像素与选区。软件保持逐像素路径。图层属性opacity/fill低于1、自身蒙版、组内、多目标、特殊混合继续回退，像素本身半透明及羽化已支持。

- `cargo test -p paint-core --lib transform::preview::tests`：12项通过。新增3项覆盖透明/不透明、偏移、羽化、普通/Warp、全部六种最终取样与CPU逐像素等价；原始瓦片/移动源/原位源身份、局部undo/redo、延迟启用、取消/永久历史；受限捕获回退与真实暂存失败的新会话回滚。
- `cargo test -p paint-core --test transform`：7项通过。旧折叠用例的“选区必须回退”断言已过时，改为同时验证CPU实时路径和常驻确认路径；两者保留折叠像素alpha/目标选区覆盖相同、永久undo恢复原像素与选区的断言。
- `cargo test -p paint-ffi --test async_session deferred_transform_packets`：2项通过，含选区身份切换、1000次绝对更新、陈旧包/容量不足拒绝、最新几何确认、局部历史/取消及真实像素。
- 新Qt `selected4kTransformKeepsResidentTexturesAndRestoresHistory` 普通/Warp两行，在软件与真实D3D11各通过。4096×2160透明目标层上，羽化多边形只移动红色半透明笔触，外部蓝色笔触不变；确认前实际窗口显示移动结果/原位置空洞，连续12次更新保留sourceId和三张图像cacheKey，硬件不生成CPU帧；确认/撤销/重做/取消及选区恢复通过，无QML警告。
- 共用Qt普通栈/无关子树/链接蒙版/完整组/连续多选5行、折叠1、取消关闭状态1、蒙版不改控制框1，加新4K两行，共软件/D3D11各10行通过（含初始化清理显示12 passed）。日志 `artifacts/selected-transform-shared-{software,d3d11}.txt`。修复截图夹具后D3D11 Warp独立连续复跑3次通过，日志 `selected-transform-final-warp-{1,2,3}.txt`。

首次硬件测试捕获了截图夹具访问异常，调试栈位于 `QQuickItemGrabResult::render`：新夹具轮询图像非空，尚未收到ready就释放截图对象。改为等待Qt的ready信号后读取，未改生产渲染或压低颜色断言。另一次夹具误把文档历史深度与会话局部深度比较，现分别记录；保留确认只增一条文档历史。没有把两次失败作为产品已通过的证据。

同机Release固定4096×2160隐式白底、约256px多边形套索、强Warp六次输入×3遍：

| 范围 | 原CPU像素预览 | 常驻几何预览 |
| --- | ---: | ---: |
| 核心begin（不含Qt资产） | 17.278ms | 24.054ms |
| 六次更新+网格发布中位数 | 334.561ms | 1.556ms |
| 最终commit | 0.319ms | 61.887ms |
| 最终像素摘要 | `42e02ac6a1396125` | `42e02ac6a1396125` |

示例 `cargo run -p paint-core --release --example transform_performance -- 4096 <pixel|mesh> warp selection`，日志 `artifacts/selection-transform-{cpu,resident}.txt`。旧路径已在更新时物化，所以commit较短；新路径把取样留到确认。两者最终19瓦片、摘要相同。计时不含Actor/Qt调度、代理生成/上传、GPU显示或实体输入，不能当端到端时延。

四ABI消费者顺序通过，生成头检查、格式、core/ffi全目标严格Clippy与Windows Release通过；ABI1.75、state45/VBR保持。用户正在运行旧drawverse.exe，未终止该进程，新程序为 `build/qt/bin/Release/drawverse-next.exe`。两套首次资产仍各可能构建/上传；2048代理与有限网格为预览近似，最终不采样代理。未跑全量check、跨平台、实体连续拖动及GPU持续占用。

### 2026-10-21：组内目标与移动共享常驻源（T2 第一项）

移动的私有祖先消去抽为 `resident_hierarchy_source(ids, originals)`，变换传不可变会话原层，移动传空覆盖。仅显示快照提升祖先直属子树；覆盖原层后保留提升过的parent，真实层结构不变。支持可消去的Normal/PassThrough多级组内完整普通目标及其链接蒙版；祖先需可见、opacity/fill均1、无蒙版/剪贴，Normal祖先子树无特殊混合/剪贴。选区、固定/祖先蒙版、非连续目标及背景依赖继续回退，T2不标全部完成。

- 核心 `transform::preview::tests` 整组13项通过。复合用例扩为5种目标×普通/Warp，新增两级Normal/PassThrough祖先、静态兄弟、半透明目标、带offset灰度蒙版；初始分割合成、8次更新source/瓦片/真实parent及属性保持、局部历史、确认与原CPU逐像素等价、单历史/永久undo/redo/取消。新增延迟启用用例逐像素核对会话原始源，低预算确认失败保留会话/源/历史，取消恢复；8种不可消去祖先/固定蒙版条件拒绝常驻。
- 公开变换7、移动复合3及液化共用预览3通过；`async_session deferred_transform_packets` 原生3通过，新增两级组内目标覆盖1000次更新、包身份/陈旧包/容量拒绝、最新几何确认及显式启用/取消。core/ffi全目标严格Clippy及格式通过。
- Qt `transformResidentPreviewFollowsAndCompositesTransparentStack` 软件/D3D11各7行通过（新增Normal/PassThrough组内两行），窗口实际像素核对目标100次更新后已移动、静态兄弟保持、source/image cacheKey复用、局部撤销/Warp变化、确认/永久历史/取消，无QML警告。日志 `artifacts/nested-transform-d3d11.txt`、`nested-transform-shared-software.txt`。
- 共用移动7行（含组内两种和固定/祖先蒙版回退）及4K选区变换2行，在软件/D3D11通过；硬件折叠与蒙版控制框通过。硬件快捷键焦点在混合批次等待窗口激活失败（尚未进入编辑步骤），独立启动同一用例通过，未改产品或删断言；日志 `nested-transform-shared-d3d11.txt`、`nested-transform-focus-d3d11.txt`，不能将原混合批次写为零失败。

Release固定2000×2000白色内容、全幅0.6灰度链接蒙版、两级Normal祖先，强Warp六次输入×3遍：

| 范围 | 原CPU像素预览 | 常驻几何预览 |
| --- | ---: | ---: |
| 核心begin（不含Qt资产） | 20.202ms | 22.309ms |
| 六次更新+网格发布中位数 | 18335.863ms | 5.087ms |
| 最终commit | 355.272ms | 3231.376ms |
| 最终合成像素摘要 | `6a20870d922fcdcb` | `6a20870d922fcdcb` |

`cargo run -p paint-core --release --example transform_performance -- 2000 <pixel|mesh> warp nested-normal`；日志 `artifacts/nested-transform-{cpu,resident}.txt`。新路径21025顶点，原完整图层/蒙版取样转到确认。数字不含Actor/Qt调度、初次代理生成/上传、GPU显示和实体输入；不承诺8K/16K或持续时延，最终3.2秒仍是后台完整提交工作。

最终Windows Release及Qt/四ABI目标构建通过，生成头一致，四ABI消费者顺序通过；新二进制两条组内用例D3D11再次通过，日志 `nested-transform-final-d3d11.txt`。原EXE已无占用，标准产物更新为 `build/qt/bin/Release/drawverse.exe`，构建日志 `nested-transform-release-build.txt`。ABI1.75、state45/VBR不变，无新增wgpu算子。未跑全量check、跨平台、实体持续手感/占用，首次资产、固定/祖先蒙版与非连续目标仍待。


### 组内局部选区常驻预览（2026-10-21）

移动、完整变换与选区分割共用私有祖先上下文，移动/剩余/初始源保持该上下文 parent，真实组织不改。核心预览14项通过，其中两种祖先×六种最终插值×affine/Warp及alpha/羽化/offset确认与CPU完全相同，覆盖原始瓦片身份、局部/永久历史、延迟启用、取消和不安全祖先回退。公开变换7、共享复合移动3、液化预览3、严格Clippy与格式/生成头通过。

真实Qt 4096×2160局部套索：原affine/Warp及新增两级Normal affine/Warp、两级PassThrough Warp，共软件/D3D11各5行通过。确认前检查移动红色区域、静止蓝色余像素和背景，硬件连续更新保持sourceId/三图cacheKey/CPU帧修订，确认/撤销/重做恢复选区和像素。日志 artifacts/selection-nested-{software,d3d11}.txt。

Release固定4096×2160约256px套索、两级Normal祖先：六次Warp中位345.593→1.528ms，begin13.625→20.864ms，commit0.283→59.841ms，最终摘要两者42e02ac6a1396125。入口 transform_performance 4096 cpu/mesh warp selection-nested-normal；日志 artifacts/selection-nested-{cpu,mesh}-perf.txt。此计时仅核心与网格发布，不含Actor、首次代理/上传或窗口显示，确认原采样转为后台一次执行。

完整Release及四ABI构建和四消费者顺序通过，标准build/qt/bin/Release/drawverse.exe更新。固定/祖先蒙版、图层低opacity/fill、非连续及背景相关混合继续CPU回退；未跑全量/跨平台/实体持续时延。

### 2026-10-21 编辑结束快捷键恢复

用户报告结束液化/变换仍需点击画布。新增editingCompletionRestoresShortcuts在实际选项控件持有焦点、另一原生窗口激活时结束会话，旧代码transform-cancel-main稳定失败于宿主未激活。修复保留待恢复标记，等busy/窗口/可见状态满足后完成焦点恢复。

最终用例实际修改变换几何或液化像素后，通过选项确定/取消，主窗口/浮动文档共8行；结束后不调用focus辅助、不点击画布，直接E/B/M均成功。软件及D3D11各8行与欢迎页文档生命周期1行通过，零QML警告。日志artifacts/edit-focus-before.txt及edit-focus-final-{software,d3d11}.txt。完整标准Release构建通过，build/bin/Release/drawverse.exe更新；ABI1.75/state45保持。本项不宣称其他性能问题已完成。

### 2026-10-21 首拖CPU代理准备提前至进入工具

新增Actor回归确认：带羽化套索的BEGIN完成前，真实拖动sourceId的资产已缓存，和初始精确图sourceId不同；首次UPDATE直接返回同一Arc字节身份，三次初始/变形往返均复用两套，CANCEL清空。该回归1项、核心变换预览14项、paint-core/paint-ffi所有目标严格Clippy及fmt通过。

实际4K Qt套索affine/Warp及两级Normal/PassThrough五行、原工具完成快捷键一行，软件/D3D11各6行通过，含静止余像素、纹理身份、取消及文档历史。完整标准Release/生成头、四ABI通过，输出build/bin/Release/drawverse.exe。日志artifacts/transform-preparation-{actor,core,clippy,software,d3d11,abi,build}.txt。

没有将缓存命中或核心计时称为首拖端到端延迟；Qt显卡纹理首上传、复杂CPU回退及实体持续性能仍需验收。ABI1.75/state45保持。

### 2026-10-21 进入工具预读取及上传两套纹理

ABI1.78新增kind3静态包，提供与当前源同会话的备用sourceId和三图；Actor仍在BEGIN前准备CPU源。Qt后台一次解码两套QImage，源切换仅交换共享资产。ResidentPreviewTextures以窗口/sourceId共享主网格及上下层纹理，注册表仅弱引用，节点最多保留两套；主材质首次更新将备用纹理一起提交RHI批次。上下层改为会话Loader，退出不遗留隐藏节点强引用。

- 原生三项（普通、选区、组内）及Actor一项通过。新增kind3容量探测/不足不改缓冲区、过期generation、无备用NOT_FOUND、初始备用sourceId与实际首拖ID/字节相同。
- 实际D3D11 4K套索五行（affine/Warp、两级Normal/PassThrough）：拖动前两套各提交一次上传；首拖、两轮返回原位再拖动、12次持续更新后仍各一次，移动QImage cacheKey及共享计数身份与预读源相同。画面红色移动/蓝色静止、羽化原位显示、确认/取消/永久历史保持正确。该计数是上传批次，不是GPU时间测量或端到端零延迟承诺。
- 软件4K选区五行、复合移动七行、选区液化两行均通过；D3D11完整复合变换七行、移动七行及选区液化两行通过。编辑结束主/浮窗×确定/取消八行及欢迎关闭生命周期一行在软件/D3D11各通过，零QML警告。
- 四ABI、core/ffi全目标严格Clippy、fmt/生成头、完整标准Release通过。新程序build/bin/Release/drawverse.exe；state45/behavior37/VBR1.0保持。

日志artifacts/transform-gpu-preparation-{native,actor,d3d11,final-d3d11,software,shared-d3d11,workflow-software,workflow-d3d11,abi,clippy,fmt,header-check,check-build}.txt。两套三图GPU像素最坏约96MiB，另有现有视口目标；仅活动会话有强引用，跨窗口分别创建。上传在进入后的首个真实帧提交，极早输入仍可能与其重叠；未测驱动物理冷启动、实体首拖端到端、全量、跨平台或16K整图。


### 2026-10-22 空蒙版及零不透明度蒙版共用预览

仅允许全域恒等覆盖：空蒙版（无置入/隐式底色/瓦片）或opacity=0。共享判断用于自身、固定蒙版及可消去Normal/PassThrough祖先；私有三图移除这些蒙版，真实层级、内容、链接和最终采样不变。有实际覆盖的隐藏或fill=0蒙版仍回退。

核心新增三项通过，涵盖72组合（自身/两类祖先×空/opacity=0×链接/固定×选区/无选区×变换/移动/液化），逐瓦片像素/属性/结构、确认/撤销/重做与原CPU路径完全相同；取消保持原文档。三张显示快照独立层级验证及读取，初始和拖动后均通过。旧安全拒绝样本改成实际alpha遮挡，而非用空蒙版代表复杂蒙版。共享液化预览7、变换14、移动10项通过；公开变换7/液化11、原生变换3/移动1/液化1通过。

软件与D3D11各24行实际窗口工作流通过（测试总数各26含初始化/结束）：新增九行覆盖三工具各三类蒙版；4K套索Warp两套纹理进入时各上传一次，12次更新及两轮原位往返均保持源ID、图像身份与上传次数；静止余像素、确认/取消/历史保持。实际遮挡固定/祖先蒙版4K两行仍回退并正确显示/结束。液化三新增行保留所选外像素且确认/取消/会话与文档历史通过。

首次D3D11验证发现单层分割把空蒙版留在没有owner的背景快照，导致postorder parent错误；已修复为在私有快照过滤恒等覆盖，并补齐核心三图校验/读取。初次失败日志保留为artifacts/identity-mask-d3d11.txt；修复后的最终两后端日志均全部通过。没有删除安全断言或屏蔽错误。

单次1024px核心合成工作负载，旧像素路径六次Warp更新合计2422.884ms；新路径只更新CPU几何，完整颜色计算移到确认351.249ms，最终所有瓦片逐像素一致。此数字不含Actor代理图合成、Qt纹理上传、GPU呈现、事件调度或冷盘，不作为用户端拖动延迟；没有声称实际遮挡蒙版全部可常驻。

core/render/ffi全目标严格Clippy、fmt、生成头检查与四ABI消费者通过；完整Release构建部署成功，build/bin/Release/drawverse.exe与paint_ffi.dll更新。ABI1.79/state45/behavior37/VBR1.0不变，无新wgpu算子、协议或预算。

最终日志：artifacts/identity-mask-final-{liquify,transform,move,public-transform,public-liquify,native-transform,native-move,native-liquify,software,d3d11,clippy,fmt,header,abi,workload}.txt；构建artifacts/identity-mask-build-final.txt。手工计时测试identity_mask_transform_preview_workload默认忽略，需--release --lib --ignored显式运行。其余真实遮挡固定/祖先蒙版、半透明祖先、非连续目标、首次资产、冷盘与实体持续性能仍分别按T2/M1/L1/P1/H1跟踪。


### 2026-10-22 复杂变换CPU采样瓦片寻址

SourceSampler保留原64个私有像素副本和FIFO语义，将缓存值改为稳定槽索引，连续邻近采样直接访问上个槽；缺失瓦片只记坐标，仍逐点计算隐式底色。源瓦片加载/选区覆盖成功后才替换旧槽，不长期pin源页，不改变插值权重、求和顺序或选区算法。用于所有六种插值、复杂栈预览、延迟预览的最终确认及原位图变换路径；图层移动和液化算法本身未改。

新增三项通过：独立逐点像素参考覆盖负坐标/80瓦片正反往返淘汰、隐式白底同瓦片两条边界和带偏移羽化选区；源读取失败重复返回错误且保留已缓存样本，修复源后可重试；单瓦片PagePool驻留读取80页后仍可回收、不保留页pin。变换相关核心24项/公开7/原生4通过，含六插值、折叠Warp、蒙版与历史失败回滚；三个手工计时用例默认忽略，不计为普通通过。

同一1024px核心工作负载、每种两次更新，修改前后单次测量如下，四种最终全图显示结果摘要均相同：

| CPU回退样本 | 原耗时ms | 本轮ms | 减少 |
| --- | ---: | ---: | ---: |
| 固定自身蒙版 affine | 695.550 | 304.707 | 56.2% |
| 固定自身蒙版 Warp | 752.794 | 342.956 | 54.4% |
| 选区及祖先蒙版 affine | 257.874 | 150.286 | 41.7% |
| 选区及祖先蒙版 Warp | 273.087 | 167.262 | 38.8% |

上述只计update_transform，未计进入工具/Qt上传/显示/事件调度/冷盘，不是端到端延迟或统计中位数，也没有承诺复杂变换已经足够跟手。运行：core目录cargo test -p paint-core --lib --release --locked complex_mask_sampling_workload -- --ignored --nocapture。基线/新日志为artifacts/transform-sampling-{before,after}.txt。

实际软件/D3D11各22行工作流通过（各24总数含初始化/结束）：4K套索10行含新增有效固定自身蒙版及祖先蒙版回退，支持栈常驻纹理及预上传复用不变；复合栈7行、折叠Warp一行含两档透明度、整图/工具翻转历史四行。静止余像素、确认/取消和文档历史正确；GPU折叠显示保持已有近邻容差（两档分别302/117像素，均低于20736像素的2%），不称预览与最终完全一致。所有原断言保留，未屏蔽QML警告。

core/render/ffi全目标严格Clippy、fmt、生成头、四ABI消费者和完整Release构建部署通过。build/bin/Release/drawverse.exe与paint_ffi.dll更新，ABI1.79/state45/behavior37/VBR1.0保持，无新增GPU算子/缓存容量/任务上限。T2仍部分完成：有效固定/祖先蒙版继续CPU路径，后续需减少每输入颜色物化；首次资产/冷盘/实体手感另行验收。

日志：artifacts/transform-sampling-{core,transform,public,native,software,d3d11,clippy,fmt,header,abi,build}.txt。


### 2026-10-26 完成时旧画面闪回修复

共享客户端不再在关闭元数据时提前释放 resident，等待最终主视口帧后交接；若最终帧先到则立即交接。新增自由变换提交/取消以及移动对应两行，刻意禁用主视口，在最终概览帧和关闭元数据均已到达后断言预览仍在，恢复主视口后验证最终像素与历史。完整变换输入软件/D3D11各89项、实际 Ctrl 移动 UI 两后端各4项、完整Release/生成头/四ABI通过。标准 build/bin/Release/drawverse.exe 已更新，无ABI/state或最终取样变化。过程与日志见[移动验收](tools.md#2026-10-26-ctrl-拾取即时显示与结束闪烁修复)，未声称实体端到端性能验收。


### 2026-10-26 预热清理错误与静止空转

已复现用户截图 transform active，与液化Busy来自相同移动预热清理反馈循环。Qt清理幂等，核心将清缓存作为编辑期间允许的非文档操作；既有编辑互斥保持。D3D11静止400ms的31次清理/31次窗口呈现降为0/0，无实际错误；软件同样通过。按用户要求仅跑新增公开ABI一项、Qt两行各后端4项及四ABI/头/格式/Release构建，未跑全量或GPU利用率百分比。标准程序已更新，详见[共享验收记录](tools.md#2026-10-26-液化自由变换错误循环与静止重绘)。


### 2026-10-29：大图取消控制框立即退出

PaintCoreClient独立transformControlsVisible控制QML边框寿命，确认/取消成功入队立即隐藏，像素预览仍按原最终revision交接。关闭期间拒绝UPDATE/CHECKPOINT与重复结束，避免隐藏MouseArea的onCanceled提交旧点；元数据完成后恢复可开始状态，关闭失败仍活动时恢复控制。generation变化重置关闭标记。该控件只通过transformChanged通知，元数据最终更新active后再通知，避免属性读取顺序短暂复活。

新增4096×2160实际CanvasPane测试在不处理后台事件前断言QML边框已隐藏，检查旧UPDATE被拒绝、取消历史不增、再次进入边框可见。连同BEGIN旧点、非法中间态、空变换取消、Warp轮廓与折叠回归，软件/D3D11各8行通过（含init/cleanup），artifacts/cancel-direction-{software,d3d11}。GPU未确认关闭commit/cancel及原取消/快释放6行通过cancel-direction-gpu。此测试为白底大图与控制可见性，不冒充用户实体截图或任意尺寸验收。

Release构建/生成头检查通过，标准build/bin/Release更新；用户运行的TransformReview进程未关闭或替换。标准独立profile D3D11 --preview冒烟退出0并输出PNG，见cancel-direction-smoke；构建日志build/cancel-direction-runtime-build.log。ABI/state/文档不变，未跑总check。


## <a id="image-adjustments-validation"></a>图像调整验收（2026-10-28）

### 当前修订：可拖动模态窗口与常驻 GPU 预览

- 窗口使用独立全局坐标拖动，ApplicationModal，标题栏单独透明且不接磁吸；紧凑布局。关闭按钮默认背景透明，hover 不透明 #e81123，离开恢复，真实鼠标验证。
- 独立 AdjustmentCurve 样式：网格、灰阶带、方形节点、真实源直方图；色阶直方图/三输入手柄/两输出手柄及数值框；HSL 彩色轨道/圆形手柄/数值及实际着色。
- 参考本地 PhotoCraft adjust_preview.rs，Qt/D3D11 在原目标层采样后、蒙版和混合前调整；固定原图和身份，中性 BEGIN 预备资源，持续更新复用纹理/页表/轴/缓冲/SRB，只更新 uniform 或变化的 LUT，生产预览无回读。确认才核心物化候选、单条历史，保持预览到最终主画布采用。
- ABI1.88 新增不可变 publication 原图 4×256 直方图（最多262144真实源样本，alpha/选区加权）；HSL parameters[3] 扩展着色0/1，旧布局保持。

| 本轮验证 | 结果 |
| --- | --- |
| 核心 adjustment | 4项通过，增加原图直方图/选区/着色/历史断言 |
| paint-ops / paint-gpu lib | 10 / 2项通过；GPU 8192个透明及半透明像素六组合对照，误差断言 <2e-5，独立已知颜色与着色断言 |
| Qt 软件 | 6功能行通过，另init/cleanup；真实标题拖动、手柄在释放前更新、关闭按钮hover透明/红色/恢复、模态、取消、单历史及撤销重做 |
| Qt 实际 D3D11 | 21功能行通过，另init/cleanup；原6界面行、12行（三调整×普通/组/剪贴/蒙版混合）、3行实际模态GPU拖动/选区CPU后备/注入设备失败后备 |
| 持续调参资源与像素 | 每个12行连续12个请求，revision/历史不变；零新增源瓦片上传、页表及参数缓冲重建，uniform复用计数增长；捕获预览与最终核心提交后GPU画面每通道差≤1；最终原图撤销/取消精确恢复 |
| 四ABI / 相关严格Clippy / fmt / 生成头 | 通过；新增直方图大小/旧publication拒绝及着色排队 |
| 原通用GPU合成定向回归 | 实际D3D11共95项通过（含init/cleanup）：documentPixels、根混合/固定蒙版、组边界、剪贴依赖、变换复用；56根/28组窗口RGBA32F捕获经Rust独立核心校验，最大误差分别1.1920929e-7 / 5.9604645e-8 |
| Release | 标准build/bin/Release已更新；实际D3D11应用--preview冒烟生成截图，无QML加载错误 |

最终记录：`artifacts/adjustment-v2-final-d3d11.txt`、`adjustment-v2-final-software.txt`、`adjustment-v2-abi.txt`；截图 `artifacts/adjustment-v2/`，构建 `adjustment-v2-resident-build.log`。原合成回归 `adjustment-v2-composition-final-d3d11.txt`，独立校验 `adjustment-v2-composition-reference.txt`，实际应用截图/日志 `adjustment-v2-app.png` / `adjustment-v2-app.txt`。

修订中失败保留：首次EXE被用户运行实例占用，用户保存关闭后链接成功；新增Rust代码初次语法错误（浮点字面量、重复pub）已修正；首轮GPU抓图未持续驱动帧导致超时，按既有observer协议修正；其后一次提交交接在锁内发出同步信号导致重入卡住，停止该测试进程并移出锁后复验通过。两轮完整矩阵原日志 `adjustment-v2-d3d11.txt` / `adjustment-v2-projection-d3d11.txt` 保留：Screen在白底上不可见的夹具改为Multiply，等待真实视口像素密度和CPU帧匹配；中性BEGIN提前准备会话资源后原持续复用断言保持并通过。未删失败断言或把原轮次写成全绿。原合成回归首次调用缺少必须的DRAWVERSE_G2_REPORT_DIR和DRAWVERSE_G4_FIXTURES，42通过/53失败，原日志 `adjustment-v2-composition-d3d11.txt` 保留；补齐现有夹具与新捕获目录后同组95项通过。

支持边界：有选区、CPU统一设置、软件/其他API、原通用GPU预算或能力不支持走原核心候选预览；设备失败亦恢复CPU。仍全分辨率后LOD，无PhotoCraft大图低分辨率代理或可见区域优化；无端到端性能、实体笔、跨物理屏幕或总check结论。设备故障为测试注入，非真实TDR。

### 首版记录（下述范围由上述修订更新，保留原结果）

设计见[曲线、色阶和HSL](../tools/image-adjustments-design.md)。本轮为实际功能接入，不代表全仓库验证或大图性能门槛通过。

### 实现与确认范围

- 曲线 RGB/红/绿/蓝、色阶五参数、HSL 三参数，菜单实际启用。
- ApplicationModal 无边框独立窗口，PanelWindow/Theme 浮窗样式；无 Workspace 磁吸/停靠接线；原 SpeedCurveEditor 复用。
- 每次预览从原始瓦片重算，选区/羽化/偏移正确；取消不修改历史，确认一条具名历史，撤销/重做恢复实际像素。
- 有界CPU/wgpu算子，统一 CPU/自动设备设置；CPU/GPU共同颜色语义。GPU每批回读候选，未实现纯GPU常驻调参预览，未测交互性能。
- ABI1.87 / 新历史42–44 / 新会话flag64；原DTO、文档及笔刷state保持。组/显式蒙版/置入图/全锁目标拒绝，菜单禁用这些目标；只处理活动栅格层。

### 定向验证

| 验证 | 结果 |
| --- | --- |
| paint-core adjustment | 3项通过：默认/取消/提交/撤销重做、原图来源与非法值、羽化/偏移/低驻留分页历史 |
| paint-ops lib | 10项通过，含独立红→绿、灰度、透明与半透明数值断言及原算子回归 |
| paint-gpu lib | 2项通过：实际GPU 8192像素四参数组合对照CPU（断言最大误差<2e-5），原设备失效信号回退 |
| Qt软件 | 三功能×CPU/auto共6行通过，另init/cleanup，总8；真实模态窗口、鼠标确定、激活后Escape、预览与撤销/重做画面逐像素恢复 |
| Qt D3D11 | 同6行通过，另init/cleanup，总8；断言实际窗口graphicsApi为Direct3D11；具名历史检查通过 |
| C11/C++20 × 静态/共享 | 4项通过；新增DTO大小65576/LUT偏移24、非法参数输出归零、排队BEGIN/UPDATE/CANCEL及活动flag检查 |
| 相关严格Clippy、fmt、生成头 | 通过 |
| Release与完整应用D3D11启动绘画冒烟 | 标准build/bin/Release已更新，--preview成功生成实际应用截图，无QML加载错误 |

Qt记录和截图在忽略目录 `artifacts/adjustment-*`；最终像素与具名历史轮为 `adjustment-final-software.txt`、`adjustment-final-d3d11.txt`，此前轮次日志保留。Release构建日志为 `adjustment-final-build.log`。不将init/cleanup计成功能行。

### 原失败与边界

1. 初始构建因终端未加载MSVC头文件路径失败；加载Developer PowerShell后继续。并行QML缓存编译两次报告访问拒绝，单任务构建后通过；不将原失败删除或归因于算法。
2. 首个低历史预算夹具使用128字节，构造时被现行文档预算契约拒绝；改用既有合法最小级别 `2*TILE_BYTES+256` 后原像素与撤销断言通过。
3. 首轮Qt三个功能在重新显示后立即发送Escape时失败，保留 `adjustment-software.txt`。补窗口显示内容焦点恢复，并在测试中等待实际窗口激活后发送真实按键；随后软件与D3D11通过。
4. 新代码的Clippy格式/测试模块位置断言曾失败，修正后严格定向检查通过。

没有运行总check、所有Qt功能矩阵、性能基准或实体笔/跨物理屏幕测试；旧失败保持。不宣称Photoshop/PhotoCraft完整功能或逐像素等价。取消等待当前计算批次完成，无用户批次内中断；无调整层、直方图、自动色阶、分色范围或智能对象支持。


### 2026-10-28 紧凑窗口及导航续接

窗口改为NonModal，标题与浮窗一致28px/9px并保留全应用UiScale；紧凑控件与Ctrl+M/L/U入口已接通。原ApplicationModal记录为历史行为。预算/采样与最终最小验证见 `docs/platform/general-gpu-composition-design.md`、`docs/validations/platform.md#general-gpu-composition-validation` 末节。


## <a id="layer-move-preview-validation"></a>图层移动实时预览验收

### 2026-10-26：CPU计算最新位移、GPU直接显示

移动已有三纹理/四顶点常驻渲染，本轮去掉持续拖动显示对16ms提交和后台回包的依赖。核心确认BEGIN实际来源后，首个零位移包成为不可变基线，CPU按最新绝对输入更新四个UV；GPU复用同源纹理。后台仍验证并发布实际偏移、revision、最终单条历史。旧回包重用最新显示位移，不累加误差；场景图以独立presentationDelta失效，不伪造文档revision。取消立即显示零位移，快按快放不等待资源；无实际常驻来源则放行CPU回退。ABI1.80/state45/VBR保持。

新增 `residentMoveUsesLatestInputBeforeBackendRoundTrip`：同一调用栈、不运行事件循环，连续正/负/零/最终位移立即更新显示包，同时revision、提交sequence、source ID、图片cacheKey保持；真实窗口红点移动/原位清除、上传计数不增加、取消不增历史、快速释放采用最终位移、undo/redo目标像素检查通过。软件明确不产生常驻包。原组/链接蒙版/连续多选、复杂固定/祖先蒙版、4K未预热/预热首拖及共享变换/液化回归保持。

Windows 11 / Qt6.8.3 / MSVC Release验证：

| 验证 | 结果 | 本地日志 |
| --- | --- | --- |
| 完整Qt变换/输入套件，D3D11 | 84 passed，0 failed | `artifacts/move-direct-final-d3d11.txt` |
| 完整Qt变换/输入套件，software | 84 passed，0 failed | `artifacts/move-direct-final-software.txt` |
| 移动鼠标/平板、Ctrl拾取、位置锁专项，两后端分别运行 | 各5 passed（含初始化/清理），0 failed | `artifacts/move-direct-ui-rhi.txt`、`artifacts/move-direct-ui-software.txt` |
| D3D11，QT_SCALE_FACTOR=2（本机实际DPR3），即时显示/4K首拖/抓图关联反例 | 5 passed（含初始化/清理），0 failed | `artifacts/move-direct-final-dpi2.txt` |
| C11/C++20静态/共享ABI | 4/4 | `ctest --test-dir build -C Release -R '^abi_' --output-on-failure` |
| 完整Release构建、生成头一致检查 | 通过，应用部署到 `build/bin/Release/drawverse.exe` | `artifacts/move-direct-build-final.log` |

初次新增测试在种子笔触完成前记录历史基线，已改为等待该笔触单历史回执。初次软件完整套件为83通过/1失败，独立导出显示移动后白/红像素均正确、无意外输入，但所有抓图均缺ready记录：软件渲染先填充image，测试过早满足非空条件并断开排队ready信号。`PendingMoveEvidence::capture`现同时等待真实ready回执和非空图像，保持5秒界限与全部原有像素/身份条件。独立复验8次抓图均有ready，3次关联成功、0丢弃；证据在 `artifacts/move-direct-sw-ready-evidence`。随后完整软件84/84及高DPI硬件复验通过。没有放宽断言或修改产品等待。

未运行全量 `tools/check.py` 或跨平台测试；本轮未改Rust/ABI。构建仅有Qt SDK缺少translations/catalogs.json的既有部署警告。实体鼠标/数位板持续手感、首次冷页准备及复杂栈CPU回退的进一步GPU合成仍待；窗口抓图计时不作为端到端输入延迟或FPS结论。

### 2026-10-21：组内子层常驻

新增两个祖先级别的Normal/PassThrough组内单层（含自身链接蒙版）源切分；真实组与瓦片不改。核心移动10项通过，扩展的完整逐像素对照覆盖六种来源、多次位移、半透明/负坐标/不动的同组兄弟、取消与单历史/undo/redo。新增祖先opacity/fill/蒙版/特殊混合及隔离背景依赖五类回退验证。共享液化3项、变换8项、原生延迟包1项回归通过。

软件Qt五行与真实D3D11五行通过，新增Normal/PassThrough两级组内目标；硬件要求gpuDisplay为真，32次鼠标移动后松手前像素跟随、sourceId与纹理cacheKey不变、四顶点、最终单历史与undo均通过。四ABI顺序、严格Clippy、格式、生成头与完整Release通过，输出 `build/qt/bin/Release`，ABI1.74/state44不变。

祖先半透明、祖先蒙版、固定自身蒙版、非连续多目标及背景相关混合仍保留CPU回退；本项未将96px窗口功能验证当作4K实体持续时延测试。

2026-10-19，Windows 11 / Qt 6.8.3 / MSVC 2022，分支 `feat/wgpu-support`，ABI 1.63。

设计与代码入口见[移动设计](../tools/layer-move-preview-design.md)，GPU 范围见[加速规则](../platform/gpu-acceleration-design.md)。

### 核心与 ABI

- `cargo test -p paint-core --lib layer_move --locked`：3 项通过。绝对位移预览、单条历史、取消/撤销/重做、组/蒙版、位置锁、非法最终位移回滚、画布外真实红色像素往返、瓦片身份保持；置入图片保留原始模型并回退。
- `cargo test -p paint-core --lib deferred_drag --locked`：1 项通过。共享源切分调整后的液化原图/来源身份与最终像素回归。
- `cargo test -p paint-ffi --test async_session layer_move_resident --locked`：1 项通过。1000 次绝对更新、最终提交、容量不足不部分写、过期网格拒绝、同源资产复用、CPU 预览真实像素和取消。
- `cargo test -p paint-ffi --test async_session deferred_liquify_packets --locked`：1 项通过。保留 ABI 1.62 网格/资产协议。
- `cargo test -p paint-ffi --lib resident_preview_keeps_render_floor --locked`：1 项通过。移动/液化连续预览允许 CPU 帧完成，完成/取消提升渲染屏障。修复既有输入分页测试夹具缺少 `preview_assets` 初始化，未更改分页运行逻辑。
- 核心与 FFI lib Clippy `-D warnings` 通过；FFI 使用 `--emit=metadata` 避免当前 Rust/MSVC 链接工具问题。生成头严格检查通过；C11/C++20 静态/共享四 ABI 检查通过，含 64 位能力掩码和共享 DTO 布局。

### 界面与构建

- Windows / D3D11 RHI：`layerMoveFollowsBeforeReleaseAndCancelsWithSingleHistory`、`liquifyResidentMeshRendersAndCommitsWithoutCpuFrames`、`adaptiveCursorContrastsBothSidesAndTracksLiquifyPreview`、`cursorLegacyBrightnessIsIgnoredByAdaptiveDisplay` 四项功能通过，含初始化/清理共6 passed、0 failed。记录：`artifacts/gpu-move-qt-hardware-final.txt`。
- Windows / software：新移动用例、`moveToolMouseKeyboardAndPositionLock`、`firstLayerSearchClickAndCtrlCanvasPickMove`、轮廓旧亮度回归、`liquifyMouseAndPenCanStartOutsideClippedCanvas` 五项功能通过，含初始化/清理共7 passed、0 failed。记录：`artifacts/gpu-move-qt-software-final.txt`。
- 新移动用例在松手前验证真实画面移动，硬件确认四顶点常驻包、软件确认新像素帧；同时覆盖鼠标/合成平板、快速空白 Ctrl 拾取、最终位移、Esc、窗口停用和特殊混合的 CPU 回退。
- 早期软件用例发现全局 `QQuickWindow::graphicsApi()` 与实际软件场景图不一致：错误进入常驻路径后主像素帧停止更新，软件不能显示自定义材质。现改读窗口 `rendererInterface()->graphicsApi()`，`gpuDisplay` 在窗口绑定/场景图初始化通知 QML，液化和光标共用正确回退。最终通过的是原生 Windows 软件后端，未依赖 offscreen 绕过该问题。
- 完整 Windows Release 构建、Rust 格式检查与生成头字节检查通过。产物：`build/verify-ui/bin/Release-wgpu-move/drawverse.exe`，许可与 Qt 运行依赖同目录。

测试后端变量仅作用于各测试进程：硬件 `QT_QPA_PLATFORM=windows QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=d3d11`；软件 `QT_QPA_PLATFORM=windows QT_QUICK_BACKEND=software`。液化旧用例的72–73ms异步取帧包含50ms轮询，不用作移动延迟或FPS指标。

### 边界

常驻路径限普通兼容 Normal 栅格栈，静态纹理最长边2048，移动网格固定四个顶点；组/蒙版/裁剪/特殊混合/置入图片与软件路径保留 CPU 像素预览。首次静态资产构建仍有后台开销，不宣称任意大图零起始延迟，也不将此轮功能检查当作 FPS 或实体设备性能结论。

未运行全量 `tools/check.py`、跨平台和实体鼠标/平板持续手感验收；平板覆盖为合成 Qt 事件。测试进程 TEMP/TMP 使用仓库忽略的暂存目录，未改变全局设置。既有 Release 程序仍运行，未终止用户进程。


### 2026-10-20：完整子树与连续多目标常驻源

- 移动单独调用 resident_move_source，完整保留根组/链接蒙版与连续多选的后序子树，统一归一化非组节点的绝对坐标；原普通源也复用 partition_resident_source，液化/变换资格保持各自边界。组和蒙版不会每次位移重复合成，纹理首次生成后拖动仍只改四顶点。
- 新核心2项及既有移动7项通过：带负坐标和半透明的自身蒙版、Normal隔离组内Multiply+剪贴、带蒙版的PassThrough组、连续双目标的完整画布CPU像素对照；源/瓦片身份、取消/单历史/undo/redo保持。未链接蒙版、依赖背景透传、非连续目标、显式蒙版和上方剪贴回退；Dissolve依赖画布坐标随机数，也回退。原测试中两个“蒙版/多目标必须回退”断言随新资格更新。
- 共享液化预览3项、变换预览6项通过（含所有插值/选区/折叠/物化失败）；原生多目标API1项通过，校验复制ID数组和最终单历史。
- Windows D3D11真实窗口新增3行通过：自身链接蒙版、带蒙版组、连续多选。真实鼠标拖动32次、松手前像素跟随/原位清除、四顶点、相同sourceId与图片cacheKey、最终单历史及undo恢复。软件新增3行和共享变换2行通过；D3D11共享变换2行也通过。
- 四ABI顺序运行、严格Clippy、格式、生成头及Release应用/QtUI/工作流/变换/四ABI目标构建通过；ABI1.73/state44/VBR1.0保持。产物build/qt/bin/Release。
- 静态源最长边2048代理和首次源构建开销保持；组内单子层、固定蒙版、非连续多目标/复杂背景相关组合、置入源等仍回退。没有新增wgpu计算，也未将96px功能用例作为4K连续时延或实体设备手感验收；未跑全量/跨平台。


### 2026-10-22：撤销512px移动纹理并改为工具/目标切换预热

提交 `e5b8f19` 把移动的 `image/below/above` 三张常驻纹理共同限制到最长边512px，导致正常画布移动时用户可见画质下降。本轮撤销该策略：三图重新按当前视口物理像素密度稀疏采样，最高2048px；没有可见像素的切片仍编码1×1透明纹理。四顶点网格、同源缓存、最终原层坐标、取消与单条历史不变。CPU复杂回退的稀疏输出也取消512px上限，改用最高2048px的请求密度，避免保留另一个可见移动降质入口。

新增ABI1.80后台移动准备入口。切换移动工具或目标图层/多选集合时，文档actor只捕获不可变源，三图采样/编码在CPU池执行；结果绑定请求ID、document generation、revision和有界目标ID集合。Qt在空闲画布上预热同源纹理，但不在正式BEGIN前显示代理。首次按下若预排已就绪，拖动只改四顶点并复用已有上传；若尚未就绪，BEGIN不等待资源，保留现有完整分辨率帧并由同视口物理密度的稀疏完整帧路径更新，不进入512px移动纹理。预排完成后旧revision结果被拒绝。

4K完整填充、真实黑色链接蒙版与组内子层的原生资产对照通过：包中采样中心与完整文档合成颜色差≤1，空切片透明，原/显示密度尺寸符合物理密度及2048px上限，取消后历史保持。`prepared_layer_move_is_density_preserving_and_bound_to_target_revision` 还验证目标/request切换、BEGIN消费同一source ID，以及提交后的revision失效；ABI布局固定 `PaintMovePreparationInfo=56` 字节。

真实Windows Release用例 `prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame` 覆盖：先使用选择工具、切换移动后不额外点击画布；预排未完成时立即按下拖动；取消不增历史；随后等待预排及纹理上传，再次首拖时四顶点、同源cacheKey、空上层1×1、上传计数不增加；最终完整视口、单历史及undo。软件、D3D11和D3D11 2倍DPI均通过。

本轮窗口观察值如下，均包含Qt事件、轮询、抓图和首次呈现，不是单一输入处理或端到端实体延迟：

| 后端 | 预排未完成时按下到首次变化抓图 | 预排到纹理预热完成（含等待） | 预热后按下到首次变化抓图 | 最大GUI心跳间隔离散值 |
| --- | ---: | ---: | ---: | ---: |
| software | 378ms | 687ms | 318ms | 14ms |
| D3D11 | 358ms | 615ms | 161ms | 11ms |
| D3D11 2倍DPI | 647ms | 1108ms | 126ms | 11ms |

表内预热耗时是CI/窗口测试的累计等待，不是资源准备中位数；首次变化抓图时间也不是鼠标事件处理时间。预热后首拖的纹理上传计数保持不变，但画面轮询/抓图仍可能占主要部分。不得据此声称实体设备瞬时完成或冷盘已解决。

`e5b8f19` 的512px资产基准与“中间2048方案”不再作为最终质量策略，历史日志 `move-start-density-*` 仅保留作调查记录。最终验收以本轮 `move-prewarm-*` 日志为准。ABI1.80/state45/VBR保持，无新增GPU计算算子。

最终源码验证：`paint-core`移动核心10/10、`paint-render`交互4/4、`paint-ffi`库70通过+1手工忽略、移动/ABI相关`async_session` 63/63；完整`async_session`文件中另有outline与wet-dual两个VBR pressure behavior/capability用例在本次未触及的既有数据校验上单独失败，未混入本项通过计数。完整Qt变换套件软件与D3D11各69/69、D3D11 2倍DPI首拖通过；四套C11/C++20静态/共享ABI 4/4、严格Clippy、fmt与生成头一致检查通过。完整Release构建输出`build/bin/Release/drawverse.exe`、`paint_ffi.dll`及运行依赖，只有Qt SDK缺少translations/catalogs.json的既有部署警告。


### 2026-10-26 Ctrl 拾取即时显示与结束闪烁修复

根因：Qt 的 prepared 条件排除 pick，导致 PICK_DEFERRED 分支不可达，Ctrl 移动一直等待 CPU 像素。改为硬件可用时使用既有拾取延迟路径，核心先确认真实拾取目标；后台源就绪后，直接复用最近绝对位移的四顶点显示。普通 V 工具的预排策略保持。

另一根因是关闭元数据处理无条件清除 resident，而当时主视口仍是修改前帧。现在关闭元数据仅在主帧 revision 已达最终 revision 时释放；否则保留到主视口像素回调，将图像与预览在同次 frameChanged 中交接。自由变换与液化沿用该共享交接。概览不能清除预览，关闭后到达的旧 resident 包仍被拒绝。

新增 pickedMoveUsesLatestInputForActualTarget：当前活动层与拾取目标不同、无需事件循环的多次位移、source/image 复用、释放的最终像素/单历史、撤销及空拾取不移动原层。新增 residentCompletionWaitsForFinalPrimaryFrame 四行：移动/变换各提交与取消，通过公开 viewport 协议禁用主视口，等待关闭元数据及最终概览帧，验证预览始终保留；恢复主视口后验证最终像素、取消原图及历史。此五行在客户端层显式启用 resident 协议，不把软件渲染声称为 GPU。

正常 Windows 隐藏服务环境下，完整 qt_transform_tests 软件/D3D11 各89项通过（含初始化/结束）；真实鼠标 Ctrl 拾取、其他活动工具下移动、空拾取、释放/取消及历史两项 UI 回归在两后端各4项通过（含初始化/结束）。完整 Release、生成头及四项 C/C++ 静态/共享 ABI 检查通过。build/bin/Release/drawverse.exe 已更新；ABI1.80/state45不变，无 Rust 核心或最终取样改动。

首次受限沙箱定向运行的五项均停在 ready/brushLibraryReady 初始化失败，未执行功能断言；改在正常 Windows 环境运行定向7项及上述完整回归后通过。首次链接被运行中应用锁定，用户保存退出后完整构建通过。没有隐藏失败项或放宽原断言。

日志：artifacts/move-handoff-focused-native.txt、move-handoff-transform-{software,d3d11}.txt、move-handoff-ui-{software,d3d11}.txt、move-handoff-release-build.log。测试证明即时 CPU 位移发布和交接时序；首次资源准备/冷盘/实体连续输入的端到端手感仍未量测，复杂有效蒙版等仍使用 CPU 回退。


### 2026-10-26 液化/自由变换错误循环与静止重绘

用户截图的两条任务错误3均已复现：移动预热后进入液化提示 finish or cancel the active stroke first，进入变换提示 transform active。clearLayerMovePreparation 把永久保留的单调 request ID 当作尚有准备资源，每次 metadata 再次清理；核心编辑互斥又拒绝清理，生成下一次 metadata/error。变换活动状态的通知及液化相关刷新不断使窗口重绘。

修复仅两处生产行为：Qt 按资产/pending/completed 判断是否需要清理，清理后为空即不再提交；Rust 允许液化/变换期间 ClearLayerMovePreparation 这一仅失效共享缓存的操作，真实修改继续BUSY。请求编号仍单调，旧结果拒绝保持。ABI1.80/state45不变。

最小验证遵从用户本次要求，未跑完整套件：公开 async_session 新增一项（覆盖两工具），验证两次清理成功、revision/历史/flags/resident source不变、准备不可再读，以及Undo真实冲突仍BUSY；修复前失败、修复后通过。Qt 新增两行在正常Windows D3D11/software各4项通过（含init/cleanup），覆盖预热→编辑→静止→取消→重新预热→移动单历史。原代码两行均复现截图错误。

| D3D11静止编辑 | 修复前400ms清理请求 | 修复前400ms窗口呈现 | 修复后400ms清理请求/呈现 | 修复后实际错误 |
| --- | ---: | ---: | ---: | ---: |
| 液化 | 28 | 29 | 0 / 0 | 0 |
| 自由变换 | 31 | 31 | 0 / 0 | 0 |

软件后端修复后同样零请求/呈现/错误。窗口呈现与请求计数证明该反馈空转被切断，并非GPU利用率/显存或用户复杂文档拖动负载的百分比实测。已停止静止空转原因，未据此宣称所有GPU负载问题均完成。

Release应用/定向测试构建、生成头检查、重链后的四ABI、fmt与diff检查通过，标准build/bin/Release/drawverse.exe及paint_ffi.dll更新。日志：artifacts/move-clear-{before,d3d11,software}.txt、move-clear-core-{before,after}.txt、move-clear-{build,tests-build,abi-build}.log、move-clear-abi.txt。


## <a id="move-start-tracking-validation"></a>主线 C3 — Move Start & Tracking Responsiveness

**当前结论见末尾 [Shader Artifact Check & Precompile Comparison](#c3-shader-artifact-check--precompile-comparison2026-10-23)：已验证 Windows 构建期 DXBC 预编译可减少本机首次材质使用的长等待；持续跟随没有一致改善。下文开头为历史调查，时间、源码身份和失败均保留。**

2026-10-23。本轮交付**有界调查与可执行探针，没有产品优化**。已在两个有效
原生进程中定位 W 起拖的一段主要等待；后续直接 W 受到非计划输入干扰，按任务
边界停止原生重复。持续跟随、直接 W 的有效对照及 Main.qml 代表性验证尚未完成，
不以工具已经实现冒充这些验证已经通过。

### 版本、环境和证据

- 实际产品基线、fetch 后 upstream/develop：
  `9b36e2f80f414ddee062eb87fb6ed429359cae17`，已含 C2-B PR #9。
- 分支：`perf/issue-2-move-start-tracking`。测量/工具提交见末尾版本记录；没有修复提交。
- 产品算法与策略未变：C2-B 资格、16ms 合并、worker 8/16ms 轮询、BEGIN/sequence/
  关闭屏障、取消、预热、采样和画质全部保持。`PaintCoreClient.cpp` 只有默认关闭
  trace 增量；`core/`、依赖、锁文件、ABI、格式没有改动。
- 原生 Release / Qt 6.8.3 / MSVC 2022；复用英文入口、既有 SDK 和 build/Cargo target。
  Qt 实际日志：**threaded render loop / D3D11 / AMD Radeon(TM) Graphics
  (1002:1638)**，vsync animation driver 16.67ms，max frame latency 2，软件设备偏好 0，
  pipeline cache collection 0。没有选择 NVIDIA 独显。
- `LQ156M1JW26`，逻辑 DPI 96、DPR 1，原生窗口 1024×720，fit zoom 0.17578125。
  S2：4096² 文档，隐式白底加独立 Normal 满幅红栅格层，非空范围 `[0,0,4096,4096]`。
  精确 layers/viewport/source 信息见每进程 raw。4K 指文档而非窗口。
- 沿用 C1 测量环境 `QSG_RHI_DISABLE_DISK_CACHE=1`，隔离 QML cache。**这是测量条件，
  不是正式启动的缓存配置，也没有当作产品修复。**
- 新证据根：`artifacts/issue-2-main-c3/`，未提交。每目录独占创建；invocation 保存
  HEAD、完整源码逐文件 SHA256、EXE SHA256、探针模式；不覆盖历史目录。

两个有效 v2 进程的 EXE SHA256 均为
`4c047ff6d7b99edc8429eb83e58b7f6b5635ae185a16bcfaba4372d9d7e7c05c`。
原生测量发生在基线 HEAD 上的未提交 v2 观测工作树，**不能写成最终工具提交已经
重新通过原生验证**。`measurement-source-v2/` 保留六个构建/宿主/观测增量的准确源码，
`verification.json` 对照 invocation 字节摘要全部相同；其余产品文件由基线和 invocation
摘要约束。最终工具又补了更严格的常驻关联反例、失败保留和溢出计数，完成增量构建
与确定性验证，没有追加原生运行。缓存产品始终是同一个基线。

### 协议与执行方法

设计：[`move-start-tracking-design.md`](../tools/move-start-tracking-design.md)。

新增按需 `qt_move_start_tracking`（EXCLUDE_FROM_ALL，不注册 CTest/CI）；复用
`PendingMoveEvidence` 的**具体活事件对象**登记和窗口正常路由。Press 后立即发送
非零 `(384,0)` Move，再返回事件循环；原生日志没有用零位移 BEGIN 充当首次位移。
Press 与 Move 均为 Qt 合成鼠标输入，不是 OS 注入、设备采样或实体笔。

`--tracking` 提供独立 GUI 8ms QTimer 轨迹：前48点沿 x 以4文档像素前进；暂停12个
目标周期；接着36点沿 y 前进；最后36点转向到 `(384,0)`，共120个 Move。
保留计划时刻、实际 dispatch、同步返回和绝对位移，不追赶式补发。它是**事件循环
驱动的轨迹**，不是外部恒定125Hz。本轮未取得该模式的原生数据，不给其 p95 或收益。

```powershell
# 已激活既有 MSVC/Ninja 环境
cmake --build build --config Release --target qt_move_start_tracking qt_transform_tests -j 2
python tools/measure_move_start_tracking.py build/bin/Release/qt_move_start_tracking.exe artifacts/issue-2-main-c3/new-iw --trace
python tools/measure_move_start_tracking.py build/bin/Release/qt_move_start_tracking.exe artifacts/issue-2-main-c3/new-direct-w --trace --direct-w
python tools/measure_move_start_tracking.py build/bin/Release/qt_move_start_tracking.exe artifacts/issue-2-main-c3/new-tracking --trace --tracking
python tools/analyze_move_start_tracking.py artifacts/issue-2-main-c3 artifacts/issue-2-main-c3/new-analysis
python -m unittest discover -s tools -p test_analyze_move_start_tracking.py -v
```

默认执行 I→提交→撤销→关闭移动工具→重新准备 W；`--direct-w` 在新进程直接准备 W。
W 只证明资产存在且上传批次已记录，**不证明 GPU fence 完成或首次管线已经完成**。
I 的三次 Press 均没有准备资产，实际走 CPU interactive frame；没有伪称 GPU 冷资源路径。

同一时间轴只使用 C++ steady_clock。Rust 命令以 session/generation/sequence 精确关联；
Rust `command.submit` 被同次 C++ BEGIN/submit scope 包含，取多条包含区间交集估计
offset。有效 v2 行不确定宽度 8.2–16.9µs；不直接相减原始时钟。核心真正 metadata
publication-ready 时刻没有新增埋点，保持**未测**；worker 首次精确读取是可用性的上界。

worker 元数据 scope 带 completed_sequence/generation/revision，并单记 emit；GUI 入口
位于回调最开始。常驻路径按 generation/revision/source 关联 GUI 与节点，普通帧按
generation/revision/view/request/frame/imageKey 关联。节点记录在 `updatePaintNode`
同步阶段产生，只含不可变 identity/time/thread；没有 render 回调跨线程读 GUI 对象。
before/afterRendering 和 frameSwapped 只记录线程时间；**不称 GPU 完成或物理显示延迟**。

计时至目标非零姿态节点采用。随后才串行抓图，沿用同图 `(100,1080)` 白、`(800,1080)`
红的原阈值和稳定 input/context/render epoch 协议。常驻路径允许无效期 CPU 图保持旧
revision，但必须有当前 resident 的精确 source/revision 且节点确实采用它；旧正常节点
不能借 GUI 中存在的新 resident 取得认证。原 pendingMoved 默认 CPU 协议不变。
抓图耗时、QTRY 等待和 hold→Release 的正确性观察时间均不计入起拖处理耗时。

### 每次原生运行（全部保留）

| 目录 | 模式 | 结果、输入和异常 |
|---|---|---|
| `explore-iw-1` | 探索 v1，I→W | 进程 exit 1。I committed；W 在抓图期 scenario_invalid，不能算通过。v1 错把旧 CPU frame revision 当作 resident 抓图的必需前提，且没导出入口明细；既无有效 W 像素认证，也不能补写成产品像素错误/某种取消。 |
| `protocol-v2-iw-1` | v2，I→W | exit 0；两段均 committed，按住目标、同图颜色/关联、最终正常帧节点接管、单历史和撤销完成。每段 Press/Move/Release 各一次。 |
| `protocol-v2-direct-w-1` | **实际仍是 I→W** | exit 0；同上。目录名字来自调用标记错误，invocation 的 direct_w=false 才是真实模式，不当作直接 W。 |
| `protocol-v2-direct-only-1` | v2，新进程直接 W | exit 1；Press/计划 Move 已执行，之后收到未登记的窗口 MouseMove，绝对 delta 变为 `(-1978,-184)`。终态 invalid_input_or_lifecycle；没有 Release、没有 COMMIT 回执、没有目标像素通过。完整入口记录保留，不归咎驱动或 Qt。此后停止原生重复。 |

总共4进程；有效 v2 只有2进程/4次拖动，不满足3次独立有效重复。
探索 I 单列，不能与不同协议混池；未执行剩余跟随、直接 W、诊断关闭及 Main.qml 原生对照。
没有超时、崩溃或新的有效输入下产品/像素失败被记录；这不等于那些未测路径通过。
两个完整成功进程每个只有1个功能函数；init/cleanup 不计功能用例。

### 起拖关键时间线

全部为相对 Press send 入口的 ms（登记的窗口 Press ingress 随后约0.005–0.009ms）。
表中首Move是 send 入口，实际窗口 ingress 分别为0.539/0.566/0.548/0.558ms。
离线分析按登记的具体事件 plan_id 对应入口记录；v2 按源码中每次send的一一串行关系
恢复 plan_id，不从时间附近找 MouseMove。计划→窗口 ingress 为0.002ms左右，
同步 send scope 另列，没有把它替代发生器延后。每段只有一个 Move，列原值，不对单样本计算有意义的
p95；完整输入和单值统计仍留在 JSON。没有 after 产品版本，**下表不是优化前后收益**。

| 进程/阶段 | 首Move dispatch | BEGIN worker读取 | BEGIN GUI入口 | 非零UPDATE提交 | UPDATE GUI元数据 | 目标节点采用 |
|---|---:|---:|---:|---:|---:|---:|
| v2-iw-1 / I | 0.537 | 7.870 | 7.967 | 7.994 | 24.142 | 173.789 |
| v2-iw-1 / W | 0.564 | 10.296 | 122.612 | 122.629 | 130.839 | 144.095 |
| v2-direct-w-1 / I | 0.546 | 15.599 | 15.760 | 15.779 | 31.728 | 165.296 |
| v2-direct-w-1 / W | 0.556 | 12.927 | 95.022 | 95.037 | 109.180 | 119.226 |

1. W BEGIN 已在约0.24–0.26ms 被核心应用。BEGIN 核心 submit→accept 为
   0.009–0.012ms，apply 为0.009ms左右；无法解释95–123ms的 GUI入口。
   worker 读取/构建元数据约0.060–0.069ms，emit→GUI 分别 **112.264ms、82.039ms**。
   UPDATE 在 GUI 得到 BEGIN 回执后才可提交，这是现存屏障；不能把它全部归为 Rust 执行。
2. W UPDATE 核心 submit→accept 0.009–0.022ms、apply 0.004–0.008ms；之后精确
   resident GUI接收在130.875/109.207ms，节点采用144.095/119.226ms。
   已到达窗口 Move→节点分别 **143.528 / 118.668ms**。节点采用仍不等于显示扫描输出。
3. 跨越 Press 的首次常驻材质 `beforeRendering→afterRendering` 区间分别
   **129.324ms（-8.068→121.256）/122.716ms（-29.017→93.699）**。
   Qt窗口生命周期日志累计 pipeline creation 分别127/121ms；GUI元数据交付和
   心跳长间隔落在同一窗口。支持“首次图形工作与 threaded loop GUI交付等待相关”，
   **没有精确到 QRhi 创建/驱动锁/Present 的独立调用栈，不能宣称整段均为 shader 编译**。
4. 每个 W source=4，createTextures 各一次（CPU scope 0.015–0.016ms）、uploadBatch
   各一次（0.942–1.400ms）。实际经过 acquire 的窗口/source 弱注册复用，按住期间未
   创建第二份同源纹理；不是仅凭相同 source ID 就断言复用。上传 scope 是CPU记录，非fence。
5. I 没有 resident，当前首非零画面确实是 CPU interactive task。精确
   view/generation/request/revision/frame 连接到 frame6：入队65.377/66.595ms，
   开始96.931/93.632ms，执行58.188/50.547ms，发布161.588/153.204ms，
   GUI接收168.873/159.635ms。这里有任务等待及CPU执行，不能将 W 的首管线解释
   直接套给 I。未进一步分解 UPDATE→任务快照间隙，也不新增第二套调查。

所有区间可能嵌套/重叠，不相加。W 的前置资源创建已从 Press 前开始，不能把这部分
忽略后声称“准备免费”。heartbeat 为整个观察段代理：有效 I 的 p50约8.06–8.10ms、
max12.01–12.17ms；W p50约10.55–10.92ms、max94.78–122.40ms，包含正确性/grab/收尾期，
不是输入到显示延迟。离线 `analysis-3/analysis.json` 保留阶段与命令身份。

### 确认、推断和未测

**已确认**：两个有效进程的原生窗口中首个非零输入在0.567ms以内已经送达；W 较长等待发生在
worker发出元数据之后、GUI入口之前，核心 BEGIN 已完成；首次零位移 resident 与目标
非零 revision 分开采用。两次W正确性通过，不存在用 BEGIN 零预览充数。

**有测量支持的候选**：首次 resident 材质图形工作（含 pipeline creation）与这段
GUI不可交付区间重叠；同源纹理重复创建、Rust BEGIN执行不是这两条链的主要成本。
尚不能断言 Qt或驱动有缺陷，也不能断言提前无回执提交UPDATE会消除这段成本。

**未验证**：持续拖动、暂停/转向的每次采用；直接 W 与 I→undo→W 的顺序差异；
三次独立有效重复；同进程第二次材料使用的独立对照；诊断关闭扰动；真实 Main.qml；
实体手感、学生资源、GPU fence及物理显示延迟。旧8ms发生器报告只作线索，本轮不拿它
当合并后 before，也不能定量宣称旧首Move延后中有多少来自发生器。

### 修改与验证边界

- 没有具备充分因果证据的局部产品修复。没有证据证明删除回执屏障可消除已观察到的 render/
  GUI等待，且可能破坏早Release/Cancel顺序；预先完成同一管线工作可能只是转移成本。
  因而未改变上述策略，没有前后收益分布，也无需独立优化 before 工作树或新运行包。
- C++默认关闭观测仅补 worker metadata、GUI入口和resident generation；现有 observer
  可显式请求最多4096条 identity history，线程安全、有丢弃计数，默认一槽不分配历史。
  正式 Canvas 没有 observer，不增加计时器、刷新或记录磁盘I/O。
- runner 独占输出、配置隔离，保留进程 exit/输入/未完成；分析器拒绝多义 sequence、
  旧source/generation/revision、重复绝对值的猜测性输入匹配和不一致时钟区间。
- Release增量构建 `qt_move_start_tracking`、`qt_transform_tests` 通过，生成头check通过。
  最终新增1个功能函数检查 resident关联与旧CPU/旧GPU/ABA反例、容量溢出；原2个功能
  函数（原12项状态与13项关联反例）通过。确定性函数不打开原生渲染窗口，不冒充D3D11验收。
- Python离线8个测试通过，覆盖准确事件入口/身份、独立时钟、不完整失败、重复输入、旧source/
  generation/revision以及发生器延后与同步处理的分离。无默认CI/跨机器阈值。
- 核心/C2-B产品未改，复用 C2-B 报告的17项完整像素、取消/预算及提交/历史证据；
  不重跑性能矩阵。不把本轮少量运行写成全面压测或所有早关闭场景的新验收。
- C1历史取消/像素失败、C2-A抓图崩溃和历史pendingMoved未归因仍按原报告保留，
  与本次确实记录的非计划 MouseMove 分开，不重新归因。

**一个具体下一步**：在可取得有效窗口输入时，用同一即时非零探针完成“新进程直接W”
与“同进程第二次W”的小对照，并在实际 Main.qml 确认首材质渲染长区间是否仍阻塞GUI。
在此之前不实施 pipeline预热、回执放行或调度改动。用户无需现在暂停工作或连接数位板。

### 版本记录

工具、设计与确定性回归提交：`3ebbd70c8604c5fabcb4908f9903bf8f96709e6f`。
测量源码身份以各 invocation 和 `measurement-source-v2/verification.json` 为准；这份
最终工具提交包含测量后的验收强化，不能替换原始测量源码摘要。最终构建/确定性结果
见 `final-build.log`、`deterministic-final/`；工具与本报告分开提交。没有产品修复，也没有
新运行包；旧包、对照工作树和全部旧证据保持。

### C3 Shader Artifact Check & Precompile Comparison（2026-10-23）

本节为后续独立实验，不改写上文 measurement-source-v2 的身份和结论。
**结论：支持将共享移动材质的 HLSL 编译移到构建期，以减少本机首次图形使用的长等待；
持续跟随没有一致改善，C3、实体手感及物理显示延迟没有整体验收。**

#### 版本、产物与构建边界

- 起点 `58ef133b838febe23b5d17d17ea0619b8ecce443`，产品基线仍为
  `9b36e2f80f414ddee062eb87fb6ed429359cae17`；核查时 upstream/develop 未更新。
- 固定共用探针/分析器：`2f472dbd65b25484bce9ae5242ba65f704c3bebd`。
  before 独立工作树 `E:/Git/DrawVerse-c3-shader-before` 在该提交，使用自己的 build
  和 Cargo target；after 构建修改为 `6e6e35f0f097d9c5003315597476269b06ab2295`。
  两侧 Rust 均独立链接，不借用旁边工作树的静态库。
- Main.qml 缓存隔离的测试修订另固定于 `1c867bce1d616324472bd5c5167b8f4ab86964b8`。
  仅向 before 叠加完全相同的两份测试/runner 文件；before HEAD 仍为 2f472db，
  不能称为干净 checkout。`isolated-main-identities.json` 证明两侧测试源码 SHA256
  均为 `5b83e4690b65ac7fbd5825a4327d4af9ead2c972c295f345703b3efb68ae9e95`，
  runner 均为 `7667c76c4cc4e4e9a45abc3655e4346bea171dd553426dd4dda47a392511caee`。
  此修订只改变 Main 窗口暴露前的缓存位置；冷条件的三对使用原固定探针，不混成新源码测量。
- 新证据根目录：`artifacts/issue-2-main-c3-shader/`。各 invocation 记录实际 HEAD、
  全部源码摘要和 EXE 摘要。首次探针 EXE before/after 分别为
  `7f73e952688962177439d129e4d42d1302d2116845c48f8a2e8b54199e8f0135` /
  `91542265a0dc0c4ec47276e669517b02daaa12400400fe423129f8f1e827c9ea`；
  Main 隔离修订后为 `310480cd01e01ab8436ca12222a63cb98852a38cee6d0e9837efbc484fa9aa0c` /
  `dbaf2a031443d4c35ebe9a9a11f329b242fe58cca81d0b3a7c419b5771e41e03`。

qsb 实测为 **6.8.3 / QSB_VERSION 9 / Standard**。原五个目标为 SPIR-V 100、
GLSL 300 es / 330、HLSL 50 源码、MSL 12，**没有 DXBC**。
本机 ShaderTools 宏把 Windows `PRECOMPILE` 转成 qsb `-c`；实际 Ninja 命令保存于
`commands-before.txt` / `commands-after.txt`，没有添加 `-g`、`-O` 或改变目标列表。
现有 SDK fxc 为 10.0.22621.0/x64（帮助标识 Direct3D Shader Compiler 10.1）。

| 实际资源 | before SHA256（大小） | after SHA256（大小） |
|---|---|---|
| liquify.vert.qsb | 43805311f4c23ed8b73e34ad7a2ccc67ba55509e179493adf05cdf8f49e340b7（1441） | c0df27bee7609a02e88c65da7bdbea213ac60887dce03eaaadddde52e7f732a5（1622） |
| liquify.frag.qsb | f60e23977a193c6f643669496e4b5ff97e31ae3226aba6e95dd044a182e27fbe（5340） | 3fcd81d67807de47e65dd8b813dd0281e98f23acc36126646f09c4193c005d37（6871） |

after 将 HLSL 50 替换为 DXBC 50。实际提取的 reflection、SPIR-V、两个 GLSL、
MSL **逐字节相同**，另外三个 shader 的完整包也相同，见
`artifact-after/non-d3d-equivalence.json`。shader 源码、精度、混合和采样逻辑未改。
只拆分现有 shader 资源组以限定两个文件，原 alias 未变，没有重复注册。
`LiquifyPreviewNode.cpp::Shader` 仍绑定 `:/shaders/liquify.vert.qsb` 和
`:/shaders/liquify.frag.qsb`；移动、液化和常驻变换共用该材质，其他自定义 shader 未预编译。
QFile 从测试程序同一 URL 导出的包与构建输出一致，完整序列也唯一存在于正式 EXE
和测试 EXE 中；不是用旁边未链接的 .qsb 代替验证。包中只有 Standard 变体；未直接
hook D3DCompile，不能仅凭资源 URL 宣称观测到了某次编译函数调用。

Windows 默认 `DRAWVERSE_PRECOMPILE_MOVE_SHADERS=ON`，需要 Developer Shell 的 SDK
fxc；找不到时配置明确失败，可显式 OFF 退回原 HLSL 路径。非 Windows 不启用
PRECOMPILE，其他目标保持。构建后还验证实际 DXBC，防止 qsb 外部编译软失败。
拿真实 before 包要求 DXBC 的负测试按预期失败（`negative-hlsl-check.txt`）。
最终用户只需部署包，不需要安装 fxc。

依据：[Qt PRECOMPILE 文档](https://doc.qt.io/qt-6.8/qtshadertools-build.html)、
[Qt 6.8.3 qsb](https://github.com/qt/qtshadertools/blob/v6.8.3/tools/qsb/qsb.cpp)、
[Qt 6.8.3 D3D11 实现](https://github.com/qt/qtbase/blob/v6.8.3/src/gui/rhi/qrhid3d11.cpp)。
D3D11 优先取包中 DXBC，缺失时才进入 HLSL/字节码缓存与 D3DCompile 分支；
DXBC 仍需要创建 D3D shader 和驱动相关工作，不能等同于零管线成本。

#### 缓存核查与一次被排除的对照

产品 main.cpp 不设置 QQuickGraphicsConfiguration 或禁用管线缓存；只有独立
QML source preview 宿主设置 QML_DISABLE_DISK_CACHE。嵌入 QML bytecode、QML
磁盘缓存、Qt D3D11 HLSL 字节码缓存和驱动缓存是不同层。
本机 Qt 6.8.3 `QQuickGraphicsConfigurationPrivate::applyEnvironmentSettings()`
确实读取 `QSG_RHI_DISABLE_DISK_CACHE`，不是仅从变量名字推断。冷条件 raw.cache
记录 automatic_pipeline=false、显式 load/save 为空、AA_DisableShaderDiskCache=false；
Qt 初始化日志同时给出 cache collection=0。内存内 QRhi 缓存仍正常工作。

第一次 `main-before` / `main-after` 功能通过，但 Windows Known Folders 没有随
LOCALAPPDATA 重定向。before 写入了默认 **DrawVerseTests/MoveStartTracking**
管线缓存，after 有读取该文件的条件；没有足够的对称初态证据，**整对不用于性能归因**。
其原日志、266.422/156.806ms 准备、20.121/12.930ms 输入→节点值均保留，不能拿后者
证明修复。未删除或清空这个测试应用缓存，也没有改 DrawVerse 原有 ini/作品。

据此修正局部测试：实际 Main.qml 初始 visible=false，在首次暴露前给目标窗口设置
各进程独立的 pipeline load/save 路径，然后正常显示。自动缓存策略保持开启；
两侧断言文件原先不存在，并记录实际 configuration、路径和加载失败（初次无文件）日志。
合格重测为 `main-isolated-before/after`：before 结束写16988字节，after 没有产生该文件；
不能把文件缺失称为缓存禁用，实际 automatic_pipeline 和 collection 均为1。
其他未暴露控件窗 collection=0，目标窗口内 W1/W2 使用同一 QRhi。
参见 [Qt 缓存配置](https://github.com/qt/qtdeclarative/blob/v6.8.3/src/quick/items/qquickgraphicsconfiguration.cpp)
和 [Qt 缓存装载/保存](https://github.com/qt/qtdeclarative/blob/v6.8.3/src/quick/scenegraph/qsgrhisupport.cpp)。
没有清理系统/驱动缓存，没有改变全局设置。Main 对照只修测试缓存前提后补一次，未重跑冷矩阵。

#### 输入、图形设备与首次结果

Release/MSVC x64、Qt 6.8.3，实际 threaded render loop、D3D11，均采用
AMD Radeon(TM) Graphics（1002:1638），逻辑DPI均96，未切换 NVIDIA。最小窗1024×720、DPR1、
fit=0.16015625；Main.qml1480×780、DPR1.1、fit=0.14599609375，正式 1.1 缩放入口。
两类窗口不混池。文档均4096²满幅 Normal 内容，保持原 S2 和 (384,0) 最终位移。

每进程直接准备 W1，Press 后立即经已登记的具体 QMouseEvent 发送非零 Move，
不等 BEGIN；撤销后同窗口 W2 使用120个点、8ms GUI QTimer、12个 timer tick 暂停、
两次转向。没有移动 OS 光标、过滤真实输入、补发漏点或调用 processEvents 稳定结果。
各进程两行的 window 和 QRhi 地址相同，source 为1→4（隔离 Main 也为1→4）：
这是同设备、同材质/Standard 变体的后续使用，**不是同一份纹理**。每个源都只创建/
上传一次；冷条件各进程 createTextures=2、uploadBatch=2，按住更新复用对应源。
上传批次是 CPU 命令记录，非 GPU fence。

三对按 before1→after1→before2→after2→before3→after3 交替。共6个合格主进程，
每段1次首操作，不把三次首次值的 p95 当作稳定分布。下表单位ms，render最大区间
覆盖准备至按住结束，起点可能在 Press 前；不得与GUI或核心区间相加。

| 进程 W1 | 准备状态观察段 | Press→Move窗口入口 | BEGIN emit→GUI | Move入口→目标节点 | 最大 render 区间 | Release→完整帧/单历史观察 |
|---|---:|---:|---:|---:|---:|---:|
| before-1 | 153.700 | 0.794 | 91.096 | 121.112 | 154.924 | 27.681 |
| after-1 | 154.052 | 1.281 | 0.269 | 16.257 | 2.122 | 30.651 |
| before-2 | 153.657 | 0.614 | 91.615 | 111.281 | 125.303 | 27.756 |
| after-2 | 153.676 | 0.504 | 0.262 | 33.403 | 2.060 | 30.429 |
| before-3 | 153.347 | 0.522 | 80.120 | 95.365 | 123.598 | 27.255 |
| after-3 | 153.670 | 0.647 | 0.379 | 12.239 | 2.026 | 27.944 |
| Main isolated before | 158.637 | 7.726 | 57.157 | 77.731 | 124.749 | 33.624 |
| Main isolated after | 158.701 | 7.160 | 0.022 | 14.739 | 1.783 | 25.319 |

核心 BEGIN 应用的 Press 后包含区间，before三次分别为0.481–0.489、0.290–0.302、
0.260–0.267ms，after为0.931–0.938、0.221–0.227、0.283–0.290ms；
Main隔离对照为0.564–0.577→0.520–0.526ms。准确 sequence 的同步FFI包含区间和核心接纳/
应用上下界保存在分析 JSON，没把 Rust Instant 与 C++ steady_clock 原始值直接相减。
原本很长的是核心应用之后、worker emit 到 GUI 回调之间。after-2 仍有33ms输入→节点，
不是所有等待都消失。冷 W1 最大图形区间由123.598–154.924ms变为2.026–2.122ms，
并且准备段约153–154ms没有增加；长区间从 Press 前开始，不能只报告其 Press 后部分。
准备数字包含既有状态等待/轮询，只是观察段，不是纯资源准备执行耗时，也不是 GPU 就绪。

关闭详细 Qt/Rust 诊断的一对仍启用必要输入/稳定抓图检查：W1 send入口→目标节点
114.416→23.203ms、准备153.234→153.615ms、收尾36.081→27.734ms。
该节点值用唯一目标 revision/source 的采用记录关联，粒度不同，单独列值不混池；
其 BEGIN/内部渲染阶段未测。不能声称零测量扰动。

#### 同进程 W2 跟随结果

各行均实际发送120个 Move、最后(384,0)，正常完成。提交/采用小于120是有界最新值
合并，不能直接算丢输入。所有准确关联的采用 revision 单调，三段轨迹均有采用，
未在这些关联样本中发现旧位置回跳；原始绝对输入、回执及节点身份完整保留。

| 进程 W2 | UPDATE提交/准确采用数 | 输入→节点 p50/p95/max ms | 计划→窗口 p95 ms | Move间隔 p95 ms | 移动首尾跨度 ms | 准备/收尾 ms |
|---|---:|---:|---:|---:|---:|---:|
| before-1 | 93/93 | 15.927/18.830/24.657 | 0.412 | 8.524 | 1048.587 | 153.247/30.984 |
| after-1 | 107/107 | 15.356/23.179/24.716 | 0.355 | 8.643 | 1047.991 | 153.116/23.316 |
| before-2 | 106/106 | 11.061/19.199/20.200 | 0.328 | 8.724 | 1047.246 | 153.491/24.150 |
| after-2 | 109/109 | 9.172/16.954/18.197 | 0.441 | 8.844 | 1047.798 | 153.137/30.833 |
| before-3 | 108/108 | 13.706/20.847/22.017 | 1.124 | 8.928 | 1047.869 | 152.853/31.315 |
| after-3 | 108/108 | 15.803/23.265/24.654 | 0.352 | 8.631 | 1047.839 | 154.069/39.305 |
| Main isolated before | 106/106 | 12.098/20.145/23.487 | 0.784 | 8.602 | 1047.151 | 158.007/26.435 |
| Main isolated after | 107/107 | 14.691/22.073/23.919 | 1.006 | 8.867 | 1047.982 | 156.854/25.362 |

W2首个非零输入→节点，三对before为17.532/18.843/13.706ms，after为
14.810/16.758/15.030ms；Main为13.395→15.007ms，**没有一致改善**。
W2准备至按住结束的最大render区间，before三次为0.125/0.158/0.154ms，
after为0.167/0.171/0.148ms，均没有W1中百毫秒级的首次长段。
暂停产生约104ms的无Move间隔，是既定轨迹，不算发生器阻塞。完整分布/心跳见
`qualified-summary.json` / `analysis-with-isolated-main/analysis.json`；心跳含正确性和
收尾阶段，只是事件循环代理。所有节点采用均非 GPU完成或物理显示延迟。
Qt生命周期 pipeline creation 合计仅作辅助，未全部计入某一 shader。

#### 正确性、异常及可运行包

- 6个冷主进程、2个详细诊断关闭进程、2个修正隔离的Main进程，各2段均 committed：
  合格比较20段，无非计划输入、取消、产品错误、超时或崩溃，计数无溢出。
  两个旧Main进程的4段功能结果也保留，但缓存前提不合格，未用来推断收益。
- 合格的5对进程，每对W1/W2各保存计时外同一次稳定关联的按住 grab 和最终完整帧，
  **20组完整PNG逐字节相同**，不只检查两个红白点。见 `whole-output-qualified.json`。
  原两个采样点、阈值、planned exact-event识别、target UPDATE和render/grab稳定身份
  均未放宽。保存动作发生在该段计时之外。
- before/after 各3个原生功能数据行通过（共6，不含init/cleanup）：
  `prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame`，
  `selectedLiquifyKeepsTheMeshPathAndProtectsUnselectedPixels:feathered-lasso`，
  `transformResidentPreviewFollowsAndCompositesTransparentStack:flat`。
  覆盖未准备/已准备按住预览、Escape取消、单历史/撤销、完整帧接管与纹理复用；
  液化还检查羽化选区边缘、撤销/重做/提交/取消，变换检查透明叠层和恢复。
  见 `regressions-before/after/test.txt`，没有修改夹具或断言。
- 9项离线归因测试和1项shader目标检查测试通过；实际 HLSL 负检查按预期拒绝。
  资源导出/原resident关联确定性专项均通过。未改 Rust/cache，复用 C2-B 17项
  完整像素/取消/预算及历史证据，不重跑缓存或A/B矩阵。未测试的平台不写成通过。
- C1历史取消/像素失败、C2-A抓图崩溃、历史pendingMoved缺现场仍未归因。
  本轮全通过不改变这些历史状态，没有归咎用户、Qt或驱动。
- 完整Release部署至 `artifacts/issue-2-main-c3-shader/release-6e6e35f/`，
  含Qt DLL、QML、平台插件、LICENSE、BUILD.txt、SHA256.json和start-isolated.ps1。
  EXE SHA256为 `f36fa7933b098be82341a438ba6c310204bb9fd371258749b0b7d6b4da2cf3f3`。
  SDK路径从PATH移除后，包内正式EXE以隔离profile和原 `--preview` 入口启动、
  绘制、保存预览并正常退出0（`package-smoke/`）；这只是部署冒烟，非新增性能样本。
  windeployqt退出0；`--no-translations`仍报告翻译源路径警告，未影响Qt/QML部署和冒烟。
  旧包和工作树均保留。正式main.cpp完整启动耗时没有成对测量，不能宣称启动加速。

可复制命令（先使用现有Developer Shell，Qt SDK无需升级）：

```powershell
cmake --build build --config Release --target qt_move_start_tracking qt_transform_tests drawverse -j2
python tools/check_move_shader_artifacts.py .tools/qt/6.8.3/msvc2022_64/bin/qsb.exe build/ui/.qsb --precompiled --executable build/bin/Release/drawverse.exe
python tools/measure_move_start_tracking.py <before-exe> <fresh-before-directory> --shader-pair --trace --source-root <before-worktree>
python tools/measure_move_start_tracking.py <after-exe> <fresh-after-directory> --shader-pair --trace
# 修正后的真实QML路径：两侧都用相同最终测试源和下列选项，目录必须全新
python tools/measure_move_start_tracking.py <exe> <fresh-directory> --shader-pair --main-qml --production-cache --trace
# 去掉--trace得到有限详细诊断关闭对照；每次目录仍必须全新
python tools/analyze_move_start_tracking.py <evidence-root> <fresh-analysis-directory>
```

**因果与停止结论**：只改变两份D3D产物，完整输出一致，首次图形长段和对应GUI交付等待
同时缩短，第二次使用没有同样长段，支持运行时HLSL编译是这组首次成本的重要贡献。
没有D3DCompile/驱动的独立调用栈，不能逐毫秒分割全部成本，也不能排除剩余驱动/帧同步。
没有增加准备、定时器、线程/回执策略或提前预热来转移成本。持续跟随/收尾数值重叠，
其中after-3 W2收尾39.305ms并不优于before；未宣称全面流畅或修复所有起拖问题。
学生真实作品、实体输入、GPU fence、物理显示延迟仍未验收。
本轮到构建修复和有限证据为止，不继续改调度、缓存资格或调参路径。

### C3 合并前最终核查（2026-10-24）

核查起点 `3f9cc6a6c296e63b6a59981637cee07bf271dcd4`，fetch 后 upstream/develop
仍为 `9b36e2f80f414ddee062eb87fb6ed429359cae17`。完整差异包括 C3 默认关闭观测、
共用工具 `2f472db`、两份 shader 的构建修改 `6e6e35f`、仅测试使用的 Main 缓存隔离
`1c867bc` 与文档；后续没有改变已验证产品行为。实际资源 URL、shader 源、Rust、
移动回执/取消、采样与缓存资格均保持。render 回调只记录线程安全时间/快照，
临时连接在窗口销毁前断开，诊断默认关闭；测试观察不吞掉真实输入或生命周期事件。

Qt 的 qsb 单一生成规则同时供资源嵌入与 DXBC 检查使用；检查目标是 UI 库的前置依赖，
没有第二个写同名产物的生成器。新增构建前提、显式 OFF 回退与运行用户不需要 fxc
已补入 README 和现有构建复现说明。

只补开关证据缺口：独立 `artifacts/issue-2-main-c3-closure/off-build` 配置 OFF，
仅构建两份 qsb，检查得到 HLSL 50，摘要与原 before 完全一致。当前 ON 的两份包
再次检查得到 DXBC 50，且唯一嵌入已有正式 EXE；非 D3D 目标齐全，摘要与上节相同。
日志为该目录的 `off-configure.log`、`off-build.log`、`off-artifacts.txt`、
`on-artifacts.txt`。未执行新原生/性能矩阵，未为文档重新制作运行包；复用上节
20组完整 PNG、原生功能及前后数据。非 Windows 行为由条件分支审查，未声称本机编译验证。

当前可以正常提交合并审查；历史异常和未验收范围继续保留，持续跟随没有一致改善。


## <a id="exact-tile-cache-reuse-validation"></a>主线 C2-B — Exact Tile Cache Reuse 验收

**当前建议见末尾最新「当前预览契约验证与合并判定」验收节；下文保留的 UNRESOLVED 属于历史结论。**

### 结论与未通过边界

2026-10-23。局部快路径在受限的平面 Normal、整数整瓦片相对平移条件下有效：本轮三对独立 4K 进程的六个最终任务均从 4096 次重建变为 3596 次实际平移复用、500 次精确重建。完整正常帧 execute 为 345.133–359.347 → 7.556–8.175ms；Release→对应完整视口 GUI 接收为 364.373–386.996 → 20.507–49.906ms。这些范围来自下表全部六个值，不是跨机器阈值或整体图层移动承诺。

核心完整像素与确定性取消验证通过；但本轮既有 Qt 组合专项有一个未归因的 pendingMoved 像素失败。准确基线同顺序通过、新版单独运行通过，不能据此排除回归或宣布全部专项通过。该失败、首轮八次意外取消及全部历史异常均保留；C2-B 仅提交供审查，不创建 PR、不合并。

### 合并收尾、版本与可追溯性

| 项目 | 远端结果 / 准确提交 |
| --- | --- |
| C1 [PR #7](https://github.com/MoHanFox/DrawVerse/pull/7) | MERGED，head `22a4183c8317ad0b9e636c56e4ec1fbd57cec2df`，merge `c50279fc3ea85bdb7ebfbd72f83369981b50a131` |
| C2-A [PR #8](https://github.com/MoHanFox/DrawVerse/pull/8) | C1 合并后再处理；MERGED，head `eb3e2c2caf7c3c489cd03d7b3a269a6bdd19b757`，merge `9462f84c10b34daf97296416df41d148468d3475` |
| 本轮产品起点 / 最新 upstream/develop | `9462f84c10b34daf97296416df41d148468d3475`，tree 与 C2-A HEAD 相同 |
| C2-B 新分支 | `perf/issue-2-move-tile-cache-reuse`，从上述 develop 建立 |
| 保留既有 guarded 实现历史 | merge `f9c40b6` 保留旧 `fix/issue-2-move-tile-cache-reuse`（HEAD `8bab6d8aa12bb8ea7b2f38416d73df3e5f1d6969`）的提交；没有改写旧分支 |
| 共用计数与工具 / 产品优化 / 资格取消测试 | `0eb73bcf7789f3c235e138ae02c083855ed5c1e6` / `9338b900234c46b16cece3d2851077cc21426b12` / `173799cf5556ef8f9f422748ec0f9080acc64b49` |
| 本轮共用非纯色夹具 | `969709b`，先提交工具，再应用于独立 before 工作树 |
| 本轮 TILE_SIZE 与固定上层/编辑增量、实际 after 版本 | `1e50b39e22b8a4ddebf78153504c3dd0d56e1c11` |
| 实际 before 版本 | `c30ee4e6ac4c3b6a4de28191b333f684a8a7cd79`，合并后 develop 加共用工具/测试，没有复用快路径 |

两个调查 PR 均核对完整差异、准确 head、报告及现有规则后使用 merge commit；无阻塞检查/审查，不使用管理员绕过或直接 push develop。合并后从远端再次确认 MERGED、fetch 并核对 ancestry。正文使用 Refs，Issue #2 保持开放。GitHub connector 写入返回 integration 403 后，复用已登录的本机 gh 普通权限完成，未扩大权限。master/pre-master 未修改。

依赖历史仍是 C1→C2-A→C2-B，但前两者现在已合并；本分支包含最新合并后的 develop，不再依赖未合并的调查分支。[旧 guarded 报告](tools.md#guarded-tile-translation-reuse-validation)保留其原始版本、表格和时间边界，不作为本轮正式对照替代品。本文件所在的收尾提交只增加设计/验收文档，测量版本以上表为准。

### 资格、精确参考与内存边界

[设计](../tools/exact-tile-cache-reuse-design.md)和[原资格证明](../tools/guarded-tile-translation-reuse-design.md)共同约束：缓存是完整合成 Mip，并非单层纹理。所有层必须是平面根 Normal，无组、蒙版、剪贴；恰好一个显式栅格层且无隐式白范围，其余固定贡献无显式瓦片且为透明或覆盖同尺寸画布的均匀隐式白。图层顺序、属性、完整贡献、格式、文档尺寸和采样条件保持，唯一配置变化是证书栅格层的 offset。

位移相对当前缓存配置计算，两轴必须是实际 TILE_SIZE=64 的整数倍；没有场景号、红色、4096 或 (384,128) 产品特例。旧项构造时必须有对应证书；所有显式源的 Weak 分配身份、数量、顺序及有效 opacity 一致，COW 编辑令旧身份失效。不是比较 layer ID 或一个未受保护的裸指针。旧/新均完整位于画布内、同格式同 LOD 且 LOD≤TILE_SIZE.ilog2()，才有相同局部源窗口和采样相位。部分边缘、画布外来源、新露出、淘汰/缺项、非对齐或资格不明均按原路径精确重建。非均匀固定背景/上层直接拒绝，不能将其旧贡献搬走。

独立参考为未改变的 CpuRenderer 精确路径（零缓存预算，无可平移旧项），在同一份移动后 snapshot 和 request 下逐元素比较整个输出；sRGB 逐字节、LinearRgba32F 按现有严格相等断言，不调整算法或放宽误差。数学上的平移等价不是测试替代品。

原 configuration 检查、预算及淘汰保持。映射移交已有 Entry/Mip Arc，不复制 Mip 像素、不预热全图、不强持有源 Tile 像素。独立新表避免原地覆盖和键碰撞；坐标用 i64 checked 运算与 u32 checked 转换。取消在资格阶段保留旧表，移交至提交前留下空表/旧配置，提交后只保留已证明的新表；不发布混合配置或取消帧，下一次精确渲染仍正确。

retained_bytes 沿用原预算的**逻辑保留量**口径，逐项包含 Entry/Mip/source 向量，所有取消检查也核对求和。x64 Entry 新增 24B 元数据，4096 项增加 98,304B（96KiB），256 项增加 6144B；下表报告实际求和。96MiB 保留预算未提高。临时映射最多以旧表条目数申请新表，条目数受原预算约束；旧/新桶短暂并存，Entry 被移动而非另保留一份源图，取消会释放局部表。HashMap 分配器桶/空余容量与实际峰值 RSS **未测，且不属于原 retained_bytes 口径**；不能将逻辑保留量说成进程总内存，或声称峰值总量只有 96MiB/内存零开销。

产品改动限 paint-render 现有缓存。paint-ffi session 的增量仅把现有诊断数据追加到默认关闭的任务记录，没有公开 ABI、state/格式/依赖/锁文件变化。16ms 输入合并、线程池、优先级、预热/取消策略、常驻资格、纹理上限、LOD/采样/正常帧质量以及笔触/历史均未修改。

### 构建、工具一致性与运行条件

before 工作树 `E:/Git/DrawVerse-c2b-exact-before`，after `E:/Git/DrawVerse-local-build`；各自独立 CMake build 与 Cargo target，保留旧对照树。复用 Windows 10 / MSVC 19.43 / SDK 22621 / Rust 1.99.1 / Qt 6.8.3 MSVC x64 / CMake 4.4.4 / Ninja 1.12.1 / Python 3.10.8，没有升级。

| 二进制/工具 | SHA256 |
| --- | --- |
| before qt_layer_move_baseline.exe | `817c5da8fa584fdfc32ec681acb36f3d7e52ac3c22ed3999457754921c174def` |
| after qt_layer_move_baseline.exe | `0ac874094d66a89d25468feb01b6d27c0c8dfafeadc9f23479bd21f1fe7b825a` |
| 两侧 runner，同字节 | `68ad96f06d2a6149b944bdb713664867dcff3b7df77aebe8ccf06f4a81fb57a2` |
| 两侧 C2-A 分析器，同字节 | `71661f4145e8c18acb1ac8eb6287f90b38041166d4534cb74b88ddafd91eae40` |

宿主、FFI 诊断的 Git 规范化文本也逐文件一致，Qt 运行 DLL 摘要一致，见 `shared-tool-provenance.json`。invocation 中旧 `product_baseline=b948dcc...` 是 C1 历史起点，本轮应使用上述准确 before/after SHA 及源码摘要。tracked_diff 均为空摘要；新增文档不影响二进制。

两侧均 Release 原生可见窗口。全部 16 个空闲确认轮进程日志实际创建 D3D11 QRhi，AMD Radeon(TM) Graphics（1002:1638）后明确 using this adapter，没有切独显。1024×720 窗口、656² 视口、DPR=1、logical DPI=96、LQ156M1JW26；4K zoom=0.16015625，小 S1=0.640625。4K 是文档不是窗口尺寸。

S2 满幅 4096² Normal 红色栅格加隐式白底，实际非空范围 [0,0,4096,4096]；S3 保持原 PassThrough 组内层和有遮挡的链接蒙版，未偷换为 Normal 隔离组。pattern 在 S2 满幅上用合法笔触画六个不同颜色的圆斑，半径=尺寸×0.075，x=0.2/0.5/0.8、y=0.2/0.7，RGB=(20+xIndex×25,80+yIndex×60,220−xIndex×35)。核心测试另覆盖透明/半透明细节，不拿纯红性能夹具代替像素证明。

每进程 I=立即进入工具，实际 assets_ready=false/source=0/upload batches=0，走原有未预备交互路径；W=随后确实准备并上传，source=4/upload batches=1，整段保持同源且无新增源上传。不是磁盘冷缓存实验，也没有人为推迟准备。对齐 (384,128)，非对齐 (385,129)，无吸附/取整修改。

输入为 Qt 合成鼠标经真实窗口/CanvasItem 的 GUI QTimer 轨迹，120 Move、目标 8ms；这是**事件循环驱动的受控轨迹，不是外部恒定125Hz输入**。没有系统输入发生器或向其他应用注入操作。I/W 真实节奏如下。相对延后从 Press 返回后的名义计划计算，可有轻微负值；同步 sendEvent 与计划延后单列。

计时/任务/帧归属沿用 C1/C2-A：单调时钟，精确 session/task/view/generation/request/revision/frame 和 COMMIT sequence，GUI 接纳正常完整视口不是物理显示完成。Rust/C++ 各自持续时间；绝对关系仅通过准确同步调用包含区间校准，28 个开启诊断的成功段均得到 bounded 区间，不直接相减两个时钟。execute 包含 setup 与 compose/LOD/blit，资格/映射又在 setup 内，不能重复相加。原先嵌套合成/LOD/blit 未进一步拆开。心跳只是事件循环代理。完成时间戳后才计算整个正常 QImage 数据 SHA256；计时区间不截图、不逐条同步写盘。

### 正确性与专项结果

| 项目 | 本轮结果与准确口径 |
| --- | --- |
| paint-render Release lib/cache/translation | **17 个函数通过**：lib 2、cache 7、translation 8；0 fail/ignore |
| 确定性取消 | 一个 lib 函数内六个时序：资格前/后、第三项映射、提交前/后、第三项重建，均 Cancelled 后再次正常渲染完整像素一致；不计为六个函数 |
| 新增边界 | 固定非均匀上层拒绝、移动后真实绘画/undo/redo、单独 fill 修改完整像素；实际 TILE_SIZE，不依赖 literal 64 资格 |
| 既有核心覆盖 | 333×269 非均匀/透明图案、正负/零/连续/返回、(383,127)/(1,0)、部分边缘/画布外、源编辑、冷热/0/512/25000B 预算、层增删/顺序/可见性/opacity/fill/混合、组及链接/固定蒙版；格式 sRGB/linear，代表 LOD 0/2/6；既有 cache 另含高 LOD/分页/COW |
| paint-ffi 四项 | **复用旧准确 guarded 实现已通过证据**：最终 barrier/单历史、完整帧恢复、旧 view/generation/request/revision/frame 拒绝、原子帧复制；本轮未重复运行，相关产品路径无变化 |
| 本轮 D3D11 三函数组合 | **12 功能数据行 pass、1 fail**；Qt Totals 14 pass/1 fail 含 init/cleanup 两项，不能说 14 功能通过 |
| 有限失败对照 | 准确合并后未优化 before 同顺序：13 功能行 pass；after 该函数单独：1 功能行 pass。原 fail 保留为未归因，见下节 |
| 离线分析 | 7 测试 pass；首次从根目录按模块名调用造成 import 路径错误，改在 tools 目录调用后通过，错误日志保留，没有产品修复 |
| fmt / 严格 Clippy / 构建 | fmt、paint-render Release lib `-D warnings` 通过；两侧相关目标、after 完整 drawverse_runtime 与生成 C 头检查通过 |
| 空闲确认轮原生 | 16 独立 PID、32 committed、每段120实际 Move、最终位移准确、history_delta=1、undo/redo/cancel 检查通过；16 对 I/W 完整正常视口数据摘要前后一致；0 cancel/error/timeout/进程失败/诊断溢出 |

FFI 复用函数为 `layer_move_resident_packets_absolute_updates_and_final_barrier`、`resident_move_skips_coarse_cpu_frames_and_restores_full_resolution`、`viewport_replacement_generation_and_disabled_slots_reject_old_frames`、`frame_copy_capacity_stride_padding_format_and_stale_ids_are_atomic`，日志在上一级历史证据根目录。没有将不同版本历史测试改写成本轮重跑。

### 异常：两轮分开保留

首轮计划 16 个进程：8 成功、8 失败；实际有 27 段（19 committed、8 unexpected_cancel），另外 5 个 W 未执行，不能记为已发满轨迹。八个取消均有同画布/窗口/设备、时间/sequence 对应的 `move.cancel.ApplicationDeactivate` 及 kind=6 CANCEL 回执，最终位移 (0,0)、history_delta=0。失败不是提交完成，未继续空等90秒，也没有靠忽略失焦或抢焦点绕过。无 product_error/timeout/崩溃。失败位置为：

| 场景 | 版本/段 | 实际 Move 数 |
| --- | --- | ---: |
| pattern | after I | 64 |
| small | before W / after W | 23 / 23 |
| aligned-1 | after W | 4 |
| aligned-2 | before I | 108 |
| aligned-3 | before I / after I | 74 / 37 |
| nonaligned | after I | 14 |

这些事件说明取消入口，不能定位哪个外部程序或用户操作引发了失活。用户明确回复桌面可空闲约两分钟后，另建 `idle-confirmed/` 固定执行同一套16进程计划，全部完成；**不是覆盖首轮失败或将成功补跑替换失败**，也不是已证明原取消由用户导致。两轮各自 order、invocation、raw/core、summary、日志和分析完整保留。

首轮所有实际段的收尾摘要如下；数值为 committed 的 Release→GUI ms，“取消(n)”保留实际输入数，“未执行”不计完成：

| 场景/段 | before | after |
| --- | --- | --- |
| aligned-1 I | 384.145 | 16.555 |
| aligned-1 W | 380.997 | 取消(4) |
| aligned-2 I | 取消(108) | 38.606 |
| aligned-2 W | 未执行 | 50.536 |
| aligned-3 I | 取消(74) | 取消(37) |
| aligned-3 W | 未执行 | 未执行 |
| pattern I | 394.646 | 取消(64) |
| pattern W | 413.551 | 未执行 |
| small I | 54.059 | 42.855 |
| small W | 取消(23) | 取消(23) |
| nonaligned I | 424.050 | 取消(14) |
| nonaligned W | 425.688 | 未执行 |
| group-fallback I | 698.208 | 715.154 |
| group-fallback W | 696.119 | 693.426 |
| diagnostics-off I | 377.201 | 45.665 |
| diagnostics-off W | 385.582 | 34.262 |

本轮 Qt 组合专项失败在 `ui/tests/transform_tests.cpp:595`：`!(pendingMoved=capture()).isNull() && white(pendingMoved,{100,1080}) && red(pendingMoved,{800,1080})`。它位于**未准备移动的按住预览、最终 COMMIT 之前**，不同于 C1 历史后续 moved3 采样断言。原日志没有失败时的具体像素值/取消来源，不能从位置推断原因。限定一次准确 before 同三函数顺序、一轮 after 该函数单独：均通过；未改夹具/断言，没有无限重复到绿。结论是**有限复测未再出现，原失败未归因**，并未证明无回归，也未声称 Qt/环境背锅。待审查/下一步只能补该状态的有界证据，不在本轮顺手修预览策略。

日志：`native-regressions/test.txt`、`native-baseline-control/test.txt`、`native-optimized-standalone/test.txt`。三函数为 prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame、complex4kLayerMoveRestoresFullFramesAndHistory、compoundLayerMovesKeepResidentSources，完全未修改测试源码。before/after transform EXE 摘要分别 `272095d710b60b09826c0bbf162634bff25578a8e7ebef30359205872896034a` / `406e21a0c98774fd2fb81ff121b8251326aaa2e1f3b204fcafed16ca55052c47`。

C1 原像素失败/两次历史取消、C2-A 探索抓图崩溃继续在原报告和证据中保留；本轮没有宣称修复。此次没有出现新的进程崩溃。

### 空闲确认轮：全部每次前后数据

下列箭头均 before→after，S2 aligned-1/2/3 前后交替、每侧三独立进程；其余每侧一进程有限代表性对照。I 与 W 不混合。每段尾部/最终任务 N=1，因此直接列值，不对三次首次操作夸大 p95。后两个表的分布来自120个移动样本或119个间隔、各自实际心跳数，不是尾部的分位数。

| 场景/段 | Release→GUI ms | execute ms | compose/LOD/blit ms（内含） |
| --- | ---: | ---: | ---: |
| aligned-1 I | 376.699 → 42.612 | 350.989 → 8.175 | 348.849 → 5.770 |
| aligned-1 W | 386.996 → 20.507 | 354.560 → 7.556 | 352.572 → 5.122 |
| aligned-2 I | 379.523 → 24.567 | 351.324 → 7.922 | 349.030 → 5.562 |
| aligned-2 W | 381.265 → 49.906 | 346.332 → 7.849 | 344.302 → 5.347 |
| aligned-3 I | 385.017 → 23.633 | 359.347 → 7.679 | 357.257 → 5.518 |
| aligned-3 W | 364.373 → 31.136 | 345.133 → 7.848 | 343.030 → 5.747 |
| pattern I | 371.020 → 31.528 | 347.052 → 7.660 | 344.758 → 5.467 |
| pattern W | 363.864 → 33.270 | 346.672 → 7.671 | 344.622 → 5.297 |
| small I | 48.926 → 42.362 | 31.976 → 12.489 | 31.746 → 12.004 |
| small W | 43.191 → 48.892 | 31.680 → 12.855 | 30.515 → 12.149 |
| nonaligned I | 430.236 → 400.994 | 409.126 → 391.758 | 406.896 → 389.385 |
| nonaligned W | 426.993 → 429.417 | 411.440 → 413.185 | 408.865 → 410.696 |
| group-fallback I | 713.407 → 691.072 | 688.313 → 665.150 | 686.176 → 663.161 |
| group-fallback W | 675.582 → 680.758 | 658.503 → 653.754 | 656.436 → 651.678 |
| diagnostics-off I | 380.499 → 35.795 | 未测 → 未测 | 未测 → 未测 |
| diagnostics-off W | 360.881 → 34.796 | 未测 → 未测 | 未测 → 未测 |

| 场景/段 | Press µs | 首 Move ms | 持续移动 ms | 间隔 p50/p95/max ms | 最终节奏延后 ms |
| --- | ---: | ---: | ---: | --- | ---: |
| aligned-1 I | 129.300 → 105.000 | 8.402 → 8.412 | 951.012 → 951.938 | 7.999/8.493/8.984 → 8.001/8.453/8.637 | -0.716 → 0.244 |
| aligned-1 W | 93.900 → 113.500 | 78.017 → 88.535 | 1218.204 → 1282.274 | 12.505/17.060/33.345 → 13.466/16.847/30.377 | 336.127 → 410.696 |
| aligned-2 I | 108.900 → 102.000 | 8.604 → 7.889 | 951.173 → 951.791 | 7.999/8.446/8.887 → 7.992/8.603/8.939 | -0.331 → -0.422 |
| aligned-2 W | 96.100 → 95.600 | 70.805 → 104.372 | 1187.133 → 1191.812 | 11.928/16.747/33.244 → 11.757/16.790/33.409 | 297.842 → 336.089 |
| aligned-3 I | 111.000 → 110.900 | 7.433 → 7.540 | 952.748 → 952.715 | 7.995/8.608/9.057 → 8.001/8.492/8.622 | 0.070 → 0.144 |
| aligned-3 W | 82.700 → 114.000 | 102.499 → 90.051 | 1314.913 → 1270.555 | 13.065/17.235/44.018 → 12.751/16.782/33.057 | 457.329 → 400.491 |
| pattern I | 122.300 → 103.700 | 8.409 → 8.685 | 951.467 → 951.448 | 7.998/8.236/8.581 → 8.000/8.489/8.851 | -0.247 → 0.030 |
| pattern W | 91.700 → 95.900 | 106.438 → 96.910 | 1281.807 → 1216.180 | 13.557/17.177/33.345 → 12.995/16.726/33.096 | 428.154 → 352.994 |
| small I | 95.600 → 120.200 | 7.399 → 7.999 | 952.795 → 952.787 | 8.008/8.293/9.024 → 8.002/8.585/8.743 | 0.098 → 0.665 |
| small W | 87.400 → 89.600 | 124.703 → 93.750 | 1273.906 → 1314.975 | 13.138/16.910/33.471 → 13.467/16.740/32.586 | 438.521 → 448.635 |
| nonaligned I | 101.200 → 111.700 | 7.523 → 8.919 | 952.936 → 952.077 | 7.999/8.994/9.037 → 8.009/9.075/9.425 | 0.358 → 0.885 |
| nonaligned W | 99.900 → 85.800 | 70.829 → 97.619 | 1219.684 → 1222.397 | 12.357/17.528/31.687 → 12.130/16.936/33.200 | 330.413 → 359.930 |
| group-fallback I | 101.900 → 119.700 | 8.546 → 8.316 | 951.423 → 951.170 | 7.997/8.982/9.096 → 7.992/8.527/9.027 | -0.133 → -0.634 |
| group-fallback W | 94.100 → 98.300 | 79.190 → 104.671 | 1211.872 → 1311.397 | 11.852/16.949/31.520 → 13.504/16.907/33.405 | 330.968 → 455.970 |
| diagnostics-off I | 140.600 → 110.200 | 7.425 → 8.570 | 952.709 → 951.182 | 8.006/8.783/10.242 → 7.998/8.760/9.225 | -0.006 → -0.358 |
| diagnostics-off W | 84.600 → 83.100 | 70.772 → 92.227 | 1289.608 → 1223.153 | 14.022/16.759/33.278 → 10.771/16.755/47.358 | 400.296 → 355.296 |

| 场景/段 | sendEvent n | 同步 p50/p95/max µs | 心跳 n | 心跳 p50/p95/max ms |
| --- | --- | --- | --- | --- |
| aligned-1 I | 120 → 120 | 26.400/43.500/61.100 → 31.500/43.800/60.900 | 166 → 125 | 8.000/8.457/8.986 → 8.009/8.422/8.636 |
| aligned-1 W | 120 → 120 | 20.400/40.700/56.900 → 20.400/37.600/90.100 | 169 → 124 | 8.029/16.826/78.040 → 12.940/16.843/88.603 |
| aligned-2 I | 120 → 120 | 26.300/36.400/67.900 → 28.300/40.300/57.700 | 167 → 123 | 7.999/8.388/8.886 → 8.003/8.493/8.984 |
| aligned-2 W | 120 → 120 | 17.200/36.500/162.200 → 24.300/42.900/57.400 | 166 → 124 | 8.015/16.731/70.887 → 12.042/16.829/104.393 |
| aligned-3 I | 120 → 120 | 29.500/40.100/64.900 → 24.800/39.200/62.600 | 168 → 122 | 7.995/8.471/9.002 → 7.997/8.454/8.572 |
| aligned-3 W | 120 → 120 | 20.200/43.100/70.300 → 21.900/42.700/92.900 | 166 → 123 | 8.036/16.753/102.567 → 12.768/16.869/90.077 |
| pattern I | 120 → 120 | 29.500/43.200/47.700 → 26.700/39.200/61.900 | 166 → 123 | 7.998/8.212/8.641 → 7.999/8.536/8.850 |
| pattern W | 120 → 120 | 20.100/39.300/62.000 → 20.900/38.800/51.000 | 167 → 123 | 8.287/16.838/106.455 → 12.996/16.736/96.930 |
| small I | 120 → 120 | 24.700/38.700/63.000 → 27.300/42.500/49.400 | 126 → 125 | 8.000/8.321/9.010 → 8.001/8.586/8.724 |
| small W | 120 → 120 | 21.900/43.500/72.900 → 26.700/43.200/55.600 | 131 → 130 | 12.493/16.910/124.802 → 12.869/16.799/93.780 |
| nonaligned I | 120 → 120 | 23.300/35.300/54.100 → 27.500/41.100/60.400 | 173 → 170 | 8.002/8.964/9.001 → 7.995/9.037/9.424 |
| nonaligned W | 120 → 120 | 21.200/40.800/54.800 → 23.500/44.100/64.300 | 172 → 174 | 8.035/17.045/70.919 → 8.022/16.748/97.638 |
| group-fallback I | 120 → 120 | 26.400/42.100/92.000 → 27.200/46.400/56.600 | 209 → 206 | 8.005/8.697/9.098 → 7.999/8.436/9.116 |
| group-fallback W | 120 → 120 | 19.300/35.100/44.900 → 24.100/42.000/68.800 | 203 → 210 | 8.008/16.723/79.213 → 8.057/16.717/104.697 |
| diagnostics-off I | 120 → 120 | 31.700/46.500/73.400 → 23.100/33.400/88.600 | 167 → 124 | 8.007/8.543/10.304 → 7.993/8.582/9.231 |
| diagnostics-off W | 120 → 120 | 20.700/38.700/49.400 → 23.000/42.200/468.300 | 168 → 125 | 8.074/16.709/70.787 → 10.772/16.782/92.299 |

| 场景/段 | 资格/映射 ms（后） | 命中/复用/重建（后） | reason（后） | 缓存项（前→后） | retained_bytes（前→后） |
| --- | ---: | --- | --- | --- | --- |
| aligned-1 I | 1.641 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| aligned-1 W | 1.544 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| aligned-2 I | 1.593 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| aligned-2 W | 1.666 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| aligned-3 I | 1.557 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| aligned-3 W | 1.464 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| pattern I | 1.599 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| pattern W | 1.622 | 0/3596/500 | 1 | 4096 → 4096 | 5529792 → 5628096 |
| small I | 0.129 | 0/140/116 | 1 | 256 → 256 | 5259456 → 5265600 |
| small W | 0.623 | 0/140/116 | 1 | 256 → 256 | 5259456 → 5265600 |
| nonaligned I | 1.544 | 0/0/4096 | 6 | 4096 → 4096 | 5698576 → 5796880 |
| nonaligned W | 1.432 | 0/0/4096 | 6 | 4096 → 4096 | 5698576 → 5796880 |
| group-fallback I | 1.462 | 0/0/4096 | 4 | 4096 → 4096 | 5529984 → 5628288 |
| group-fallback W | 1.510 | 0/0/4096 | 4 | 4096 → 4096 | 5529984 → 5628288 |

所有开启诊断的 before 最终任务原坐标 hit=0、平移复用=0；大图4096次重建，小图256次。after aligned/pattern 3596=58×62 项复用、新露出500项重建；小图140=10×14项复用、116项重建。原坐标 hits 与首次消费 translated 条目分开计数，remapped 候选本轮等于实际 translations，不将复用写成普通命中。非对齐 reason=6、S3 reason=4，均0复用4096重建；没有扩大 S3 支持范围。对应正常帧 source_tiles=4096（小图256），本轮目标任务无分页读取/写入。

资格/映射是 setup 内部合计；reason=6/4 时也包含清理原旧缓存，不是纯资格计算。before 的新增 translation_ns=0/reason=0 表示旧实现未分解，不是证明原清理零开销。诊断关闭段没有核心阶段或缓存计数，用“未测”，不能补零。两侧关闭诊断各一进程只作少量扰动观察，不声称诊断零开销。

小图 execute 降低，但 W 的 GUI 收尾 43.191→48.892ms，不能说小图整体更快。非对齐 I 有波动性较快而 W 略慢，S3 同样混合波动；有限对照没有证明它们优化，也没有稳定退化的因果证据。BEGIN 后首 Move 的 W 仍约71–107ms，持续发送约1.19–1.31s、明显偏离名义8ms节奏；原先的常驻开始延迟未修。I 持续约951–953ms，产品没有把被省掉的数百毫秒工作搬到按下或拖动的新阶段；但不能由这些小样本宣称所有阶段绝无扰动。

### 复现命令与证据

在已激活的 MSVC x64/既有 Qt PATH 下，独立构建目录执行（无环境升级）：

```powershell
cargo test --manifest-path core/Cargo.toml -p paint-render --release --locked --lib --test cache --test translation
cargo fmt --manifest-path core/Cargo.toml --package paint-render --package paint-ffi -- --check
cargo clippy --manifest-path core/Cargo.toml -p paint-render --release --locked --lib -- -D warnings
Push-Location tools
python -m unittest test_measure_layer_move test_analyze_move_completion
Pop-Location
cmake --build build --config Release --target qt_layer_move_baseline qt_transform_tests drawverse_runtime

# 每条命令使用不存在的新输出目录；before 在独立工作树用自己的 EXE/Cargo target
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2b/new-s2 --scenes 2 --repeats 1 --delta 384 128 --trace --core-trace
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2b/new-pattern --scenes 2 --repeats 1 --pattern --delta 384 128 --trace --core-trace
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2b/new-nonaligned --scenes 2 --repeats 1 --delta 385 129 --trace --core-trace
# S1/S3 使用 --scenes 1 / 3；关闭诊断不传 --trace --core-trace
python tools/analyze_move_completion.py artifacts/issue-2-main-c2b/new-s2 artifacts/issue-2-main-c2b/new-s2-analysis
```

本轮证据根目录为 `artifacts/issue-2-main-c2b/exact-merged-20261023/`（忽略，不提交）。首轮 `all-runs.json`/`analysis/` 与后轮 `idle-confirmed/analysis/verified-runs.json`、`tables.md` 分开。`run_exact_pairs.py`/`order-*.json` 保留实际命令、固定顺序及每次退出码；每次 invocation 保留 SHA/参数/DLL 摘要，raw/core 保存全部输入、准确任务/帧、终态和原始有界记录。可用本地 `audit_idle.py` 重算核对32终态/16PID/完整像素配对/实际适配器/就绪状态/溢出。未重跑全量检查、旧矩阵或新增 CI。

### 完整 Release 交付与停止

新运行包：`E:/Git/DrawVerse-local-build/artifacts/issue-2-main-c2b/exact-merged-20261023/runtime/`，1348 文件，含 drawverse.exe、所需 Qt DLL/QML/platforms、LICENSE、BUILD.json、SHA256.json 和既有隔离启动脚本；不是一个缺 DLL 的 EXE。保留所有旧 B1/B2/guarded 包。沿用本机已安装的 MSVC runtime，没有验证任意干净机器的可移植安装。主程序 SHA256：`419b58f724242412f5a491bb2f77026d55e3dcec188a1e7cc2720331a31795f8`，产品提交 `1e50b39e...`。

```powershell
powershell -ExecutionPolicy Bypass -File 'E:/Git/DrawVerse-local-build/artifacts/issue-2-main-c2b/exact-merged-20261023/runtime/Start-DrawVerse.ps1'
```

启动脚本在包内新建 exclusive session/profile/temp，不覆盖用户 DrawVerse.ini、工作区或绘画。默认关闭诊断。本轮移除 SDK PATH/QT plugin 环境后使用包内依赖进行隔离 `--preview` 冒烟：退出0，生成157385B预览，检查三条实际笔迹；这是既有预览契约冒烟，不是完整人工功能验收或延迟测量。

已证实：受限资格下真正减少合成/LOD工作、独立精确参考完整像素一致、原正常帧与历史屏障保持。未支持：S3组/链接蒙版、非对齐任意拖动、非均匀固定背景/上层等；均回退。未验收：学生真实作品/笔刷、实体数位板真实手感、肉眼顺滑、物理输入到显示延迟和峰值RSS。不会据此称“图层移动整体不卡了”。本轮最需要补的审查证据是上述未归因 pendingMoved 失败时的准确预览/输入状态，而不是继续扩大快路径；不自动实施新的优化。

### C2-B-R 合并前审查（2026-10-23，追加记录）

**合并建议：UNRESOLVED。** 完整缓存审查未发现需要修改的资格/取消/像素正确性漏洞。本轮在准确未优化 before 捕获了一次目标失败，可解释为测试目标输入已被后续非计划 MouseMove 改变；还修正了测试仅凭两点颜色不能核对目标位移的观察缺口。但历史 after pendingMoved 失败没有这些字段，不能将新原因套用到历史失败，也不能仅以第二轮通过改为 READY。没有发现可确证的缓存新回归，故不标 BLOCKED；仍不建议现在合并。

#### 审查范围和版本

起点 `55cc2ea89f46f879ef28b2c14fd1b1776028061e`，fetch origin/upstream 后均与已知锚点一致，upstream/develop 仍为 `9462f84c10b34daf97296416df41d148468d3475`。审查的是 **9462f84c..55cc2ea 的全部产品差异**，含 merge 保留的 guarded 实现，而非最后一项文档提交。原三份完整日志及目标函数全部读取，关键输出另核对；没有重写旧分支、重做合并或操作上游工作区。

| 本轮提交 | 内容 |
| --- | --- |
| `b17d590ba36469be4c8f21beb2981de3d57a246f` | 目标测试的默认关闭现场记录；PaintCoreClient 增加 GUI 线程按需只读 moveObservation，未进入正常调用路径 |
| `b4017d146894ca868b704750637da010028d7031` | 测试增加已接纳目标上下文核对与确定性反例；区分“出现过像素匹配”和“整项断言通过” |
| 对照 `db2108f57f8714208245f777a56e250c83710f40` / `41e749d70fccca64d8507673fa6d620da81e51d0` | 在原独立 before `c30ee4e...` 上分别应用完全相同两项观测/测试增量；没有产品复用快路径 |

本节所在收尾提交只追加文档。缓存/呈现算法、Rust 源码与原 after `1e50b39e...` 相同，原 before 算法仍为准确合并后版本；本轮没有更改 C ABI、锁文件、配置格式、依赖、取消/预热/线程/输入合并或质量。两侧仍各自独立 CMake build/Cargo target，复用 SDK。逐次 invocation 记录准确源码、二进制摘要；每轮两侧的三个变更文件 Git 规范化摘要逐一一致。

#### 设计承诺与实现/证据逐项核对

| 审查项 | 实际代码位置与结论 | 已有精确验证 |
| --- | --- | --- |
| 完整合成贡献的资格 | `paint-render/src/translation.rs::certificate` 遍历**所有层**，拒绝 group/mask/clipped/parent!=0/非Normal；唯一显式栅格且 white_extent=0，固定层只允许透明或 offset=0、white_extent=文档尺寸的隐式白；不是由 S2 夹具保证 | patterned_signed_moves... 的白/透明/非均匀背景组合；fixed_nonuniform_upper_layer... 的固定上层反例；groups_linked_and_fixed_masks... |
| 层配置完整性 | `lib.rs::LayerConfiguration` / `render` 编码顺序、ID、blend、offset、seed、parent/group/mask/clip/white/visible/opacity/fill；`Cache::reconfigure` 只接受恰好一个差异，克隆旧项仅替换 offset 后必须完全相等，并匹配证书层 | non_aligned_special_stacks...、limited_budget_and_layer_order...、cold_evicted_edited...；链接状态组合本身已被资格拒绝，不是漏过蒙版贡献 |
| 证书时效与文档身份 | `Cache::mip` 仅在实际构造 Entry 时盖 translation_layer；原坐标命中不重新盖证。当前 certificate 只用于候选，旧项还须有同证；同尺寸/同layer ID并不足以命中 | coarse_lod_and_same_size_document_replacement...；源编辑、冷/受限缓存和后续绘画/undo/redo测试 |
| 不可变源与固定贡献 | `reconfigure` / `mip` 比较所有显式 Source 的长度、顺序、Weak分配身份及有效opacity。Weak保留旧分配身份避免地址ABA；`paint-core/src/pixels/tile.rs::Tile::edit_private` 在修改前 Arc::make_mut，使旧 Weak 失效。固定无显式瓦片的贡献由配置/均匀资格约束 | weak_cache_identity_detects_mid_stroke_writes_without_retaining_pixels；edited_source_phase...、actual_translation_counts... |
| 对齐/相位/边界 | `reconfigure` 相对**当前**configuration，用 i64差值和实际TILE_SIZE取模；`full` 以u64检查旧/新完整瓦片，同维度/level/format、LOD≤TILE_SIZE.ilog2；目标加法/转换checked，缺项/新露出/部分边缘/负向越界拒绝 | 两格式/LOD0、2、6，非64文档、非零原相位、平移视口、(383,127)/(1,0)、正负/返回；独立 CpuRenderer 完整输出严格相等 |
| 原精确回退 | 资格错误清空旧项并更新configuration；原坐标源不符则移除该项，执行原合成/LOD/blit；不改变offset或像素参考 | 非均匀背景/上层、特殊混合、组和两类蒙版、不对齐的实际计数/像素一致 |
| 映射与资源 | `reconfigure` 使用独立新表， checked平移是单射，保留level/format且不原地覆盖；移动 Entry/Mip Arc，不增加源图强引用 | limited_budget...、原坐标hit/translation/miss生命周期断言 |
| 取消和再次使用 | qualification前/后不动旧表；take之后至commit前取消留下空表/旧配置，commit后仅有效新表；Mutex串行持有，重建取消不返回部分帧 | translation_tests.rs 一个函数六个确定性时序，随后连续/返回正常渲染逐元素比对；不是靠随机重跑 |
| 预算/逻辑计账 | `Entry::bytes` 包含新增Entry元数据；`prune`/`reconfigure`重新求和，移除/插入增减；保留预算不提高。临时表按原条目数有界，源仅Weak，Mip无像素复制 | retained_bytes求和/受限预算断言；没有新增峰值RSS实验，也不将逻辑量当进程总内存 |

相关 `lib.rs` 入口：Cache::prune（189）、Cache::mip（206）、Entry盖证/计账（403起）、CachedCpuRenderer/CpuRenderer::render（504/517）、普通render（588，configuration/资格从699起）；`translation.rs` certificate（6）、full（65）、reconfigure（70）。行号对应本节缓存代码未变的版本，函数名是定位主依据。未发现具体新增核心覆盖缺口，因此复用原17函数和六取消时序，不重跑整包或性能矩阵，也不为覆盖率扩大资格。

**调用范围不是“仅在COMMIT后”。** `paint-ffi/src/engine/session.rs::Engine` 为各view持有 CachedCpuRenderer，正常初始帧、设置后的正常帧、撤销恢复、提交/取消后的正常帧都可进入2143/2209的普通renderer；任意这样的调用都必须满足同一资格。`Engine::prepare_layer_move`（967起）调用 `liquify_api::move_preview_assets_cancellable`；当前 sampled preparation 使用 `render_sampled_preview`，不使用该瓦片缓存。`document/liquify_api.rs::encode_preview_assets` 的非sampled支路也会新建 CachedCpuRenderer，但新实例没有旧项，不能产生平移复用。

对本目标**实际按住阶段**：session.rs 2124起在 index<2、preview_layer=0、layer_move_active 时选择 `render_interactive`→`render_sampled_preview`，不调用普通缓存。不能只依据代码的预期，已以本轮各次 BEGIN/UPDATE 的 sequence/generation 对应 task.enqueue(value=1)、view0/1及task身份核对；没有跨时钟相减。其他视口/在途旧正常任务仍可能并行调用普通renderer，不能笼统说“按住期间整个进程不可能运行缓存”。夹具自身为 PassThrough组+链接蒙版，普通支路也不满足平移资格；after 的相应正常帧记录 reason=4、translations=0，初次/未变配置则按cold/unchanged分类。此证据缩小本轮失败的疑点，不能反推缺现场的历史失败一定与优化无关。

#### 原断言到底保证什么

夹具是3840×2160白底上满幅红层，加链接黑色蒙版斑（2000.5,1080.5，半径90），再放入PassThrough组，选中子层。原生窗口1024×720、canvas同尺寸、DPR=1、zoom=0.25、document origin=(32,90)。从文档(1200,1080)→(1584,1080)，实际窗口坐标(332,360)→(428,360)，独立期望整数位移=(384,0)。

白点文档(100,1080)→local/image(57,360)，预期来自新露出白底；红点(800,1080)→(232,360)，预期来自移动后源x=416的红色区域，远离蒙版斑。原阈值 white: r/g/b>230；red: r>180且g/b<70，原整体AND、坐标映射及阈值全部保留。

`layerMoveActive()` 在本地 BEGIN 排队后立即为true，不保证BEGIN/UPDATE已接纳，不保证对应帧到GUI，更不保证异步grab已使用那一帧。原QTRY像素条件会继续重试，但只看两点不能证明目标384已接纳；且颜色在不相关位移/较旧抓图上也可能成立。这是观测契约缺口，不是已证明的产品停更。

#### 新现场：一次有证据的新失败，不能覆盖旧失败

首轮严格执行 before组合→after组合→before单独→after单独各一次。before组合目标失败，其余三次目标通过；组合中其他12功能行仍通过。现场记录显示：

- BEGIN sequence=13，未准备；随后测试计划的Move应为(428,360)，但同窗口/画布紧接着收到未在该测试轨迹中请求的Move，例如(228,293)。按原逆变换：((228−332)/0.25,(293−360)/0.25)=**(−416,−268)**；after-original-mouse-move checkpoint已是该值。
- `move.submit` sequence=14 的UPDATE值确为(−416,−268)，核心同sequence提交/接纳/应用，有对应interactive任务。之后仍有连续变化的输入、位移和新revision/frame，不是证据显示一直卡在同一预览。source=0 / device=1 本身不能区分 Qt合成和OS事件，因此只称“非计划输入”，未判定物理设备、源程序或用户操作。
- 同一张首次失败图为1024×720、QImage format=18，两个采样均在界内、RGBA都是(255,0,0,255)：white=false、red=true，空图=false。白点不满足本来就要求的384目标。两点不是分别来自不同截图。
- 记录的抓图#49曾出现 white=(255,255,255,255)、red=(255,0,0,255)，旧像素AND为true；同时GUI请求delta=(1880,56)、dirty=true，已接纳owner offset=(1848,72)。**不能由此说这张图恰按1880渲染**：其精确GPU帧身份未测，但足以反驳“两点匹配即证明当前目标384正确”。最后#51为white/white，红点也失败。
- 无产品错误、无空图或grab超时；本次观察到的目标阶段没有 ApplicationDeactivate/WindowDeactivate/Ungrab 取消，不能标D。结束时断言失败、move仍active，未执行该测试后面的正常Escape/COMMIT部分，不能把该目标功能行记通过。

分类：本轮这一次是 **B：输入夹具/观察条件不满足（非计划输入）**，并且发生在未优化基线；没有证明基线产品缺陷C，也不能因此排除历史A。历史after失败仍为 **E：现场字段不足、继续未归因**。C1 moved3失败、C2-A探索抓图崩溃、原八次ApplicationDeactivate各保持原边界，未合并归因。

#### 局部测试修正与可控反例

没有修改产品缓存或预览策略。`PendingMoveEvidence::acceptedContext` 在**原颜色AND之外增加更强核对**：预期generation、owner、undoDepth和逆变换得到的实际目标delta；active且非starting/closing/dirty；UPDATE已完成（completedSequence≥sequence）；owner元数据offset吻合；GUI view0帧generation/revision与当前状态一致。没有增加超时/sleep、跳过按住阶段或屏蔽失焦/真实鼠标。输入被改变时仍会失败，不将它吞掉或改skip。

确定性回归 `pendingMoveObservationRejectsUnrelatedState`（1功能函数）以记录的反例值检查旧颜色匹配不能替代目标上下文：合法状态接受；wrong dx/dy、starting/closing/dirty/inactive、未完成sequence、换generation、改变history、产品错误、旧frame revision、错误owner offset共12项拒绝。原两个RGBA标准仍在同一张真实grab上执行；初始红/红或空图仍不能通过，GUI帧停在旧revision也不能通过。新条件只是GUI端的必要关联，**不是grab的精确render-frame回执或全GPU像素证明**；稀疏颜色点与渲染侧帧归属的局限保留，不能拿最终getter称肉眼无停更。

新增记录 `ui/tests/PendingMoveEvidence.h` 仅在 `DRAWVERSE_PENDING_MOVE_EVIDENCE` 指向已有新空输出目录时启用；最多256 captures/checkpoints/input行，各自溢出计数，原InteractionTrace仍有自身容量/溢出。仅观察本应用目标窗口/画布的鼠标与生命周期事件，不记录文本或系统键盘。截图来自原capture调用，没有额外截图；最多持有first/last failure及success三张图，结束后才写JSON/PNG。request、ready信号、wait返回、断言状态分别记录，均为GUI线程状态，明确不将ready时的getter认作图像帧身份。

每次grab串行，QSharedPointer在原5000ms等待内保持结果；ready回调有QObject上下文并由scope guard在返回前断开，所有捕获栈引用都仍有效；不留重叠grab或退出后悬空回调。QPointer检测对象存活，observer先于window/client析构，失败返回也执行RAII导出。未跨线程读取GUI对象。首轮字段 `pending_succeeded` 只是“至少一次像素AND匹配”，**不表示Qt断言通过**（before组合就是反例）；第二提交改为any_pixel_match与显式pending_assertion_passed分开，统计始终以Qt结果/通过检查点为准，没有错误计作通过。

#### 有限对照结果与保留证据

第一轮出现了上述可检验线索，故只追加第二轮，验证更强的目标状态核对；仍各组一次，不再进行第三轮。每轮顺序固定为before组合、after组合、before单独、after单独；表按目录名列出。全部日志实际创建D3D11并使用AMD 1002:1638，DPR=1/DPI=96；应用请求auto、报告实际启用wintab，本轮输入为Qt合成鼠标，不能将后端选择当实体驱动验收。没有切GPU、请求用户暂停工作或额外抢焦点。8进程退出码为第一轮before组合1、其余0；无崩溃、失活/失抓意外取消、进程超时或诊断溢出，成功函数内原定Escape取消保持。进程时长、QTRY/抓图等待不是处理/显示延迟。

| 轮次/版本/方式 | 测试 HEAD | EXE SHA256 | 功能 pass/fail | 抓图次数 | 目标断言 |
| --- | --- | --- | ---: | ---: | --- |
| round-1-after-combo | `b17d590ba36469be4c8f21beb2981de3d57a246f` | `71210ae02f993dcc834a7378b43dd8d9f24cef00daebfa249e2a40f9eb22c838` | 13/0 | 7 | 通过 |
| round-1-after-single | `b17d590ba36469be4c8f21beb2981de3d57a246f` | `71210ae02f993dcc834a7378b43dd8d9f24cef00daebfa249e2a40f9eb22c838` | 1/0 | 6 | 通过 |
| round-1-before-combo | `db2108f57f8714208245f777a56e250c83710f40` | `4e64d786c82ea025c197dcd86d4ff6b4d40a730dd1dbec57b8e051d8e48fccd4` | 12/1 | 47 | 失败，保留现场 |
| round-1-before-single | `db2108f57f8714208245f777a56e250c83710f40` | `4e64d786c82ea025c197dcd86d4ff6b4d40a730dd1dbec57b8e051d8e48fccd4` | 1/0 | 6 | 通过 |
| round-2-after-combo | `b4017d146894ca868b704750637da010028d7031` | `cc439e1cf5aba66d4fc95aacd3cb1fefcd34254c13bb3a01af1db3f73e85c068` | 13/0 | 5 | 通过 |
| round-2-after-single | `b4017d146894ca868b704750637da010028d7031` | `cc439e1cf5aba66d4fc95aacd3cb1fefcd34254c13bb3a01af1db3f73e85c068` | 1/0 | 6 | 通过 |
| round-2-before-combo | `41e749d70fccca64d8507673fa6d620da81e51d0` | `8762681d62ce3f431cc8d8d38a07d30cb4685c5bb86f0a6c4eb0df497c2d0124` | 13/0 | 6 | 通过 |
| round-2-before-single | `41e749d70fccca64d8507673fa6d620da81e51d0` | `8762681d62ce3f431cc8d8d38a07d30cb4685c5bb86f0a6c4eb0df497c2d0124` | 1/0 | 6 | 通过 |

组合为3功能函数/13功能数据行；单独为1功能行。Qt每进程init/cleanup各一项已扣除。首轮27功能行执行通过/1失败；第二轮28通过/0失败；这是重复执行数，不是55个独立新用例。无窗口确定性回归另1函数通过，12反例不算12功能函数。未修改核心，复用原17函数/六取消时序、原FFI专项与原测量表，不重跑核心/性能全矩阵。只增量构建两侧qt_transform_tests和C头检查，均通过；没有环境/依赖升级，也没有新性能结论。

证据独立放 `artifacts/issue-2-main-c2b-review/`，忽略且不提交：各round目录含invocation（准确HEAD/EXE/源码摘要）、test.txt/qt.log、core.json、pending-evidence.json及三种原图；round-1/2-order.json保留实际PID/退出码。`verified-review.json`核对相同观测源、实际后端、每段任务路径和功能结果；`review-product-diff.patch`保存完整审查差异，`evidence-sha256.json`记录现场文件摘要。原exact-merged及全部旧失败未覆盖。

启用方式（只对这一个专项，输出目录需新建；不设置该变量即关闭现场记录）：

```powershell
# 已有 MSVC/Qt 环境，使用各工作树自己的build和Cargo target
cmake --build build --config Release --target qt_transform_tests -j 2
$reviewOut = Join-Path $PWD 'artifacts/issue-2-main-c2b-review/new-run'
New-Item -ItemType Directory -Path $reviewOut -ErrorAction Stop
$env:DRAWVERSE_PENDING_MOVE_EVIDENCE=$reviewOut
$env:DRAWVERSE_MOVE_COMPLETION_TRACE=Join-Path $reviewOut 'core.json'
$env:QT_QPA_PLATFORM='windows'; $env:QT_QUICK_BACKEND='rhi'; $env:QSG_RHI_BACKEND='d3d11'
& ./build/bin/Release/qt_transform_tests.exe prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame -o "$reviewOut/test.txt,txt"
Remove-Item Env:DRAWVERSE_PENDING_MOVE_EVIDENCE,Env:DRAWVERSE_MOVE_COMPLETION_TRACE
# 无窗口确定性状态关联回归
& ./build/bin/Release/qt_transform_tests.exe pendingMoveObservationRejectsUnrelatedState
```

未更新运行包：只有测试、按需只读观测和文档改变，原完整Release包/产品SHA `1e50b39e...` 及二进制摘要继续保留。未创建PR、合并、关闭Issue或开展新优化/实体/RSS实验。合并仍缺的具体证据是：历史失败是否在**无非计划输入、目标384已接纳、无合法取消**时仍出现，以及该失败grab实际采用的渲染帧/路径；若再次发生，必须用现场记录分离这些条件，不以更多通过样本代替。当前保留UNRESOLVED，不要求用户现在配合设备或暂停工作。


### 当前预览契约验证与合并判定（2026-10-23，独立追加）

**当前建议：READY FOR REVIEW。** 当前 after 在有效计划输入、稳定目标状态及同一次 grab 的 render 采用身份关联下，通过未准备移动的按住预览和原三函数回归。缓存审查沿用上一节，没有新增阻塞或本轮有效场景的产品失败。此建议供人工审查决定，不代表已合并、整个 Issue 或实体体验已验收；本轮未创建 PR。

#### 三种状态分别记录

| 状态 | 本轮结论及证据边界 |
| --- | --- |
| 历史 after `native-regressions/test.txt` 的 pendingMoved 失败 | **unresolved**：缺输入/抓图现场，未还原，不推定为本轮发现的任一原因，也不改写成已修复 |
| 上节 before 的非计划输入失败 | 继续按已有记录解释：计划384被其他 MouseMove改成例如(-416,-268)，场景前提不满足；不能据此认定产品像素错误，更不能代替历史after根因 |
| 当前受控验收 | 修正后 before单独、after单独、after三函数组合各一次通过；目标384实际已接纳并稳定显示，具体身份见下表 |

上一节 UNRESOLVED 是上一轮任务的历史建议。本轮按新的验收要求，将历史根因与当前合并建议分开；没有要求证明历史从未存在产品错误，也没有依靠缺失历史现场跳过当前验收。C1历史取消/像素失败、C2-A探索抓图崩溃及最初失活取消仍全部保留原边界。

#### 版本、构建和输入协议

审查起点为 `7fb875c3a7c580b9eff20b0219bf1dbe35c63e59`，工作区干净；fetch origin/upstream 后没有相关新提交，upstream/develop仍为 `9462f84c10b34daf97296416df41d148468d3475`。没有重新审查全部缓存、扩大资格或改动Rust/cache、绘画、预热、取消、线程、采样/质量策略。

| 提交 | 内容 |
| --- | --- |
| `a263536acc44a30e2936492bb47cbabb462996df` | 计划窗口事件、稳定grab协议、默认关闭的单槽render采用观测、确定性反例与设计追加 |
| `447c4020b150a78601e2090224e227e9c450a96f` | 仅修正测试把viewChanged通知误认实际视图变化的条件，并补对照断言；当前已验证代码 |
| before `010e3bb8defa82b74e8895766a29cf70522b6a25` → `42c1d7ce7cf564ce0ce028dae956981f959da4f4` | 在原独立before工作树准确应用相同两项测试/观测增量，不含缓存优化；未重写原历史 |

当前before仍基于原 `c30ee4e...` 产品，after缓存算法仍为原 `1e50b39e...`；各自独立CMake build/Cargo target。修正后的五个公共C++/测试文件的Git规范化SHA256全部相同，各次invocation保留准确HEAD、EXE及源码摘要。SDK/依赖未升级，C头检查和两侧Release增量构建通过；没有改ABI/锁文件/配置格式。

已实际阅读本机 Qt 6.8.3 `include/QtTest/qtestmouse.h`：QWindow mouseEvent经qt_handleMouseEvent后会调用`qApp->processEvents()`（126行）。因此“在QTest助手调用期间收到”不是来源证明。本测试改用已有基准采用的`QCoreApplication::sendEvent(QWindow*, QMouseEvent*)`：每个独立事件对象有计划编号，保存目标窗口、顺序、坐标、按键、modifier及返回accept状态；应用级过滤器只有在目标窗口入口、指针与当前登记的那个事件完全一致时才标为planned。Canvas的后续交付只记delivery，不按source/device或时间猜来源，不重复算作独立计划输入。

目标夹具仍为3840×2160、满幅红色子层+链接蒙版+PassThrough组，窗口/Canvas 1024×720；DPR=1、DPI=96、zoom=0.25、document origin=(32,90)。计划Press=(332,360)、Move=(428,360)，独立逆映射期望=(384,0)，未吸附/改变产品坐标。后续准备后Press/Move/Move/Release同样显式登记为3/4/5/6号事件。事件经真实QWindow和Canvas正常路由；不移动OS光标，不向其他应用注入事件，没有要求用户停工或额外抢焦点。

观察期间其他窗口入口鼠标/笔/滚轮/键事件和生命周期继续正常传播。目标阶段收到非计划输入或实际文档/视图/窗口身份变化即锁存前提失效，不补发目标位置覆盖干扰；不记录文本内容。输入代数、GUI内容代数及render身份代数独立记录，变化后恢复也不会回退代数。

#### 同一次grab的证明规则

`PendingMoveEvidence::associated` 在原12项状态条件之外要求：

1. BEGIN实际sequence与之后完成的目标UPDATE sequence独立记录，不推算“+1”；UPDATE、owner=2、generation=3、delta=(384,0)、undoDepth=5和view0帧revision均吻合。
2. 请求之前目标Canvas节点已经采用对应GUI imageKey（或resident source/revision）。`CanvasPresentationObservation`只在`CanvasItem::updatePaintNode`的Qt同步阶段发布**成功采用**身份，失败/删除路径发布invalid。GUI线程在该同步阶段被Qt阻塞；观测使用与现有节点设置相同的image/region/documentRect快照，不在异步render回调查询client的sequence/frame元数据。单槽互斥保护，没有GPU对象跨线程，没有额外刷新/定时器，普通产品默认无observer、无逐帧锁和分配。
3. 对指定Canvas串行grab，独立编号绑定该结果对象的ready回调；保留request/ready/complete/assertion四份状态。四处的操作、GUI内容与输入代数、目标Canvas/窗口、view/frame/request/revision/imageKey、render采用身份/代数、DPR及视图必须一致。render曾换图后恢复也会因代数变化拒绝。
4. 返回图像cacheKey必须是该次grab实际取得的结果；采样坐标冻结在请求上下文。原white/red标准、两个点及整体AND不变，两点来自同一张图。请求/ready回调和持有结果均在原5000ms完成边界内，作用域退出断开回调；超时后不再启动下一次grab，没有重叠或销毁后的栈回调。

这是**已采用目标节点在稳定区间内、同Canvas的item grab关联**，不是将最新getter重命名为回执，也没有用任意frameSwapped。它不测硬件扫描输出、物理输入到显示延迟或肉眼停更。实际成功均走normal/interactive图像节点，resident采用字段的条件保留但本次目标不以未发生的resident路径冒充验证。

#### 确定性辨别力与一次协议误判

保留`pendingMoveObservationRejectsUnrelatedState`的1功能函数/12个状态反例；新增`pendingMoveGrabAssociationRejectsStaleAndInterruptedEvidence`为1功能函数，含13个关联拒绝断言：旧render imageKey、旧revision、请求端其他sequence及整次记录属于另一sequence、输入/内容/计划代数变化、取消标志、render ABA、换generation/zoom、其他Canvas及错误ready编号。另验证实际单槽发布器的ABA代数、失败invalid，以及新revision/imageKey/sequence已正确接管时能通过。JSON条件测试不是原生渲染替代品，下列原生运行补足这一点。最终两个功能函数通过，init/cleanup不计数。

第一次before单独运行（`before-single/`，尚用a263536协议）失败并保留：只有已登记的Press/Move，没有非计划窗口输入，目标最终是384且两点颜色匹配，但记录器已把同步`viewChanged`通知锁存为scenario_invalid。源码 `CanvasItem::setClient` 的stateChanged连接会在refresh后发viewChanged（约142行），这不代表zoom/origin改变；现场在Press前后均为0.25/(32,90)。这是本轮**测试协议的假拒绝**，不是桌面干扰，也不是产品像素错误。

447c402将判定改为比较实际视图身份（含generation、Canvas/client/window、zoom/origin/size/DPR），不是忽略信号或放宽产品像素条件；增加“revision通知但视图相同”与“实际zoom变化”的确定性对照。这个明确新线索只追加一次必要before验证，after两次此前未运行。首个失败不删除、不当通过：保留256条抓图断言记录及49条溢出计数，trace无溢出；修正后以下三次均无溢出。没有第三/第四轮盲目重跑，没有加sleep、扩大超时、改变采样点/颜色/取消或跳过按住预览。

#### 原生结果（当前协议）

所有运行均为Windows原生可见Release。Qt日志实际创建D3D11 QRhi并选用AMD Radeon(TM) Graphics（1002:1638）；未切换独显或软件后端。Qt输入后端请求auto、实际报告wintab；本轮为Qt合成鼠标，不等于实体手绘板驱动验证。

| 运行/实际HEAD | 功能pass/fail | 按住记录/成功grab编号 | EXE SHA256 |
| --- | ---: | --- | --- |
| 首次before `010e3bb8...`，协议误判保留 | 0/1 | 256保留/无成功，49溢出 | `cddda1a80cd47bde8618fe5da9acef5a7822c2376a1fe5c131191704dea8f5e2` |
| 必要before对照 `42c1d7ce...`，目标单独 | 1/0 | 6 / #8 | `7a21811bedf84e636ee6bcf03e3d5c7db1b5112c7fbac3f91ea3c1e47d5726cc` |
| after `447c4020...`，目标单独 | 1/0 | 7 / #9 | `ed8a2b351f75a4c90c7af988f70551a688e606474109c132e132a24bd4786b03` |
| after `447c4020...`，原三函数组合 | 13/0 | 7 / #9 | 同上 |

三个成功grab均：BEGIN=13、目标UPDATE=14、generation=3、revision=7、owner2 offset=(384,0)、history=5；GUI frame为view0/request4/frame5/revision7。抓图前节点已采用相同imageKey、region=(0,0,3840,2160)，包含两个采样点；request→ready→complete→assertion期间各身份与代数全部一致。白点文档(100,1080)→image(57,360)，RGBA=(255,255,255,255)；红点(800,1080)→(232,360)，RGBA=(255,0,0,255)。两点同图、原阈值通过。

| 成功运行 | GUI/节点imageKey | GUI内容代数 / 输入代数 / render代数 | grab结果imageKey |
| --- | --- | --- | --- |
| before单独 | 73014444033 | 6 / 2 / 3 | 90194313218 |
| after单独 | 81604378625 | 7 / 2 / 3 | 98784247810 |
| after组合 | 90194313217 | 7 / 2 / 3 | 98784247810 |

图像键是各进程本地身份，不做跨进程相等推论；grab结果键与被采用源键不同是正常的独立结果对象。每次完整字段保存在pending-evidence.json，`verify_current.py`逐一断言四阶段一致、同一grab/Canvas及两侧公共源码摘要相同；摘要保存在`verified-current.json`，不仅摘录完成时getter。

修正后的三次进程退出0、无skip、无意外取消/错误/超时/崩溃或诊断溢出；原定Escape回执及history不变仍通过。后续准备纹理复用、松手单历史/完整帧接管/撤销，和组合的复杂蒙版路径、撤销/重做均由原断言实际执行。功能成功数为1+1+13的重复执行，不是15个新增独立函数。没有新的有效场景产品失败；首次测试协议错误与旧历史失败分别保留。

#### 证据、命令与剩余边界

新证据位于忽略目录 `artifacts/issue-2-main-c2b-current-acceptance/`，未提交：

- `before-single/`：首次协议假拒绝，含原图、输入、状态、trace、test.txt、invocation与溢出记录。
- `view-identity-before-single/`、`view-identity-after-single/`、`view-identity-after-combo/`：当前协议三次运行，含同样完整字段及成功图。
- `native-order.json` / `view-identity-native-order.json`保留四次实际进程/退出码；`verified-current.json`、`evidence-sha256.json`、公共patch、构建及确定性日志独立保留。

复现仍用两侧各自build（已有MSVC/Qt环境），先运行两个确定性函数，再用新输出目录启用该测试的本地批量导出：

```powershell
cmake --build build --config Release --target qt_transform_tests -j 2
./build/bin/Release/qt_transform_tests.exe pendingMoveObservationRejectsUnrelatedState pendingMoveGrabAssociationRejectsStaleAndInterruptedEvidence
# 输出目录必须新建且不含pending-evidence.json；Qt/配置隔离同本轮invocation
$env:DRAWVERSE_PENDING_MOVE_EVIDENCE='<新输出目录>'
$env:DRAWVERSE_MOVE_COMPLETION_TRACE='<新输出目录>/core.json'
$env:QT_QPA_PLATFORM='windows'; $env:QT_QUICK_BACKEND='rhi'; $env:QSG_RHI_BACKEND='d3d11'
./build/bin/Release/qt_transform_tests.exe prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame
# 组合在同一命令后追加：complex4kLayerMoveRestoresFullFramesAndHistory compoundLayerMovesKeepResidentSources
Remove-Item Env:DRAWVERSE_PENDING_MOVE_EVIDENCE,Env:DRAWVERSE_MOVE_COMPLETION_TRACE
```

准确隔离路径、参数、实际环境与二进制摘要以各invocation和qt.log为准。没有设置记录变量时不写现场文件；Canvas单槽观察只由这项测试显式启用，产品普通启动默认关闭。没有重新制作运行包：缓存/呈现策略未变，原包保留；原17项核心/确定性取消、性能数据仍按原测量SHA引用，没有重新跑矩阵或提出新的收益数字。

**当前合并建议：READY FOR REVIEW；历史根因状态：unresolved。** 当前测试会拒绝旧节点/旧revision、错误操作及被改变又恢复的输入；已取得真实窗口中目标按住像素及后续专项通过证据。剩余风险是缺现场的历史after失败和原先未归因异常仍不能排除；它们不被改写成已修复。真实作品、实体手绘板手感、肉眼稳定性和物理显示延迟仍未验证。此处停止，不自动PR/合并、不关闭Issue，不进入任何新优化。


## <a id="guarded-tile-translation-reuse-validation"></a>主线 C2-B — Guarded Tile Translation Reuse 验收

### 版本、依赖与构建

2026-10-23，本轮分支 `fix/issue-2-move-tile-cache-reuse` 从准确的 C2-A HEAD `eb3e2c2caf7c3c489cd03d7b3a269a6bdd19b757` 建立。依赖仍未合并：C1 `22a4183c8317ad0b9e636c56e4ec1fbd57cec2df` → C2-A → C2-B；没有从缺少测量工具的 upstream/develop 开始，没有重写前两分支历史。

| 用途 | 提交 |
| --- | --- |
| 共用工具、基线可通过的完整像素测试、设计 | `0eb73bcf7789f3c235e138ae02c083855ed5c1e6` |
| 局部产品优化，仅 paint-render 缓存实现 | `9338b900234c46b16cece3d2851077cc21426b12` |
| 资格拒绝断言与确定性取消测试；实际测量 HEAD | `173799cf5556ef8f9f422748ec0f9080acc64b49` |

本验收收尾只增加文档。修复前工作树 `E:/Git/DrawVerse-c2b-before` 固定在 0eb73bc，即准确 C2-A 产品及诊断代码加两侧共用测试/观测字段；它没有产品快路径。修复后使用既有英文入口 `E:/Git/DrawVerse-local-build`。两者各有独立 CMake build、Cargo target 和二进制，只有 SDK/依赖下载复用；保留对照工作树、历史运行包与所有数据。

共用 runner SHA256 `858c2320b6365007b2659550f47f0268db8a80297bfcf62256522b73e6d7177a`，分析器 `71661f4145e8c18acb1ac8eb6287f90b38041166d4534cb74b88ddafd91eae40`。两侧 runner/分析器字节相同，宿主与 FFI 观测代码的 Git 规范化文本摘要相同，见 `shared-tool-provenance.json`。每个 invocation 保存准确 HEAD、逐文件摘要及空工作区差异摘要；其中沿用的 `product_baseline=b948dcc...` 是 C1 历史产品起点，**本轮前后版本应以上述准确 HEAD 和源码摘要为准**，不能误称前版本没有 C2-A 观测。

| qt_layer_move_baseline.exe | SHA256 |
| --- | --- |
| 修复前 | `a4d2be8764bc117ea5891eb4dc860f7d5b21019ce37774b443e2dd8d7bb24d79` |
| 修复后 | `ea567ba538b7db99e755ec5039f23ad19c31ca25616331133941223ed9bdfe27` |

Windows 10，Release，MSVC 19.43 / Windows SDK 22621 / Rust 1.99.1 / Qt 6.8.3 / CMake 4.4.4 / Ninja 1.12.1 / Python 3.10.8。未升级工具链、依赖或锁文件。每次原生可见窗口日志均实际创建 D3D11 QRhi，并在 AMD Radeon(TM) Graphics（1002:1638）后记录 `using this adapter`，不是只检查环境变量，也没有切换 NVIDIA 独显。窗口 1024×720、视口 656×656、DPR=1、logical DPI=96、屏幕 LQ156M1JW26、缩放 0.16015625。

### 资格、等价理由与反例

[设计](../tools/guarded-tile-translation-reuse-design.md)中的第一版证书只接受：所有层为平面根层、Normal、没有组/蒙版/剪贴；恰好一个有显式瓦片的栅格层，且该层没有隐式白范围。其余层必须无显式瓦片，为透明默认层或 offset=0、white_extent 等于文档尺寸的隐式白层。固定贡献可以位于移动层上下，但配置与顺序必须不变。因此半透明内容下的背景贡献逐像素相同；有坐标细节的静态背景直接拒绝，不会把旧背景一起搬走。

`cache.configuration` 完整保留。只有一层配置不同，且唯一差异是该证书栅格层的 offset；ID、顺序、可见性、opacity、fill、blend、seed、parent/group/mask/clip/white 均保持。位移相对**当前缓存配置**计算，不相对初始文档或固定测试目标；两轴必须为 64 的整数倍。每项还必须带有在其实际构造时写入的旧证书，不能用当前资格给旧项补证。

旧坐标 c、平移瓦片数 d、旧/新层 offset o/o' 满足 `(c+d)*64-o' = c*64-o`。逐项核对新位置所有显式源引用的数量、顺序、有效 opacity 和不可变 Tile 的 Weak 身份，不只比较移动层 ID。现有 Arc COW 编辑会使旧 Weak 身份失效；这保留源编辑后的精确重建。均匀固定层没有漏比的显式源。

只转移实际存在的缓存项，不强持有源像素。旧/新坐标都须是同尺寸文档内的完整 64² 瓦片；i64 检查加减、u32 检查转换，负向越界、部分边缘、新露出及无旧 Mip 的画布外来源均重建。同 LOD、同格式且 LOD≤6，64 平移保持 2^LOD 采样相位和聚合范围；视口采样使用原 blit。LOD>6、资格不明、不同尺寸、淘汰或冷缓存保留原路径。源已有非对齐 offset 后再移动 64 也按相对差值核对，而非要求绝对 offset 对齐。

映射使用独立新表，检查过的平移为单射，不原地覆盖旧键。取消前/中/后规则：资格阶段尚未更改旧表；移交旧表后至提交前取消，留下空表及旧 configuration；提交后取消，只留下已证明有效的新配置项。重建沿用原取消检查，不返回部分帧。下一次正常渲染仍全像素正确。

反例/不支持：两层实际栅格、非均匀固定背景、组（包括 S3 的 PassThrough）、链接或固定蒙版、特殊混合、非整瓦片位移、同时改 opacity/结构等；不为覆盖这些条件扩大架构。无新的图层缓存、GPU 路径、ABI、格式、质量策略、取整、输入/线程调度或历史语义变化。

### 正确性与生命周期专项

| 验证 | 实际结果 |
| --- | --- |
| paint-render lib + cache + translation，Release | 16 个测试函数通过：lib 2、既有 cache 7、新 translation 7；无失败/忽略 |
| 确定性取消 | 上述一个 lib 函数内覆盖资格前/后、第三个映射项、提交前/后、第三个重建项共 6 个受控时序；全部返回 Cancelled，随后多次正常移动全像素一致；不将循环六项计作六个函数 |
| paint-ffi async_session 定向 | 4 个功能函数通过；过滤项不计通过 |
| 原生可见 D3D11 既有 transform 专项 | 3 个功能函数、13 个功能数据行通过；Qt 总数 15 包含 init/cleanup 两项，不计功能用例 |
| 既有离线测量分析 | 7 个轻量测试通过 |
| fmt / paint-render Release lib 严格 Clippy / 两侧增量构建 | 通过；生成 C 头检查通过 |
| 本轮原生前后比较 | 14 个独立进程、28 段 committed，每段 120 个实际 Move；0 取消/错误/超时/异常退出，记录溢出 0 |

核心参考仍为未改动的 CpuRenderer 精确渲染，逐元素比较**完整输出** LinearRgba32F 和 SrgbRgba8Premultiplied，不只采样颜色点或计数。333×269 确定性图案包含不同瓦片颜色/细节、透明和半透明边缘、真实画布外笔迹，代表 LOD 为 0/2/6。覆盖白/透明背景、非均匀静态背景反例、正负/零/连续/返回移动、(383,127)/(1,0)、非 64 文档边缘、裁切和视口平移、源编辑、冷缓存/0/512/25000 字节受限预算、增删/顺序/可见性/opacity/fill/Multiply、组和链接/未链接蒙版。既有 cache 用例另覆盖高 LOD、格式切换、同尺寸文档替换、缺页与 Weak COW 身份。

FFI 定向复用：`layer_move_resident_packets_absolute_updates_and_final_barrier`、`resident_move_skips_coarse_cpu_frames_and_restores_full_resolution`、`viewport_replacement_generation_and_disabled_slots_reject_old_frames`、`frame_copy_capacity_stride_padding_format_and_stale_ids_are_atomic`。验证最终提交、单历史/关闭屏障、正常帧恢复、旧 generation/request/frame 拒绝及原子复制，未修改这些路径。

Qt 定向复用：`prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame`、`complex4kLayerMoveRestoresFullFramesAndHistory`、`compoundLayerMovesKeepResidentSources`。本轮这一组通过；**不据此改写 C1 历史像素失败或声称已修复**。

所有原生进程还验证最终位移、一次拖动一条历史、撤销/重做及取消后的属性/像素。新增完整正常 CPU 视口 SHA256 在完成时间戳之后计算，七对进程的 I/W 两段均前后一致。它是接纳正常帧数据的完整摘要，不是 GPU 截图或物理屏幕等价证明；复杂纹理/透明图案的逐元素等价主要由上述核心测试建立。

### 场景、输入与统计边界

沿用 C2-A 原夹具：S2 为 4096² 满幅红色 Normal 栅格层+隐式白底，非空范围 [0,0,4096,4096]；S3 是 PassThrough 组内该层+有真实遮挡的链接蒙版。源瓦片 4096，非空白工作量；S3 第一版明确不支持。对齐目标 (384,128)，非对齐 (383,127)，没有改产品坐标取整。

I=进入移动工具立即拖动，14 进程均 assets_ready=false、source=0、upload batches=0，实际走原 CPU 交互预览；W=随后资源准备并上传完成，均 source=4、upload batch=1，同段保持同源且没有额外源上传。W 是准备就绪，不是磁盘冷缓存。BEGIN 延迟仍保留在节奏数据，本轮未优化。

Qt 合成 Press→120 Move→Release，经真实 QQuickWindow/CanvasItem。GUI QTimer 目标 8ms，**是事件循环驱动轨迹，不是外部恒定 125Hz 输入**；W 明显随事件循环延后。未向其他应用注入事件。完成判据、终态和精确 view/generation/request/revision/frame 关联沿用 C2-A；不选择“下一个任意 frameSwapped”。Rust Instant、C++ steady_clock 各自记录持续时间；跨语言沿用同步调用包含区间的 offset 校准，不直接相减未经对时的时间戳。心跳只是事件循环代理，不是输入到显示延迟。

每段最终任务 N=1，表中列实际值，不给三个首次样本强行算 p95。执行包含 setup；合成/LOD/blit 为执行内嵌套区间（包括源读、合成、LOD 聚合和写出），未再次拆成互斥子成本，不能相加。`translation_ns` 是 setup 内的资格/重映射合计；不合格时包含原清理旧缓存的工作。修复前新字段为 0、reason=0 表示旧路径未分解，**不是证明资格判断或旧清理零成本**。诊断默认关闭、有界，计时区间不抓图、不逐条写盘；关闭诊断时没有核心阶段数据，不填零代替未测。

### 每次前后结果

单位 ms，箭头始终修复前→修复后。aligned-1/2/3 分别前→后交替运行；非对齐首对也是前→后，reverse 额外一对按后→前执行，保留首对而非替换。S3 和诊断关闭各一个有限对照。全部最终位移/历史/像素通过。

| 组/段 | Release→GUI 前→后 | 任务执行 前→后 | 合成/LOD/blit 前→后（嵌套） |
| --- | ---: | ---: | ---: |
| aligned-1 I | 354.111 → 16.422 | 342.302 → 8.168 | 340.260 → 5.491 |
| aligned-1 W | 383.542 → 47.485 | 340.826 → 8.928 | 338.289 → 6.585 |
| aligned-2 I | 356.980 → 17.396 | 345.824 → 8.416 | 343.347 → 5.691 |
| aligned-2 W | 358.622 → 20.919 | 346.321 → 7.458 | 344.297 → 5.170 |
| aligned-3 I | 372.016 → 20.408 | 353.934 → 7.780 | 351.938 → 5.238 |
| aligned-3 W | 359.307 → 28.509 | 344.981 → 8.325 | 342.712 → 6.037 |
| nonaligned I | 436.183 → 464.457 | 407.078 → 442.619 | 404.387 → 440.082 |
| nonaligned W | 462.426 → 463.777 | 429.849 → 439.007 | 427.384 → 436.194 |
| nonaligned-reverse I | 466.403 → 477.539 | 448.382 → 439.945 | 445.689 → 437.511 |
| nonaligned-reverse W | 456.778 → 479.250 | 443.318 → 434.565 | 440.725 → 431.986 |
| group-fallback I | 691.913 → 680.074 | 663.129 → 652.648 | 661.052 → 650.451 |
| group-fallback W | 712.090 → 681.595 | 670.743 → 658.550 | 668.906 → 656.575 |
| diagnostics-off I | 383.730 → 17.551 | 未测 | 未测 |
| diagnostics-off W | 376.019 → 45.908 | 未测 | 未测 |

S2 对齐六次最终任务，修复前均原坐标 hit=0、translation=0、miss=4096；修复后均原坐标 hit=0、实际 translation=3596、remapped=3596、miss=500、reason=1。58×62=3596 个旧完整瓦片可映射，500 个新露出项仍精确重建，未预设重建降为 0。后续同坐标读取才计原坐标 hit，首次消费平移项独立计数；核心测试验证这一计数生命周期。

对齐 S2 正常任务执行 340.826–353.934→7.458–8.928ms，嵌套合成/LOD/blit 338.289–351.938→5.170–6.585ms。Release→完整视口接收 354.111–383.542→16.422–47.485ms。命令接纳 0.007–0.021→0.008–0.010ms，队列 0.006–0.028→0.009–0.012ms；不是通过跳过提交或最终正常帧缩短。发布→worker 首读仍可达 14.199ms、end→actor 可达 8.144ms，剩余间隔未被写成渲染本身或物理显示时间。

非对齐两对均 reason=6、translation=0、miss=4096。四段 Release 收尾优化版仍较慢约 1.35–28.28ms；首对执行更慢，反序对执行差异反向，不能声称“无退化”或将差异确定归因于算法/环境。样本有限，**无非对齐收益，差异未归因**；未继续跑到最好结果或扩大产品修改。S3 两段均 reason=4、translation=0、miss=4096，数字小幅变化不作为组/蒙版优化证据。诊断关闭对齐各一次仍见明显收尾下降，但不能据此量化诊断扰动或宣称零开销。

### 资格成本与内存

| S2 对齐运行 | I 资格/映射合计 ms | W 资格/映射合计 ms |
| --- | ---: | ---: |
| 1 | 1.823 | 1.586 |
| 2 | 1.899 | 1.484 |
| 3 | 1.710 | 1.557 |

最终缓存条目两侧均 4096，保留计账 5,529,792→5,628,096 B，增加 98,304 B（96KiB，证书/状态元数据每项增加 24 B）。预算仍 96MiB；未增预算、预热或强持有所有源像素。重映射临时第二张 HashMap 的桶存储有界于旧表条目数，移动 Entry/Mip Arc，不复制 Mip/源像素；上述 retained_bytes 不含分配器余量或临时桶的峰值，**峰值 RSS 未测**，不能声称内存完全不增。

逐段缓存记录如下，箭头仍为前→后；h/t/m 分别为原坐标命中/实际平移复用/重建。资格区间只在优化版拆分，回退行的该区间包含清理旧表，不是全部新增开销。reason=1 合格、6 非对齐、4 栈不支持。

| 运行/段 | h/t/m 前→后 | 后资格/映射 ms；reason | 条目 前→后 | 保留 B 前→后 |
| --- | --- | --- | --- | --- |
| aligned-1 I | 0/0/4096 → 0/3596/500 | 1.823；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| aligned-1 W | 0/0/4096 → 0/3596/500 | 1.586；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| aligned-2 I | 0/0/4096 → 0/3596/500 | 1.899；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| aligned-2 W | 0/0/4096 → 0/3596/500 | 1.484；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| aligned-3 I | 0/0/4096 → 0/3596/500 | 1.710；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| aligned-3 W | 0/0/4096 → 0/3596/500 | 1.557；1 | 4096 → 4096 | 5,529,792 → 5,628,096 |
| nonaligned I | 0/0/4096 → 0/0/4096 | 1.659；6 | 4096 → 4096 | 5,706,256 → 5,804,560 |
| nonaligned W | 0/0/4096 → 0/0/4096 | 1.624；6 | 4096 → 4096 | 5,706,256 → 5,804,560 |
| nonaligned-reverse I | 0/0/4096 → 0/0/4096 | 1.592；6 | 4096 → 4096 | 5,706,256 → 5,804,560 |
| nonaligned-reverse W | 0/0/4096 → 0/0/4096 | 1.505；6 | 4096 → 4096 | 5,706,256 → 5,804,560 |
| group-fallback I | 0/0/4096 → 0/0/4096 | 1.627；4 | 4096 → 4096 | 5,529,984 → 5,628,288 |
| group-fallback W | 0/0/4096 → 0/0/4096 | 1.448；4 | 4096 → 4096 | 5,529,984 → 5,628,288 |
| diagnostics-off I | 未测 | 未测 | 未测 | 未测 |
| diagnostics-off W | 未测 | 未测 | 未测 | 未测 |

### 逐进程实际输入节奏及同步开销

以下每格按 I / W，gap 三值为 p50/p95/max（每段 n=119），lateness 为相对 Press 返回后原定 8ms 时刻表的最大延后（n=120），单位 ms。持续 Move 为首至末 Move 的真实时长，不含 Press→首 Move；同步 sendEvent 耗时另表，不可代替节奏。W 中残留的开始延迟及 250–439ms 累积延后没有因本次收尾优化消失。

| 运行/版本 | I/W Press→首Move | I/W 持续Move | I；W gap p50/p95/max | I/W lateness max |
| --- | ---: | ---: | --- | ---: |
| aligned-1 before | 7.559 / 106.748 | 952.957 / 1148.128 | 7.999/8.178/8.805 ; 12.101/16.683/17.157 | 0.706 / 294.746 |
| aligned-1 after | 7.345 / 94.198 | 952.576 / 1169.796 | 8.053/8.568/8.943 ; 12.239/16.688/17.749 | 0.650 / 309.587 |
| aligned-2 before | 8.614 / 72.793 | 951.243 / 1272.049 | 7.996/8.409/8.853 ; 13.495/16.709/17.353 | 0.608 / 384.747 |
| aligned-2 after | 8.750 / 79.124 | 952.312 / 1131.075 | 8.000/8.178/8.711 ; 11.380/16.727/17.812 | 0.913 / 250.100 |
| aligned-3 before | 7.594 / 74.089 | 952.919 / 1264.450 | 8.005/8.490/8.626 ; 13.607/16.910/17.773 | 0.841 / 378.445 |
| aligned-3 after | 7.558 / 99.292 | 952.340 / 1220.892 | 8.000/8.206/8.618 ; 12.746/16.810/17.328 | 0.639 / 361.661 |
| nonaligned before | 8.553 / 70.342 | 951.783 / 1291.426 | 8.001/8.306/8.936 ; 13.828/16.712/23.928 | 1.106 / 401.662 |
| nonaligned after | 7.561 / 71.030 | 953.201 / 1266.464 | 8.002/8.520/8.644 ; 14.073/16.719/17.003 | 0.679 / 377.394 |
| nonaligned-reverse before | 7.622 / 94.099 | 952.106 / 1231.903 | 8.007/8.578/9.463 ; 12.749/16.740/17.424 | 1.062 / 365.804 |
| nonaligned-reverse after | 7.622 / 91.356 | 952.330 / 1245.364 | 8.000/8.132/8.552 ; 12.528/16.764/16.939 | 0.517 / 382.837 |
| group-fallback before | 7.723 / 117.308 | 952.026 / 1275.175 | 8.000/8.312/8.766 ; 13.679/16.773/17.004 | 0.775 / 439.238 |
| group-fallback after | 7.418 / 105.831 | 952.401 / 1230.507 | 8.001/8.452/9.127 ; 13.639/16.891/17.398 | 0.456 / 376.187 |
| diagnostics-off before | 7.191 / 76.159 | 952.949 / 1243.663 | 8.001/8.906/8.990 ; 13.431/16.834/17.041 | 0.101 / 365.958 |
| diagnostics-off after | 8.614 / 93.223 | 951.347 / 1130.849 | 8.006/8.483/9.077 ; 10.225/16.670/17.091 | 0.686 / 267.081 |

下表 I；W 分开，Move 同步单位 μs，每段 n=120；心跳单位 ms，三值均 p50/p95/max，具体样本数保留 verified-runs.json/raw.json。心跳观察跨拖动和收尾，前后观察长度不同，不用于推导相同输入延迟。

| 运行/版本 | I；W Move 同步 p50/p95/max（μs） | I；W 心跳 p50/p95/max（ms） |
| --- | --- | --- |
| aligned-1 before | 21.100/32.400/56.200 ; 14.300/31.200/56.400 | 8.000/8.131/8.769 ; 8.048/16.672/106.831 |
| aligned-1 after | 29.200/40.100/54.500 ; 16.400/32.400/48.200 | 8.040/8.550/8.948 ; 12.265/16.693/94.293 |
| aligned-2 before | 25.300/36.000/64.500 ; 15.300/29.800/40.900 | 7.994/8.508/8.947 ; 8.059/16.698/72.884 |
| aligned-2 after | 26.800/41.500/55.000 ; 16.100/33.300/54.900 | 8.000/8.177/9.276 ; 11.392/16.788/79.143 |
| aligned-3 before | 26.600/37.600/62.600 ; 17.500/34.300/63.700 | 7.997/8.438/8.588 ; 8.107/16.753/74.109 |
| aligned-3 after | 25.000/36.900/55.200 ; 16.400/34.500/55.800 | 8.002/8.185/8.588 ; 12.072/16.853/99.322 |
| nonaligned before | 23.300/38.200/57.500 ; 16.900/36.000/43.700 | 7.998/8.208/8.995 ; 8.033/16.705/70.442 |
| nonaligned after | 22.900/37.600/51.700 ; 15.900/33.400/75.300 | 7.996/8.500/8.604 ; 8.255/16.692/71.060 |
| nonaligned-reverse before | 24.000/39.800/61.900 ; 17.100/34.500/51.900 | 7.995/8.609/9.504 ; 8.022/16.698/94.187 |
| nonaligned-reverse after | 27.300/38.000/55.400 ; 16.700/34.900/42.900 | 8.002/8.450/8.589 ; 8.020/16.745/91.373 |
| group-fallback before | 26.100/42.100/57.300 ; 17.300/36.400/43.200 | 7.995/8.220/9.201 ; 8.035/16.719/117.330 |
| group-fallback after | 23.000/39.200/52.100 ; 18.500/41.200/57.200 | 8.000/8.223/9.071 ; 8.016/16.698/106.031 |
| diagnostics-off before | 20.000/32.200/50.000 ; 13.100/32.600/45.100 | 7.999/8.884/8.982 ; 8.030/16.778/76.439 |
| diagnostics-off after | 19.000/31.200/58.400 ; 13.700/29.000/40.500 | 8.004/8.495/9.096 ; 10.063/16.669/93.241 |

### 可复制命令与证据

先进入对应英文工作树；激活既有 VS x64 shell，PATH 仅当前进程加入已安装 Ninja 和 Qt bin，不改系统配置。两边分别构建自己的目标：

```powershell
& 'D:/VS/Microsoft Visual Studio/2022/Community/Common7/Tools/Launch-VsDevShell.ps1' -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
$qt = 'E:/Git/DrawVerse-local-build/.tools/qt/6.8.3/msvc2022_64'
$ninja = 'D:/VS/Microsoft Visual Studio/2022/Community/Common7/IDE/CommonExtensions/Microsoft/CMake/Ninja'
$env:PATH = "$qt/bin;$ninja;$env:PATH"
$env:QT_QPA_PLATFORM_PLUGIN_PATH = "$qt/plugins/platforms"
$env:QML_IMPORT_PATH = "$qt/qml"
cmake --build build --target qt_layer_move_baseline qt_transform_tests -j2
cargo test --manifest-path core/Cargo.toml -p paint-render --release --locked --lib --test translation --test cache
cargo fmt --manifest-path core/Cargo.toml --package paint-render --package paint-ffi -- --check
cargo clippy --manifest-path core/Cargo.toml -p paint-render --release --locked --lib -- -D warnings
python -m unittest discover -s tools -p 'test_*move*.py'
```

按前/后工作树各自执行、每次使用不存在的新输出目录并交替顺序（`--repeats 1` 保证每个 invocation 单独进程，重复三对）：

```powershell
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2b/reproduce-new --scenes 2 --repeats 1 --delta 384 128 --trace --core-trace
# 非对齐改 --delta 383 127；S3 改 --scenes 3；关闭诊断去掉 --trace --core-trace
python tools/analyze_move_completion.py artifacts/issue-2-main-c2b artifacts/issue-2-main-c2b/reanalysis-new
```

原始证据统一在忽略目录 `artifacts/issue-2-main-c2b/`：七组 `aligned-1/2/3`、`nonaligned`、`nonaligned-reverse`、`group-fallback`、`diagnostics-off` 各有 before/after、invocation、summary、raw/test/core 日志；原始文件未覆盖。`order-*.json`、`run_pairs.py`、`reverse_nonaligned.py` 保留实际顺序与命令；`final-analysis/attribution.json` 精确关联 28 段（关闭诊断 4 段明确 unmeasured），无进程/场景失败。`verified-runs.json` 和一次性 `verify_results.py` 复核 14 个 PID、状态、硬件、资源、全视口摘要、所有实际输入，未改写原始数据。

专项日志为 `core-final-tests.log`、`ffi-*.log`、`native-regressions/test.txt`、`offline-tool-tests.log`、`render-clippy.log` 和两侧 build 日志。初次编译的 u32 错误与修正后日志也保留；它发生在实现编译阶段，不是像素不等价、崩溃或被替换的测量失败。未运行全量 tools/check.py、无关输入用例或旧性能矩阵。

### 结论与边界

- **已确认**：对可证明的平面 Normal、均匀固定贡献、整瓦片相对平移，在原完整正常帧内复用已有合成 Mip。完整像素/生命周期、最终位移、历史及旧帧拒绝专项通过；对齐 S2 的实际重建从 4096 降为 500，而非减少画质或省略最终帧。
- **测量支持**：本机同条件三对 S2 显示主要合成/LOD/blit 与收尾下降；没有任意拖动、非对齐或复杂组/蒙版提速结论。非对齐较慢样本与未归因差异保留供审查，不隐去。
- **未验证**：学生真实作品、复杂实际栈/噪声、实体手绘板、肉眼手感与物理输入到显示延迟；不需要等待这些设备测试来证明局部像素等价，也不宣称整体移动不卡。

C1 原组合像素失败、两次历史取消、C2-A 探索时 Qt 抓图崩溃的原记录/分类继续保留；本轮未修复、未归咎环境，也没有重复到绿来取代历史。本轮没有异常退出或新正确性失败。未进入常驻 BEGIN 延迟、方向滤波或另一轮 GPU/缓存架构优化。仅提交并推送 Fork 供审查，不创建 PR、不合并、不关闭 Issue #2。


## <a id="move-completion-attribution-validation"></a>主线 C2-A — Move Completion Attribution 验收

### 版本与范围

- 产品基线：`b948dccbc2fd767af3a999ee9a03e108455c44cb`。C1审计收尾：`22a4183c8317ad0b9e636c56e4ec1fbd57cec2df`，已独立推送。
- 本分支：`feature/issue-2-move-completion-attribution`，从上述C1准确HEAD建立；暂时依赖尚未合并的C1。
- 固定测量代码：`f27008f0f85d4462ae99cdf8c7a02ba51ae43d4c`。本报告收尾只改文档；没有修改产品性能策略。
- Release / MSVC 19.43 / Rust 1.99.1 / Qt 6.8.3 / CMake 4.4.4 / Ninja 1.12.1 / Python 3.10.8，复用既有英文入口和SDK。
- 原生可见Windows窗口1024×720，画布视口656×656，DPR=1、logical DPI=96，屏幕LQ156M1JW26。Qt日志实际初始化D3D11、AMD Radeon Graphics（1002:1638）；未切换独显。
- 正式二进制SHA256：`42c8829b11081e0c0a48e417f5d40540fa8da37ec4ccf072af8f716fcfa3dec2`。每组invocation还保存准确HEAD、源码逐文件摘要、工具/二进制摘要。

### 复现与输入

S2：4096²满幅红色Normal栅格层+原白底；非空范围[0,0,4096,4096]。S3：相同满幅Normal子层置于PassThrough组（实际blendMode=27），附链接蒙版，蒙版中心有真实黑色遮挡（使用既有合法绘制接口生成）。4K缩放0.16015625，文档和源均4096²；不是空白/近空工作量。夹具的组名仍为“C1 Normal group”，C1旧文字的“Normal组内”不能当作组混合值证据；本轮按raw.layer树明确为PassThrough，保留历史表格，不修改夹具。S1为1024²相同简单栅格参照，缩放0.640625。图层树、蒙版关系、窗口、源身份保存在raw.fixture/rows。

每进程两段：I=进入移动工具立即拖动，W=确实准备且上传后再拖动。正式六进程均I时assets_ready=false/source=0，走既有未准备CPU预览；W时assets_ready=true/source=4、upload batch=1，整个拖动保持同源且没有增加上传批次。未人为延迟资源。W只是资源就绪，不是磁盘冷缓存对照；未清系统缓存。

每段Qt合成鼠标Press→120个Move→Release，经真实QQuickWindow和CanvasItem；目标间隔8ms，最终文档位移(384,128)。GUI QTimer产生轨迹，会随事件循环延后，**不是恒定125Hz外部输入**。无OS鼠标注入、无实体设备验证。

```powershell
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2a/final --scenes 2 3 --repeats 3 --trace --core-trace
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2a/reference --scenes 1 --repeats 1 --trace --core-trace
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c2a/diagnostics-off --scenes 3 --repeats 1
python tools/analyze_move_completion.py artifacts/issue-2-main-c2a/final artifacts/issue-2-main-c2a/final-analysis
python -m unittest discover -s tools -p "test_*move*.py"
```

命令中的输出目录必须使用新的名称；已存在即拒绝。Runner为每个子进程隔离APPDATA/LOCALAPPDATA/TEMP/QML缓存，配置与数据没有写入用户原目录。构建只增量编译qt_layer_move_baseline及所需静态库；生成C头检查通过，未改ABI/依赖/锁文件。

### 关联与时钟边界

Rust本地Instant记录session、sequence、诊断task及真实ticket、view、generation、request、revision、frame和线程。COMMIT使用kind=5准确sequence；最终任务必须是该提交之后的正常渲染，frame五元组必须等于宿主接纳帧，不选最近的任意回调。12段均唯一关联到view=0、generation=3、request=4，具体revision/frame见下表和原始JSON。

command.submit→accept包含串行队列；accept→applied是命令处理。applied→snapshot_begin是actor后续服务/任务生成间隔，不能称纯计算；snapshot_end→enqueue很短但未在表中单列。task.enqueue→start包含线程池入队/调度；start→end是任务墙钟执行，包含内部锁、计算和可能的存储，不是CPU占用时间。end→result是actor取票据间隔。frame.published是slots锁内写入，实际unlock未单独计时；first frame_info是对应帧首次成功可读的观察上界，包含解锁、worker轮询和验证。

Rust Instant与C++ steady_clock不假设共同起点。跨语言只在精确同步调用的包含边界内建立offset区间：Rust command.submit在对应C++ move.submit scope内部；Rust frame.copied在同帧C++ copyFrame内部。两区间求交并核对一致性，本轮12段均有交集，宽5.5–17.4μs。该界依赖单次收尾内时钟速率稳定；不是独立校准硬件时钟。复制→GUI下表取区间中点并用“约”标注，完整上下界保存在JSON。Rust内部持续时间不依赖对时。缺字段、非目标帧或对时不一致时工具标未测，不强行拼接。

所有记录默认关闭；Rust最多50000条、Qt既有有界缓冲，操作后一次导出。Rust在首次Core销毁、worker停止后冻结导出，不支持同进程再次start；本宿主单Core。无像素循环事件、无逐条写盘、无新公开C ABI。

### 每次成功收尾的分阶段时间线

单位ms。每行是一次最终提交，N=1；不对单次值或3个首次操作强行计算p95。I/W分别保留。下表连续阶段互斥，未把嵌套renderer区间加入总和。

| 运行 | Release→提交scope | 提交→接纳 | 接纳→applied | applied→生成 | 快照构造 | 任务排队 | rev/frame |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| s2-1 I | 5.628 | 0.008 | 0.056 | 5.192 | 0.208 | 0.201 | 64/43 |
| s2-1 W | 14.939 | 0.009 | 0.021 | 0.006 | 0.190 | 0.011 | 153/47 |
| s2-2 I | 12.632 | 0.010 | 0.037 | 4.251 | 0.193 | 0.062 | 65/44 |
| s2-2 W | 16.252 | 0.009 | 0.021 | 6.983 | 0.166 | 0.013 | 153/48 |
| s2-3 I | 15.145 | 0.010 | 0.035 | 5.770 | 0.181 | 0.032 | 65/45 |
| s2-3 W | 12.566 | 0.010 | 0.026 | 6.295 | 0.152 | 0.012 | 156/49 |
| s3-1 I | 10.485 | 0.011 | 0.030 | 0.793 | 0.159 | 0.188 | 68/38 |
| s3-1 W | 0.070 | 0.011 | 0.037 | 7.920 | 0.165 | 0.013 | 158/41 |
| s3-2 I | 4.792 | 0.009 | 0.026 | 5.120 | 0.171 | 0.108 | 67/36 |
| s3-2 W | 0.050 | 0.013 | 0.026 | 2.396 | 0.149 | 0.029 | 164/40 |
| s3-3 I | 14.111 | 0.009 | 0.026 | 8.809 | 0.177 | 0.087 | 68/36 |
| s3-3 W | 17.004 | 0.015 | 0.029 | 4.460 | 0.185 | 0.012 | 162/40 |

| 运行 | 执行 | 其中合成/LOD/blit（嵌套） | end→actor/锁内发布 | 发布→首读 | 首读→复制结束 | 复制→GUI约 | Release→完整帧回执 | 未细分残差 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| s2-1 I | 344.489 | 342.224 | 5.243 | 12.064 | 0.429 | 0.034 | 373.715 | 0.160–0.166 |
| s2-1 W | 345.189 | 343.051 | 4.746 | 5.043 | 0.294 | 0.035 | 370.508 | 0.021–0.028 |
| s2-2 I | 344.534 | 342.497 | 6.802 | 11.050 | 0.374 | 0.043 | 380.162 | 0.171–0.177 |
| s2-2 W | 343.286 | 341.180 | 1.784 | 8.558 | 0.286 | 0.034 | 377.415 | 0.020–0.027 |
| s2-3 I | 348.595 | 346.543 | 1.758 | 12.107 | 0.340 | 0.052 | 384.256 | 0.228–0.233 |
| s2-3 W | 345.037 | 342.864 | 5.817 | 7.864 | 0.305 | 0.044 | 378.151 | 0.019–0.028 |
| s3-1 I | 672.717 | 670.610 | 4.895 | 10.046 | 0.260 | 0.054 | 699.821 | 0.179–0.186 |
| s3-1 W | 689.896 | 687.912 | 5.624 | 8.717 | 0.309 | 0.027 | 712.813 | 0.020–0.027 |
| s3-2 I | 670.072 | 668.137 | 2.984 | 8.650 | 0.388 | 0.039 | 692.532 | 0.168–0.175 |
| s3-2 W | 668.102 | 666.004 | 8.859 | 2.114 | 0.279 | 0.024 | 682.060 | 0.017–0.024 |
| s3-3 I | 685.464 | 683.499 | 5.730 | 4.087 | 0.352 | 0.509 | 719.655 | 0.292–0.299 |
| s3-3 W | 660.186 | 657.991 | 1.351 | 11.057 | 0.302 | 0.035 | 694.667 | 0.022–0.039 |

未细分残差约0.018–0.299ms，包括C++提交scope入口到Rust点、snapshot_end到enqueue、GUI接纳入口到宿主frameChanged完成判断，受上述对时区间约束。它不是用另一个语言的原始绝对时间直接相减得出。没有把GUI接纳等同核心完成，未使用下一次任意frameSwapped；GPU命令或物理显示时间均未测。

### 工作量、缓存与等待

正式12个最终任务均为normal（interactive_move=false），配置变化计数1，LOD=3，source_tiles=4096、cache misses=4096、hits=0；保留约5.53MB现有LOD缓存。cache.configuration包含层偏移、组和蒙版等语义，变化后现有路径清理entries，再经Cache::mip重建。不能把这直接改称“无必要失效”：有些偏移/蒙版确实要求重建，尚未证明安全的复用资格。

S2缓存锁等待0–0.0002ms（0为时钟粒度内，非无开销证明）、setup约2.01–2.26ms，整体合成/LOD/blit 341.18–346.54ms；S3相应锁等待同样不足0.001ms，setup约1.93–2.19ms，合成/LOD/blit 657.99–687.91ms。后者包括source pin/read_row、精确合成、LOD聚合和写出，尚未拆成独占CPU、内部PagePool锁和I/O时间。

S2共享PagePool任务区间page_reads/page_writes均0，4096已注册/常驻瓦片。S3注册4108、常驻4096；三次I读取13/0/0次，三次W各93次，写入均0。这些是共享池计数，可能包含同时执行任务；不能将93次直接换算成I/O耗时。S3存在0读取但仍约670/685ms的执行，说明“全是读盘等待”不足以解释现象；内部等待贡献仍未独立测量。没有冷盘实验。

12个目标任务没有取消、替换、过时丢弃或同视口旧任务等待（wait_old_view=0）。I入队时存在view1旧任务引用，但实际执行重叠0–0.130ms；W无该并发引用。不能由“引用存在”推断有严重overview竞争。全进程生命周期记录保留307次发布、48个旧任务obsolete取消入口，无未闭合任务；这些包含拖动和正确性运行，不能当作最终任务数量。

### 真实输入节奏及响应代理

每行120个已发Move、119个持续间隔；同步sendEvent耗时为μs，间隔/延后/心跳为ms。持续总时长是首Move到末Move，不包含首等候和Release。延后为相对Press返回后第i×8ms的计划偏移，可因计时粒度为轻微负值。心跳是事件循环响应代理，不是输入或显示延迟。

| 运行 | Press→首Move | 持续总长 | 间隔p50/p95/max | 同步p50/p95/max μs | 最大计划偏移 | 心跳N:p50/p95/max |
| --- | ---: | ---: | --- | --- | ---: | --- |
| s2-1 I | 7.429 | 952.136 | 8.000/8.079/8.660 | 25.400/35.600/41.700 | -0.043 | 166:7.994/8.103/8.678 |
| s2-1 W | 99.245 | 1205.458 | 12.529/16.729/33.317 | 18.600/39.000/48.900 | 350.925 | 169:8.019/16.716/99.326 |
| s2-2 I | 8.610 | 951.656 | 7.997/8.109/8.544 | 22.900/40.100/47.500 | 0.596 | 167:8.004/8.207/8.801 |
| s2-2 W | 69.746 | 1248.784 | 12.636/16.776/33.413 | 19.700/32.100/42.900 | 358.438 | 168:8.037/16.711/69.767 |
| s2-3 I | 8.294 | 951.212 | 8.000/8.145/8.682 | 25.900/37.700/43.600 | 0.188 | 167:8.003/8.204/8.683 |
| s2-3 W | 74.180 | 1286.734 | 12.934/16.854/50.074 | 21.500/43.000/73.300 | 404.711 | 165:8.085/16.733/74.203 |
| s3-1 I | 8.348 | 951.633 | 8.003/8.234/8.599 | 25.400/40.800/48.700 | 0.629 | 207:7.999/8.232/8.942 |
| s3-1 W | 103.618 | 1256.509 | 13.820/16.718/16.991 | 22.200/40.100/59.200 | 400.019 | 213:8.048/16.675/103.640 |
| s3-2 I | 9.059 | 951.178 | 7.999/8.110/8.947 | 29.200/42.800/53.200 | 1.038 | 206:8.002/8.127/8.676 |
| s3-2 W | 104.753 | 1309.873 | 13.564/16.792/31.886 | 22.100/40.100/50.100 | 454.537 | 209:8.076/16.712/104.773 |
| s3-3 I | 7.497 | 952.298 | 7.994/8.703/8.892 | 30.800/45.200/59.200 | 0.393 | 209:7.995/8.524/8.893 |
| s3-3 W | 104.578 | 1280.955 | 13.436/16.816/33.572 | 18.900/31.500/40.000 | 425.425 | 205:8.033/16.710/104.601 |
| s1-1 I | 9.154 | 951.584 | 7.999/8.129/8.860 | 25.700/38.600/59.600 | 1.195 | 128:7.982/8.445/8.981 |
| s1-1 W | 117.665 | 1293.363 | 13.090/17.040/49.767 | 21.800/40.900/57.500 | 450.925 | 128:12.696/16.962/117.699 |

C1原常驻开始73–114ms观察保留在原报告；本轮没有扩展启动调查。这里W的首Move延后仍是GUI发生器和BEGIN确认交织的观察，不等于Rust BEGIN独占执行或设备输入延迟。

### 参照、扰动与失败

固定代码正式主测S2/S3各3进程：12/12提交成功，0取消/错误/超时；S1一进程两段成功，Release→完整帧63.859/55.931ms，正常执行32.234/32.027ms，256个源瓦片。每个独立进程都是首次进入后的I和资源确认后的W；未合并“首次”与“后续”。

S3诊断关闭对照一进程两段成功，收尾683.789/701.961ms，Move同步p50/p95/max=26.1/37.8/51.7和17.4/35.1/53.9μs，心跳p50/p95/max=8.000/8.253/9.002和8.014/16.658/83.045ms。Qt trace为空、core.json不存在；主测范围I=692.532–719.655、W=682.060–712.813ms。仅一次关闭对照，不足以分离热状态/波动与观测开销，不宣称零开销或据此计算优化收益。

另保留探索数据：task-probe 1进程用于定位执行阶段；attribution 6进程用于第一轮细分，其中5成功、S2-run-1异常退出0xC0000005，栈为QQuickItemGrabResult::render→QCoreApplication::postEvent，缺少raw/core完整导出。没有把它计作通过、取消或超时，也没有伪造输入/最终帧；Qt抓图位于计时外。缺乏准确崩溃转储/同时刻上下文，**未归因**，不能判为C2引入的产品回归或已证实的夹具问题。之后加入session身份和共享存储计数、固定f27008f再做正式采样，两个系列分目录且不混池；原异常保留，不用正式全通过替换。

C1旧F两次不完整失败及原组合像素失败均保留；本报告不把它们改成通过或新取消入口。准确b948dcc与C1审计版、同序/单跑四个像素对照共28功能行通过的结果见[C1审计记录](tools.md#像素失败限定复核)：本次未复现，原失败保留，有限复测仍未归因。

### 正确性与专项结果

- 正式8个独立Qt进程的measure功能函数通过（init/cleanup不计）：16段均120Move、committed、最终(384,128)、history+1、无timeout；W同source/纹理上传批次不变。
- 每进程均在计时外执行真实窗口像素读回、撤销/重做像素、Escape取消后的偏移/历史/像素检查，全部通过；没有放宽断言。
- Rust paint-render cache专项7功能测试通过：含新增诊断开关精确像素/缓存/取消，以及已有脏瓦片、分页、平移/格式/LOD、历史与取消对照。新增测试内部覆盖两种像素格式和三个scale，不将循环组合虚报为多个测试函数。
- Rust有界记录器专项1功能测试通过：容量溢出、冻结、屏障后尾记录拒绝、禁止二次导出。只运行该功能行，没有将被过滤71项计为通过。
- 离线Python7项通过：C1四项阶段/跨界/多请求/取消分析及C2三项准确帧关联、同步对时区间、非目标帧/取消/不一致时钟。
- 生成C头检查通过，完整Release所需目标增量构建成功；没有执行全量tools/check.py、A矩阵或B2已知失败。

### 结论与唯一下一步候选

**已证实行为**：最终COMMIT很快被接纳/应用，主测任务排队0.011–0.201ms，最终正常帧是新的完整精确CPU视口，不是交互稀疏预览；prepared常驻拖动并不能消除松手后的正常帧重建。

**测量支持的热点**：最终正常任务执行S2约343–349ms、S3约660–690ms，是总收尾的主要部分；其绝大部分位于整体合成/LOD/blit且全4096项缓存miss。缓存锁、旧同视口任务或overview执行重叠在本次样本中不是主要观察阶段；不能据此外推所有机器。

**尚未确认**：合成内部算术、行采样、pin/trim和PagePool等待的独占分配；真实作品/复杂混合、冷盘、其他DPI/硬件、OS输入及物理显示延迟；探索崩溃与历史像素失败的因果。S4本轮未补测，CPU回退拖动策略不在本次归因范围。实体数位板与学生手感仍未验收，但不阻塞本轮。

下一轮唯一优先候选：**在现有完整帧瓦片缓存内，评估移动提交后的局部平移复用资格**，先限可证明源/背景等价且整瓦片位移的Normal路径，其余保留当前精确重建。证据已足以把调查优先级放到这条路径，尚不足以断言所有配置失效都不必要或承诺收益。实施前必须证明遮罩/组/画布外边界等价；逐像素质量、最终位移、单条历史、取消/撤销重做、generation/request/revision过时丢弃与完整正常帧关闭屏障必须全部保持。不调16ms合并、线程池、优先级、取消、采样质量或GPU资格。本轮没有实施该优化。

### 证据目录

- `artifacts/issue-2-main-c1-audit/`：C1离线重算、取消专项、准确基线像素有限复测。原F/S/R/O数据保持。
- `artifacts/issue-2-main-c2a/final/`、`final-analysis/`：固定f27008f主测raw/core/Qt日志、逐次任务关联和时间线；`reference/`、`reference-analysis/`及`diagnostics-off/`为有限参照。
- `task-probe/`、`attribution/`、`pilot-analysis*/`：探索系列及异常，未覆盖或删除。
- `verification/`：构建、定向测试、8进程/16段终值与正确性核对JSON；原始结果不提交。

本分支只推送Fork供审查，不创建PR、不合并、不关闭Issue #2，保留运行包/工作树/数据，停止于归因报告。


## <a id="layer-move-latency-baseline-validation"></a>主线 C1 — Layer Move Latency Baseline 验收/调查

设计：[调查边界](../tools/layer-move-latency-baseline-design.md)。日期：2026-10-23。只增加按需测试、默认关闭的有界观测和文档，没有实施 C2 优化。

### 基线、构建与证据身份

- B2 [PR #6](https://github.com/MoHanFox/DrawVerse/pull/6) 已正常 merge commit 合并；核查 head `0095cb11f656077ed916e4fd1fef4f1014731462`，合并/本轮实际产品基线 `b948dccbc2fd767af3a999ee9a03e108455c44cb`。原 B2 新增7行、合计22通过/2既有失败的历史边界保持，未重跑或将实机验收写为通过。
- 分支 `feature/issue-2-layer-move-baseline`。测量代码 `b2c2fa9af6dcae4445e89da3834a38e7b76deb64` 用于 F/S/O；S4 前置回执观测修正 `198b21a7bdf2741c50b7898a5c6f60979a90e18f` 用于 R。后者只把 QSignalSpy 创建点移到上一次 clear 之后，不改统计区间或产品。S1–S3 的准备/拖动逻辑相同，没有混用不同产品基线。
- F/S/O EXE SHA256 `0b04560a9889232b145f65086206cd523023ad941e861ca0992c84aa72d7b9e7`；R EXE `0064804643982b1fa065fb38124332ac4e6330241224f755330322e7011b0e82`。Qt 测试静态链接 Rust FFI，invocation 中无独立 paint DLL 是正常情况。每批 invocation 保存工具SHA、二进制摘要及空 tracked diff 摘要；报告收尾只改文档。
- Windows 10、Qt 6.8.3 MSVC2022 x64、MSVC 19.43、SDK10.0.22621、CMake4.4.4、Ninja1.12.1、Rust1.99.1、Python3.10.8；Ninja Release，复用英文入口及原 SDK，未升级依赖/ABI/state/锁文件。
- 原生可见 QQuickWindow 1024×720，单 CanvasItem，无侧面板/浮窗，DPR1、逻辑DPI96、屏幕LQ156M1JW26。rendererInterface 实际值4(Direct3D11)，gpuDisplay=true；每进程日志实际初始化 **AMD Radeon(TM) Graphics vendor1002/device1638 flags0** 并标记 using this adapter，未切换另一块 NVIDIA3070。并非依据环境变量推定后端。
- 完整原始目录 `artifacts/issue-2-main-c1/` 被 Git 忽略；保留旧 B1/B2 包和数据。F=`formal-trace`，S=`supplement`，R=`fallback-ack`，O=`diagnostics-off`；每进程 raw.json/test.txt/qt.log，批次 summary.json/CSV/invocation.json。I=立即，W=后续；F-S4-W **不是已确认收到本次准备回执**，仅保留其实际 CPU 后续拖动观察，主结论采用 R-S4。没有宣布旧数据丢失或整体无效。

### 场景、输入和计时边界

| 场景 | 文档/内容与实际路径 | 缩放/视口/准备源 |
| --- | --- | --- |
| S1 | 1024²，Normal全幅红色栅格层，白色背景；I无资产走CPU，W常驻 | zoom0.640625，656²视口；源三图658²/656²/1² |
| S2 | 4096²，其他同S1 | zoom0.16015625，656²视口；源657²/656²/1² |
| S3 | 4096²，Normal组内全幅红色子层，链接有效蒙版，中心黑色孔；I CPU，W常驻 | 同S2；移动子层，真实层级保持 |
| S4 | 4096²，Normal红色层+有效未链接蒙版，中心黑色孔；两轮CPU回退 | 同S2；无常驻三图，不称GPU预热 |

通过 newDocument/addLayer/bucketFill(0,0) 生成全幅红色，确定的非空栅格范围为 `[0,N)×[0,N)`；不是用一条小笔划冒充大图。S3/S4 的蒙版用合法 beginStroke 在 `(2048.5,2048.5)`、radius90、pressure1、关闭压力尺寸/流量，填一个黑色实心圆孔，其余为默认白蒙版。S3 groupLayer 后选择原子层；S4 setMaskLinked(false)。孔的实际白色像素另作读回验证。4K 是文档大小，源按现有物理显示密度生成，没有改变2048上限或降低采样质量。

起点为文档 `(0.3N,0.4N)`，终点加 `(384,128)`；120个等分位置，由测试专用 Precise QTimer 目标8ms投递，完整 Press/Move/Release 均经原生窗口→现有画布。Qt合成鼠标，不是OS SendInput或实体鼠标。局部浮点坐标按现有 CanvasItem 文档映射和 qRound 得到独立预期整数位移384/128。W先等待有效资产和现有uploads>0；R-S4等待本次明确无source回执。没有生产延迟、processEvents或生产计时器修改。

所有时间来自 steady_clock 纳秒。同步段仅为 sendEvent(window) 进入至返回，JSON追加在段外；真实发送间隔单列。松手收尾分别以 GUI 已接纳的位移/单条历史/关闭状态、及同代且revision到达最终状态的完整视口frame为条件，记录事件通知时刻。**完整帧指正常视口帧，不是4096²屏幕或物理显示完成**。不使用任意frameSwapped做输入完成，不测实体输入到显示延迟。

| 观测点 | 线程与边界/关联 |
| --- | --- |
| move.begin / move.submit | GUI，FFI调用及局部状态段；value=提交sequence，子point保存kind、delta、status；保留BUSY尝试 |
| move.gui.metadata | GUI，更新completed_sequence起至该次元数据回调结束的局部段；子point revision/generation。提交→首次completed>=sequence包含核心排队/处理、worker轮询及GUI投递，不能称纯队列或纯CPU时间 |
| move.worker.decodePreparation / readResident | worker，实际读取/解码已可用包；request或revision+source关联；请求到该点包含后台准备，未拆CPU池等待/执行 |
| move.gui.acceptPreparation / acceptResident / acceptFrame | GUI，原有有效性守卫通过后接收；关联request/source/revision/imageKey |
| move.worker.copyFrame | worker，QImage分配及C ABI读帧尝试，含BUSY退出；hostBytes仅在成功复制后记录 |
| createTextures / uploadBatch / adoptGeometry | render线程，仅读取已有不可变packet或同步阶段安全快照；source/revision关联，GUI不读取图形对象。upload计数是Qt资源更新命令批次已记录，**没有GPU fence时间**，不伪称物理上传耗时或呈现耗时 |
| replaceFrameTexture | render线程，createTextureFromImage替换调用，以imageKey关联；不是GPU执行时长，首次节点创建未纳入此计数 |

不相加嵌套或并行段。心跳8ms仅代理GUI事件循环响应性，采集窗口包括收尾，不能当显示/输入延迟。QTRY仅等待前置或正确性条件；raw.prepare_observation_ms 是等待上界，**不作为准备处理时间**，下表准备采用trace关联的真实接收/命令记录点。计时段没有截图/逐事件打印/同步写盘；记录上限200000，附加观测和心跳上限各20000，本轮溢出均0。默认应用不启用InteractionTrace，也没有新增常开开关。

### 每次运行结果

每个Move统计N=120，实际间隔N=119；Press和Release各一个，逐值列出，不对三个首次值计算p95。完成列是本段关闭屏障完成次数(应为1)，不是120个中间revision都必须显示。F/S/R累计17独立进程、33段已尝试，31段完成、2段取消后超时，另有F-S3-3-W未开始；加O两进程4段均完成。失败未删除、未计通过，成功收尾范围不包含未完成段。所有成功段最终384/128、history+1。

| 运行/段 | 移动N/完成/超时 | Press μs | Move p50/p95/max μs | Release μs | Release→元数据/完整帧 ms | Press→BEGIN回执 ms |
| --- | --- | ---: | --- | ---: | --- | ---: |
| F-S1-1-I | 120/1/0 | 100.4 | 21.7/38.1/66.3 | 20.9 | 30.184/62.58 | 14.09 |
| F-S1-1-W | 120/1/0 | 115.4 | 17.8/39.6/58.9 | 20.3 | 3.3/51.588 | 99.066 |
| F-S1-2-I | 120/1/0 | 94.5 | 18.2/31.5/52.1 | 26.1 | 23.2/55.604 | 15.761 |
| F-S1-2-W | 120/1/0 | 125.5 | 18.2/36.9/50 | 22.5 | 33.298/58.02 | 72.624 |
| F-S1-3-I | 120/1/0 | 101.4 | 27.2/42/75.6 | 25.6 | 19.276/51.551 | 19.149 |
| F-S1-3-W | 120/1/0 | 121.5 | 20.5/35.2/52.8 | 25.6 | 28.41/59.335 | 90.674 |
| F-S2-1-I | 120/1/0 | 118.7 | 22.3/37.8/44.2 | 25.7 | 27.094/395.773 | 11.686 |
| F-S2-1-W | 120/0/1 | 93.2 | 27.1/42.1/68.1 | 6.6 | —/— | 106.379 |
| F-S2-2-I | 120/1/0 | 112.3 | 29.2/42.4/62.7 | 28.1 | 28.547/398.182 | 13.39 |
| F-S2-2-W | 120/1/0 | 94.6 | 21.8/43.3/61.3 | 24 | 16.928/360.479 | 87.582 |
| F-S2-3-I | 120/1/0 | 108.3 | 27/35.9/44.8 | 24.7 | 22.141/375.148 | 6.554 |
| F-S2-3-W | 120/1/0 | 84.1 | 22.2/40.4/48.4 | 17.6 | 32.306/393.853 | 106.079 |
| F-S3-1-I | 120/1/0 | 124 | 30.4/44.3/67.3 | 25.1 | 28.904/701.579 | 12.618 |
| F-S3-1-W | 120/1/0 | 94.5 | 32.6/48.2/105.7 | 19.2 | 16.629/696.514 | 86.903 |
| F-S3-2-I | 120/1/0 | 95.2 | 32.9/50/402.8 | 29.1 | 29.436/716.803 | 12.68 |
| F-S3-2-W | 120/1/0 | 93.2 | 20.1/38.3/66.4 | 14.9 | 32.257/734.831 | 106.982 |
| F-S3-3-I | 120/0/1 | 89.8 | 33.8/53.9/94.5 | 6.9 | —/— | 5.318 |
| F-S4-1-I | 120/1/0 | 149.7 | 26.9/41.1/54.8 | 27 | 21.689/485.854 | 5.603 |
| F-S4-1-W | 120/1/0 | 72.8 | 28.4/44.4/53.9 | 18.1 | 19.977/483.899 | 19.231 |
| F-S4-2-I | 120/1/0 | 80.7 | 27.3/39.9/49.3 | 26.5 | 21.136/502.04 | 21.683 |
| F-S4-2-W | 120/1/0 | 64.5 | 28.1/42.2/54.7 | 16.8 | 20.175/484.026 | 20.481 |
| F-S4-3-I | 120/1/0 | 81.9 | 27.5/44.4/60.5 | 23.8 | 25.692/537.91 | 9.775 |
| F-S4-3-W | 120/1/0 | 70.5 | 28.1/46.3/64.8 | 17.9 | 19.819/500.094 | 19.166 |
| S-S2-1-I | 120/1/0 | 102.2 | 28.7/38.7/51.9 | 32.1 | 16.151/367.3 | 15.841 |
| S-S2-1-W | 120/1/0 | 85.1 | 21.4/39.7/66.1 | 14.6 | 16.926/385.996 | 90.818 |
| S-S3-1-I | 120/1/0 | 83.6 | 29.2/42/81 | 24.4 | 22.211/693.762 | 21.401 |
| S-S3-1-W | 120/1/0 | 101 | 25.8/43.6/101.2 | 15.3 | 29.069/794.964 | 113.99 |
| R-S4-1-I | 120/1/0 | 113.1 | 32.1/47.2/65.1 | 29.7 | 20.058/516.928 | 20.317 |
| R-S4-1-W | 120/1/0 | 104.4 | 37.5/54.6/79.7 | 20.6 | 21.312/790.442 | 21.229 |
| R-S4-2-I | 120/1/0 | 103.1 | 37.1/57.2/82.1 | 25.7 | 25.248/536.941 | 8.751 |
| R-S4-2-W | 120/1/0 | 91.4 | 32.4/41.6/63.6 | 19.4 | 21.234/516.915 | 5.165 |
| R-S4-3-I | 120/1/0 | 147 | 34.2/53.3/112 | 23.4 | 21.41/549.671 | 21.481 |
| R-S4-3-W | 120/1/0 | 100.4 | 31/52.6/85.4 | 26.5 | 22.896/519.268 | 7.16 |
| O-S3-1-I | 120/1/0 | 92.9 | 26.2/38.4/52.8 | 21.8 | 20.173/708.87 | — |
| O-S3-1-W | 120/1/0 | 100.7 | 18.8/30.5/47.3 | 13.7 | 29.56/696.094 | — |
| O-S3-2-I | 120/1/0 | 98.6 | 29.9/40/63.9 | 27.3 | 26.164/714.987 | — |
| O-S3-2-W | 120/1/0 | 88.2 | 21.5/39.9/149.5 | 29.1 | 16.889/698.13 | — |

Press→BEGIN回执使用 move.begin 的sequence匹配后续首次 completed_sequence≥该sequence的GUI元数据，起点为Press dispatch；包含核心处理和投递/GUI可调度性，原始推导保存在 press-observation-analysis.json。立即段约5–22ms，已准备的常驻段约73–114ms；这是每次首操作逐值，未对三个样本夸大分位数。W的心跳max也可达约90–120ms，说明“同步Press很快”不等于“开始已被及时观察”。当前不能拆出后台或渲染同步的各自贡献。

#### 节奏、事件循环和发布数量

下表的copy是分配/读帧**尝试**，换纹理是已有正常帧纹理替换，采用几何是实际render sync的revision段。提交数量包含关闭提交及BUSY尝试；不是“丢输入数”。相同绝对终值由关闭屏障保证，原有16ms GUI最新值合并和actor相邻更新合并均未改变。O关闭trace，因此追踪计数0/—代表未测，不代表产品没有执行。

| 运行/段 | 发送间隔N；p50/p95/max ms | 心跳N；p50/p95/max ms | 变更/提交 | 完成回执观察 p50/p95/max ms | copy尝试/换纹理/采用几何 |
| --- | --- | --- | --- | --- | --- |
| F-S1-1-I | 119；7.998/8.148/8.768 | 127；8.005/8.215/8.763 | 120/61 | 16.001/16.598/16.72 | 57/20/0 |
| F-S1-1-W | 119；13.788/16.841/50.118 | 130；13.027/16.829/99.024 | 120/92 | 16.567/17.049/50.127 | 2/0/76 |
| F-S1-2-I | 119；8/8.421/21.446 | 126；8/8.383/21.509 | 120/61 | 16.002/16.387/22.394 | 57/21/0 |
| F-S1-2-W | 119；13.503/16.739/16.922 | 129；12.849/16.715/72.628 | 120/91 | 16.36/17.019/17.784 | 2/0/78 |
| F-S1-3-I | 119；8/8.562/9.053 | 126；7.996/8.399/9.175 | 120/60 | 15.993/16.451/16.691 | 55/20/0 |
| F-S1-3-W | 119；12.325/17.038/46.158 | 130；11.806/17.037/90.603 | 120/86 | 16.582/17.077/49.955 | 2/0/73 |
| F-S2-1-I | 119；8/8.436/8.807 | 169；7.999/8.178/8.807 | 120/61 | 15.996/16.491/16.597 | 43/16/0 |
| F-S2-1-W | 119；8.002/8.73/33.322 | 11224；8.003/8.63/106.319 | 2/2 | 13.503/16.505/16.505 | 2/0/3 |
| F-S2-2-I | 119；7.997/8.48/9.059 | 169；7.995/8.49/9.126 | 120/61 | 15.999/16.469/16.609 | 42/15/0 |
| F-S2-2-W | 119；13.065/16.759/49.925 | 164；8.027/16.745/87.667 | 120/77 | 16.565/17.15/50.296 | 1/0/72 |
| F-S2-3-I | 119；8.003/8.252/8.735 | 166；8/8.34/8.706 | 120/60 | 16.002/16.35/23.161 | 42/15/0 |
| F-S2-3-W | 119；13.452/17.091/33.366 | 170；8.028/16.744/106.013 | 120/88 | 16.61/17.514/33.467 | 2/0/75 |
| F-S3-1-I | 119；8.002/8.388/9.2 | 207；8/8.428/9.199 | 120/61 | 16.014/16.555/18.371 | 35/14/0 |
| F-S3-1-W | 119；13.301/17.03/49.091 | 206；8.031/16.819/86.894 | 120/83 | 16.635/17.836/48.079 | 2/0/74 |
| F-S3-2-I | 119；7.996/8.603/9.073 | 209；8.004/8.633/10.349 | 120/61 | 16.008/16.378/16.868 | 34/14/0 |
| F-S3-2-W | 119；12.981/16.785/33.353 | 209；8.023/16.709/106.899 | 120/82 | 16.624/17.035/33.338 | 2/0/73 |
| F-S3-3-I | 119；8.009/8.542/9.028 | 11248；8.005/8.641/11.572 | 46/24 | 15.983/16.157/16.645 | 11/6/1 |
| F-S4-1-I | 119；7.999/8.113/8.989 | 180；7.998/8.121/9.056 | 120/61 | 15.998/16.064/16.745 | 38/15/0 |
| F-S4-1-W | 119；7.995/8.222/8.779 | 180；7.996/8.359/8.79 | 120/60 | 15.995/16.529/16.87 | 38/15/0 |
| F-S4-2-I | 119；7.998/8.165/9.037 | 182；7.999/8.123/9.034 | 120/60 | 15.994/16.523/16.648 | 38/15/0 |
| F-S4-2-W | 119；8.005/8.251/8.667 | 180；7.996/8.203/8.905 | 120/60 | 15.993/16.595/16.702 | 39/16/0 |
| F-S4-3-I | 119；7.997/8.601/9.156 | 187；8.003/8.453/9.156 | 120/61 | 15.988/16.08/16.639 | 40/16/0 |
| F-S4-3-W | 119；8/8.24/8.486 | 182；7.998/8.335/8.91 | 120/60 | 15.992/16.17/16.538 | 40/16/0 |
| S-S2-1-I | 119；8.003/8.612/8.662 | 165；8.002/8.577/8.836 | 120/60 | 15.991/16.698/16.982 | 42/16/0 |
| S-S2-1-W | 119；13.741/17.291/33.248 | 171；8.287/16.73/90.809 | 137/88 | 16.636/17.998/33.273 | 2/0/76 |
| S-S3-1-I | 119；8.004/8.583/8.796 | 206；8.002/8.591/8.895 | 129/60 | 15.983/17.12/18.595 | 33/14/0 |
| S-S3-1-W | 119；11.827/16.743/50.57 | 221；8.026/16.652/113.809 | 120/80 | 16.608/17.288/50.543 | 2/0/70 |
| R-S4-1-I | 119；8.001/8.646/10.461 | 184；7.994/8.618/10.386 | 120/60 | 15.977/16.532/16.938 | 37/15/0 |
| R-S4-1-W | 119；8.002/8.488/8.755 | 218；7.999/8.58/9.614 | 120/60 | 15.985/16.636/16.791 | 33/13/0 |
| R-S4-2-I | 119；7.993/8.738/11.61 | 187；7.995/8.703/11.699 | 120/61 | 15.978/16.827/17.095 | 34/14/0 |
| R-S4-2-W | 119；8.008/8.731/8.868 | 184；8.007/8.717/9.696 | 120/60 | 15.988/16.658/20.765 | 37/15/0 |
| R-S4-3-I | 119；7.998/8.413/8.948 | 188；7.995/8.266/8.945 | 120/60 | 15.998/16.59/16.941 | 36/15/0 |
| R-S4-3-W | 119；8.001/8.449/10.786 | 184；7.998/8.452/10.838 | 120/60 | 15.983/16.849/23.626 | 37/15/0 |
| O-S3-1-I | 119；7.999/8.165/8.694 | 208；7.993/8.275/9.268 | 0/0 | —/—/— | 0/0/0 |
| O-S3-1-W | 119；12.488/16.885/47.477 | 206；8.043/16.728/97.406 | 0/0 | —/—/— | 0/0/0 |
| O-S3-2-I | 119；8.003/8.547/8.935 | 209；8.005/8.546/8.99 | 0/0 | —/—/— | 0/0/0 |
| O-S3-2-W | 119；13.621/16.768/33.398 | 212；8.02/16.71/103.739 | 0/0 | —/—/— | 0/0/0 |

#### 准备与纹理复用

I每次按下均无准备资产，不能称为已预热；这确实捕获了不等待准备的CPU路径。成功W-S1/S2/S3在按下前已具备源和上传标记，拖动全程只采用该source，已有upload=1且不再增长，新建常驻纹理/上传均0。正常完整帧收尾的复制/纹理恢复另算。R-S4请求→GUI接收的是**无source**结果，进一步确认是有效固定蒙版回退，非“GPU还没热”。

| 运行后续段 | 请求→GUI接受 ms | 请求→上传命令记录结束 ms | 按下已有上传批次 | 拖动区间新建纹理/上传批次 |
| --- | ---: | ---: | ---: | --- |
| F-S1-1-W | 112.885 | 125.487 | 1 | 0/0 |
| F-S1-2-W | 95.406 | 104.148 | 1 | 0/0 |
| F-S1-3-W | 113.819 | 126.397 | 1 | 0/0 |
| F-S2-1-W | 124.521 | 137.149 | 1 | 1/1 |
| F-S2-2-W | 103.668 | 116.333 | 1 | 0/0 |
| F-S2-3-W | 175.403 | 188.121 | 1 | 0/0 |
| F-S3-1-W | 153.069 | 166.02 | 1 | 0/0 |
| F-S3-2-W | 174.941 | 187.723 | 1 | 0/0 |
| F-S4-1-W | — | — | 0 | 0/0 |
| F-S4-2-W | — | — | 0 | 0/0 |
| F-S4-3-W | — | — | 0 | 0/0 |
| S-S2-1-W | 168.846 | 181.477 | 1 | 0/0 |
| S-S3-1-W | 184.214 | 195.754 | 1 | 0/0 |
| R-S4-1-W | 10.767 | — | 0 | 0/0 |
| R-S4-2-W | 10.888 | — | 0 | 0/0 |
| R-S4-3-W | 11.039 | — | 0 | 0/0 |

成功常驻W的实际几何采用次数约70–80多次/120移动，四顶点、同源纹理复用；与CPU的较少frame发布不是一对一输入丢失。原始CSV保存各段copy/geometry/create/upload的N及p50/p95/max和成功host-copy字节，bytes不是GPU传输字节或显存占用。render范围只覆盖已记录调用，不将其累加为端到端时间。

### 正确性、异常与诊断扰动

- 每个成功宿主进程还在计时区间外抓取真实窗口像素，核对移动左侧露白、内容为红、链接孔随移动/固定孔不动，撤销恢复红色、重做露白，取消后像素/位移不变且不增历史。没有只验证图层getter。计时段未读回像素；松手前的真实预览由下列现有专项独立覆盖。
- `move-regressions.txt`：原生D3D11复合图层10行、固定自身/祖先蒙版4K两行通过；预热4K一行失败，合计12功能数据行通过/1失败，init/cleanup另计。该项单独 `prewarm-standalone.txt` 1功能通过，**没有把最初失败改成通过**。首次失败在移动后像素断言，不是B2记录的两个旧UI失败；原因未确认，也没有准确无诊断产品独立构建来认定其来源，保留偶发风险。
- Rust `prepared_layer_move_is_density_preserving_and_bound_to_target_revision` 1通过：替换目标/request后旧读取BUSY，BEGIN消费同source，COMMIT后旧revision准备不可读。`generation-regression.txt` 中 `viewport_replacement_generation_and_disabled_slots_reject_old_frames` 1通过：旧generation/视口request帧不会接管。准备后台的generation比较以及GUI接收前guard另做代码核查；**没有专门强制命中旧准备任务恰好跨newDocument完成的竞态**。
- F-S2-1-W与F-S3-3-I原始日志是 `!timedOut` 失败：120次发送仍保留，但中途有kind6(CANCEL)，active关闭、位移恢复0、历史未增加，故期待提交的屏障不成立，90秒测试超时。不是90秒同步输入卡顿；GUI心跳仍运行。未采到具体取消入口事件，失焦/失抓/其他生命周期原因尚不能定论。未增加产品等待或改变取消策略。S补充两个进程成功，不替代这两条失败。F-S3-3没有执行后续段，不能算0耗时或跳过通过。
- 最初 `pilot-s1` 另有测试坐标错误：S1目标点也位于移出区域，却期待红色。修正读回点后通过；旧文件保留，非产品缺陷证据。pilot-all/pilot-final/fallback-pilot是工具试跑，不与正式样本叠加。
- F-S4最初spy包含关闭工具时clear通知，不足以证明新回执。198b21a只修工具监听起点，R三次均明确收到无source回执并通过。旧F-S4的CPU执行/终值证据保持，但不重新标成R工具测量。
- O只跑S3两次、同一EXE和相同宿主输入/像素验证，trace关闭。I的Move p95 38.4/40.0μs，W为30.5/39.9μs；开启时成功S3 I为42.0–50.0μs、W为38.3–48.2μs。少量对照支持观测存在开销，不能声称零扰动或把差值全归因于诊断。关闭时收尾/心跳也保留在表内。
- 未运行全量tools/check.py、A性能矩阵、新CI、软件后端矩阵或B2两个已知失败。没有改变CPU/GPU资格、源尺寸、线程池、输入合并、预热或Rust算法。

### 结论和下一阶段候选

**已证实行为**：第一次按下的同步调用约0.08–0.15ms，无资产时同步调用不等待准备完成；异步BEGIN完成仍需等待观察，已准备常驻段甚至可观察到约73–114ms起始区间；成功Move p95通常约0.032–0.050ms。即时拖动实际走CPU；准备完成的兼容S1–S3走常驻同源四顶点，固定有效未链接蒙版S4回退CPU。单条历史、终值、撤销重做和取消恢复已在成功运行及专项验证。没有据此宣称资源准备对所有机器/真实场景无影响。

**有测量支持的重点区间**：成功4K松手→GUI元数据通常约17–33ms，→完整视口接收约0.36–0.80s；S1约0.05–0.06s。Qt worker读帧尝试p95通常约0.3–0.6ms，常驻拖动并未反复创建纹理，不能把数百毫秒都归咎于Qt纹理上传。代码核对：关闭后恢复普通renderer任务；拖动CPU路径render_interactive，常驻时不发相同CPU帧任务。相关性支持优先检查关闭后的正常帧任务/发布链，**不能据当前记录证明CPU计算独占了全部等待**。

**尚未验证的假设**：CPU池排队、普通合成执行、旧job结束/替换、floor/request选择各贡献多少；两次意外CANCEL的具体入口；首次驱动/磁盘冷页、实体鼠标手感、真实学生层栈、真实屏幕显示延迟。未清OS缓存，未切GPU，没有学生资源或数位板数据；本轮不是这些环境的替代验收。

最多两个候选，均未实施：

1. **优先：拆清松手后的完整视口任务排队→执行→发布→接收区间**，按已有generation/request/revision补最小核心任务观测，再判断是否有多余重建或过时任务等待。原因是稳定的数百毫秒收尾明显大于同步输入及Qt读帧调用，覆盖S2/S3/S4，而常驻源复用已实际成立。
2. 拆清已准备常驻首操作的约73–114ms BEGIN回执/GUI心跳间隔，核对核心完成时刻与GUI/render同步边界；没有证据前不调16ms合并或预热策略。两次CANCEL及像素专项偶发失败也必须保留有限生命周期记录来排除干扰，不能写成学生卡顿根因。

### 复制命令

在已有英文入口、已激活的MSVC环境运行(复用本地Qt/Ninja PATH)：

```powershell
cmake --preset build
cmake --build build --target qt_layer_move_baseline qt_transform_tests -j 2
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c1/<新目录> --repeats 3 --trace
# 代表场景关闭诊断；输出目录必须全新
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c1/<新关闭目录> --scenes 3 --repeats 2
# 本轮198b21a只重跑受影响S4；前面F/S/O实际使用b2c2fa9，不能宣称全表由新工具重测
python tools/measure_layer_move.py build/bin/Release/qt_layer_move_baseline.exe artifacts/issue-2-main-c1/<新S4目录> --scenes 4 --repeats 3 --trace
```

Runner设置进程级windows/d3d11并验证实际初始化；隔离APPDATA/LOCALAPPDATA/TEMP/QML缓存、PaintCoreClient临时ini。输出目录存在即排他拒绝，不删除旧证据。专项命令：

```powershell
# 先把已有Qt bin加入当前PATH，并设置QT_QPA_PLATFORM=windows、QSG_RHI_BACKEND=d3d11
build/bin/Release/qt_transform_tests.exe prewarmed4kResidentMoveReusesFullQualityTexturesAndRestoresFullFrame complex4kLayerMoveRestoresFullFramesAndHistory compoundLayerMovesKeepResidentSources -o artifacts/issue-2-main-c1/<新日志>.txt,txt
cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session prepared_layer_move_is_density_preserving_and_bound_to_target_revision --locked -- --exact
cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session viewport_replacement_generation_and_disabled_slots_reject_old_frames --locked -- --exact
```

C1只提交/推送Fork，无PR、无develop合并、无Issue关闭，不进入C2。实体数位板当前不可用不阻塞本次调查；B1/B2实机边界继续保留。


### 2026-10-23：C1 审计收尾（保留上述历史表）

审计起点 `6a11ecbe6da7750414eee871916bbcfcf71b1285`；产品仍为 `b948dccbc2fd767af3a999ee9a03e108455c44cb` 加默认关闭诊断，未改性能策略。收尾代码与本节同一提交。完整证据使用独立忽略目录 `artifacts/issue-2-main-c1-audit/`，没有覆盖F/S/R/O、原两次取消失败或运行包。

#### 统计解释更正

原表copy/纹理/几何/提交指标的窗口是 **Press→最终完整帧接收的总区间**，包括持续拖动与Release后收尾，不能称为“拖动期间成本”。原字段及数字保留；runner加显式legacy总区间说明，新 `audit` 独立分为准备、操作开始(Press→首Move)、持续拖动(首Move→Release)、Release/COMMIT收尾。跨界span完整列入cross_boundary_spans，不分摊、不重复计入某一阶段；跨观察端点也标出outside_observation。

离线命令：

```powershell
python -m unittest discover -s tools -p test_measure_layer_move.py -v
python tools/measure_layer_move.py --reanalyze artifacts/issue-2-main-c1/formal-trace artifacts/issue-2-main-c1/supplement artifacts/issue-2-main-c1/fallback-ack artifacts/issue-2-main-c1/diagnostics-off --audit-output artifacts/issue-2-main-c1-audit/<全新目录>
```

4项离线测试通过，覆盖分段、跨界、多准备请求/非目标帧、取消/不完整。`offline-v2-boundaries/audit.json`重算37段，每源文件保留SHA256。10段可通过source子point→acceptPreparation.request→同request的请求point严格关联准备，其余27段未测，不取附近第一个回调。历史37段均缺最终frame/generation完整身份，严格帧关联均标未测；原完成条件/相对观察时长没有因此被抹掉，但不能补造完整帧票据。

例：F-S2立即三次读帧尝试在持续拖动段为40/39/40，收尾为2/3/1；F-S2成功后续两次持续拖动均0，收尾均1。旧总区间p95不是收尾p95。本次只重算有字段的部分，未重跑原矩阵。

#### 输入节奏边界

轨迹由GUI QTimer驱动，**不是恒定125Hz外部输入**。Press→首Move、首末Move总时长、实际间隔与相对原8ms计划延后分开；同步sendEvent仍是调用进入到返回，不包含事件循环未调度时间。计划原点是Press返回(旧记录由start+sync_us重建)，第i个Move计划为原点+i×8ms；并未补发积压事件或另建系统输入发生器。

| 历史运行 | Move数 | Press→首Move ms | 首末Move ms | 实际间隔p50/p95/max ms | 最终相对计划延后 ms |
| --- | ---: | ---: | ---: | --- | ---: |
| formal-trace/s1-run-1 immediate | 120 | 8.463 | 951.820 | 7.998/8.148/8.768 | 0.182 |
| formal-trace/s1-run-1 subsequent | 120 | 99.001 | 1322.787 | 13.788/16.841/50.118 | 461.672 |
| formal-trace/s1-run-2 immediate | 120 | 7.631 | 960.474 | 8.000/8.421/21.446 | 8.011 |
| formal-trace/s1-run-2 subsequent | 120 | 72.539 | 1254.577 | 13.503/16.739/16.922 | 366.990 |
| formal-trace/s1-run-3 immediate | 120 | 8.086 | 952.001 | 8.000/8.562/9.053 | -0.014 |
| formal-trace/s1-run-3 subsequent | 120 | 90.579 | 1261.420 | 12.325/17.038/46.158 | 391.878 |
| formal-trace/s2-run-1 immediate | 120 | 7.377 | 952.788 | 8.000/8.436/8.807 | 0.046 |
| formal-trace/s2-run-1 subsequent | 120 | 106.300 | 997.881 | 8.002/8.730/33.322 | 144.087 |
| formal-trace/s2-run-2 immediate | 120 | 8.582 | 951.445 | 7.997/8.480/9.059 | -0.085 |
| formal-trace/s2-run-2 subsequent | 120 | 87.642 | 1279.986 | 13.065/16.759/49.925 | 407.533 |
| formal-trace/s2-run-3 immediate | 120 | 7.381 | 952.807 | 8.003/8.252/8.735 | 0.080 |
| formal-trace/s2-run-3 subsequent | 120 | 105.998 | 1270.483 | 13.452/17.091/33.366 | 416.397 |
| formal-trace/s3-run-1 immediate | 120 | 7.446 | 952.362 | 8.002/8.388/9.200 | -0.316 |
| formal-trace/s3-run-1 subsequent | 120 | 86.779 | 1298.267 | 13.301/17.030/49.091 | 424.952 |
| formal-trace/s3-run-2 immediate | 120 | 7.541 | 952.648 | 7.996/8.603/9.073 | 0.093 |
| formal-trace/s3-run-2 subsequent | 120 | 106.881 | 1230.203 | 12.981/16.785/33.353 | 376.991 |
| formal-trace/s3-run-3 immediate | 120 | 7.495 | 952.135 | 8.009/8.542/9.028 | -0.460 |
| formal-trace/s4-run-1 immediate | 120 | 8.369 | 951.637 | 7.999/8.113/8.989 | -0.144 |
| formal-trace/s4-run-1 subsequent | 120 | 8.130 | 951.562 | 7.995/8.222/8.779 | -0.380 |
| formal-trace/s4-run-2 immediate | 120 | 8.539 | 951.544 | 7.998/8.165/9.037 | 0.003 |
| formal-trace/s4-run-2 subsequent | 120 | 7.760 | 952.365 | 8.005/8.251/8.667 | 0.061 |
| formal-trace/s4-run-3 immediate | 120 | 7.612 | 952.578 | 7.997/8.601/9.156 | 0.108 |
| formal-trace/s4-run-3 subsequent | 120 | 8.345 | 951.230 | 8.000/8.240/8.486 | -0.495 |
| supplement/s2-run-1 immediate | 120 | 7.978 | 952.709 | 8.003/8.612/8.662 | 0.585 |
| supplement/s2-run-1 subsequent | 120 | 90.721 | 1309.510 | 13.741/17.291/33.248 | 440.146 |
| supplement/s3-run-1 immediate | 120 | 8.223 | 952.286 | 8.004/8.583/8.796 | 0.426 |
| supplement/s3-run-1 subsequent | 120 | 113.792 | 1230.415 | 11.827/16.743/50.570 | 384.106 |
| fallback-ack/s4-run-1 immediate | 120 | 7.571 | 952.187 | 8.001/8.646/10.461 | -0.355 |
| fallback-ack/s4-run-1 subsequent | 120 | 8.012 | 952.034 | 8.002/8.488/8.755 | -0.059 |
| fallback-ack/s4-run-2 immediate | 120 | 8.581 | 951.485 | 7.993/8.738/11.610 | -0.037 |
| fallback-ack/s4-run-2 subsequent | 120 | 8.978 | 951.467 | 8.008/8.731/8.868 | 0.354 |
| fallback-ack/s4-run-3 immediate | 120 | 8.344 | 952.076 | 7.998/8.413/8.948 | 0.273 |
| fallback-ack/s4-run-3 subsequent | 120 | 7.979 | 952.393 | 8.001/8.449/10.786 | 0.271 |
| diagnostics-off/s3-run-1 immediate | 120 | 8.169 | 951.928 | 7.999/8.165/8.694 | 0.004 |
| diagnostics-off/s3-run-1 subsequent | 120 | 96.208 | 1304.414 | 12.488/16.885/47.477 | 440.521 |
| diagnostics-off/s3-run-2 immediate | 120 | 7.564 | 952.088 | 8.003/8.547/8.935 | -0.447 |
| diagnostics-off/s3-run-2 subsequent | 120 | 103.721 | 1316.627 | 13.621/16.768/33.398 | 460.260 |

这些数字解释了常驻开始73–114ms观察的一部分属于发生器随GUI延后；不能把该值全称为核心BEGIN执行时间。来源与调度原因仍需其他边界，本轮C2-A优先解释稳定的松手收尾。

#### 明确终态与局部取消记录

新raw schema2区分committed/unexpected_cancel/product_error/timeout。PaintCoreClient只在成功提交的COMMIT/CANCEL sequence被核心completed确认、移动flag已关闭且该序列无错误时保存本地回执；宿主结合generation与先前receipt判定。active=false不足以判取消。错误保留last_error；没有可靠回执则保留timeout。意外取消停止计时器，保留实际已发Move、接受/来源字段、位移、历史与回执；必要的取消完整帧恢复另用2秒有界观察，不计为提交完成。没有忽略失焦/失抓或修改取消策略。

Canvas局部默认关闭记录覆盖Window/ApplicationDeactivate、Ungrab、Escape、显隐/交互、client/window变更、销毁及实际proximity入口；含canvas/window/client/笔设备身份、generation和当时sequence。后端错误也有局部点，不监听系统键盘或文本。

验证：`smoke/s2-run-1`两段committed、真实像素/撤销重做/取消专项通过，最终帧可按view/generation/request/revision/frame五元组唯一关联。`cancel-boundary`用宿主专用Qt WindowDeactivate注入(不是环境干扰或实体事件证据)，提交场景按预期失败：15个Move、CANCEL回执sequence15、kind6、位移0、history+0、非timeout；实际入口为move.cancel.WindowDeactivate。验证脚本核对了上述值。历史F两次失败缺原因字段，仍不能追溯声称是相同入口。

#### 像素失败限定复核

原完整 `move-regressions.txt` 显示预热用例是init之后第一个功能用例，失败于移动后抓图中的white(100,1080)/red(800,1080)/white(2384,1080)联合断言；日志只知未准备阶段233ms、准备/上传观察390ms、gpu=true，**未保存三个实际颜色及取消入口，不能判断是哪一点或因何失败**。后续复杂/复合用例的顺序不可能作为该次之前的污染证据。

准确b948dcc独立检出 `E:\Git\DrawVerse-c1-audit-baseline`，独立CMake build和Cargo target，复用SDK与复制的依赖缓存，未混用二进制。`pixel-controls/results.json`含二进制SHA、源码HEAD、命令与日志；C1-off为本次审计产品/测试源码的诊断关闭构建，其ui/src差异摘要另保存，不能冒充原6a11ecb的旧二进制。

| 产品/条件 | 顺序 | 本次功能数据行 | 结果 |
| --- | --- | ---: | --- |
| 准确b948dcc无C1埋点 | 原相关顺序：prewarmed→complex4k→compound | 13 | 通过 |
| 准确b948dcc无C1埋点 | prewarmed单独 | 1 | 通过 |
| C1审计版，诊断关闭 | 同一相关顺序 | 13 | 通过 |
| C1审计版，诊断关闭 | prewarmed单独 | 1 | 通过 |

每组一次，init/cleanup不计入28个功能数据行。**本次未复现，原失败保留；分类为有限复测仍未归因。** 没有证据支持夹具问题、准确基线产品问题或C1回归中的任一项，未改夹具、像素断言、终值、历史或纹理复用条件。没有因此宣称已证明无问题，也不将B2两个既有失败混入本次。

C1收尾仅推送Fork，不合并。后续C2-A从本收尾准确HEAD建立，暂依赖尚未合并C1；无优化、无PR、无Issue关闭。


## <a id="long-task-resource-budget-validation"></a>长任务资源预算验收（2026-10-21）

### 共享结果历史扩展

已将变换/整图翻转/栅格化的LayerEdit及桶Stroke接入同一分页结果引用；选区计账包含真实遮罩内存。核心结果六项、历史五项、直接跳转三项、进度一项、公开变换七项、原生三项与两后端Qt各九行通过，四ABI/严格Clippy/格式/生成头/Release通过。75MiB固定热样本物化275.930→0.129ms，仅核心物化，非端到端。完整证据及冷页失败/置入源/选区/预算边界见[历史存储验收](document.md#2026-10-21长任务共享结果历史扩展)。ABI1.75/state45保持；会话字段与其他命令、完整8K/16K及实体持续时延仍待。

对应 [设计](../tools/long-task-resource-budget-design.md)。

### 本轮完成

- `paint-ops::batching::plan_batch`：批次折半，顺序/覆盖保持，单元仍超限返回流式后备标记；空输入不调用规划器。
- `RemapOp::try_pixel_with`：按需源读取与既有 CPU 算子共享双线性/三次采样、原像素/选区混合、预览步长公式。
- 液化：带符号极值/原像素支撑范围、自适应暂存批次；单瓦片超过 2048 源瓦片时使用最多 64 个源瓦片读取 pin 的 CPU 后备；缓存逐个淘汰，避免清空重载。最终和软件预览输出使用文档逻辑瓦片配额，取消独立的 8192 输出瓦片限制。

### 验证

- `cargo test -p paint-ops --locked`：9 单元、5 operators、10 SDF 通过。
- 核心 adaptive_tests 3 项通过：既有网格细化与画布外历史；2304 个逻辑源瓦片触发真实 2048 暂存门槛，单瓦片后备与独立 CPU 双线性/三次/选区/步长采样完全相同，真实 remap 输出一致；较大普通批次拆小；8K/16K 分别规划 16384/65536 个输出瓦片，文档配额不足仍明确失败。
- 核心公开 liquify：11 通过，1 手动性能项未运行；既有像素摘要、画布外恢复、取消、历史、低资源失败保持。
- 原生 `liquify_abi_validation_preview_cancel_and_single_history`：1 项通过。
- 软件 Qt `maximumLiquifySizePublishesPixelsAndKeepsLocalAndDocumentHistory` 通过；D3D11 同项与常驻网格预览 2 项通过，含 15000px 笔径。约 50ms 的回执测量包含测试轮询，不等同真实输入时延。
- 四 ABI 顺序通过；严格 Clippy 与格式通过；完整 Windows Release 成功，输出 `build/qt/bin/Release/drawverse.exe`，ABI 1.74/笔刷 state44/格式保持。

### 边界与未完成

8K/16K 本轮验证的是范围规划，不是整图物化耗时或实体设备连续交互。2304 源瓦片回归共享测试像素，检验暂存与采样正确性，不是实际 2304 块独立纹理的峰值内存基准。文档配额、驻留页预算、磁盘容量、位移场/输入工作量等现有保护仍存在；不能称所有大图路径都已流式化。

未完成：笔刷切换卡顿根因和修复；热历史保留/冷历史后台恢复的进一步优化；其他长任务对本轮规划器的迁移；任意 OS OOM、全量、跨平台和 16K 实体持续性能。调查失败的试验不计入验收。

### 2026-10-21 已完成液化的分页结果历史

- 大结果通过 StoredCommand::prepare_result_in 保留受当前 PagePool 管理的 Arc 瓦片。引用元数据和历史步数有预算，像素没有额外 pin，仍受文档驻留/暂存限制。其他命令保留原编码行为。
- 新核心三项：真实液化在低历史预算下生成 Paged 记录，反复直接历史跳转/撤销/重做保留原 before/after 身份与 redo 分支；驻留仅 1 瓦片时冷读取和结果保持、驻留回到预算；损坏冷页后原子保留瓦片映射、修订、dirty 与历史栈。
- 新存储两项：未托管/其他文档瓦片或元数据超预算回退编码，写失败明确报错；元数据预算淘汰最旧记录并释放身份。原液化编码写失败用例改验“不需要第二份编码文件仍可成功”，取消及最终像素精确 undo/redo 保持。
- 最终 Release 定向回归：液化结果 4 项、历史存储单元 10 项、公开液化 11 项、公开 history_storage 3 项及 paging 3 项通过。公开液化的既有手动性能项未运行。
- 另显式运行手工 Release 比较：600 块变化、before+after 共 75MiB 逻辑像素、64MiB 历史预算、4096 驻留瓦片。旧编码准备 358.227ms，引用准备 0.065ms；各五次物化中位数 581.150ms 与 0.113ms。验证引用身份保持。此为热数据核心物化，不包含 UI 渲染、完整 undo/redo 或磁盘冷页时延，不是 PS 性能数字。
- 原生 liquify_abi_validation_preview_cancel_and_single_history 一项通过。
- 最终 Qt：软件液化发布/局部与全局历史 1 项、直接历史选择 1 项通过；D3D11 同两项及常驻网格显示 1 项通过（含 15000px 笔径）。这些共享界面用例不是 75MiB Paged 历史 UI 时延基准。四 ABI 顺序通过；完整 Windows Release/生成头通过，产物 build/qt/bin/Release/drawverse.exe，ABI1.74/state44/VBR 不变。
- 格式及生产 paint-ffi lib 严格 Clippy 通过。扩大到 paint-core --tests 的严格 Clippy 被未修改的四个既有问题阻断：transform_preview 两个 unnecessary_cast、history_travel 的 clone_on_copy、liquify_operators 的 items_after_test_module。初次宽范围 debug 单元测试在旧液化编码断言失败后停止；更新为分页结果契约后定向项通过，未完成全量套件验收。

尚未覆盖：完整 8K/16K 多层物化和历史、任意 OS OOM、实体连续输入、跨平台；液化会话字段历史及其他长任务结果类型未迁移。暂存不足自动释放旧历史后重试仍待，实际物理存储仍可能成为限制。


### 2026-10-21 严格检查阻塞修复

已修复上述四处既有Clippy阻塞：变换预览测试只移除实际i32坐标的冗余转换（另一处u32转i32保留）；DocumentOptions按Copy直接传值；将液化adaptive_tests移至文件末尾。核对液化生产代码和测试模块内容均保持，仅调整模块位置，不新增allow或关闭检查。

cargo fmt --all -- --check 与 cargo clippy --workspace --all-targets --locked -- -D warnings 均通过，扩大检查覆盖测试、示例等全部目标。实际Rust模块路径的定向回归：document::transform::preview 9项、document::history_travel 3项、document::liquify::operators::adaptive_tests 3项通过，无忽略。最初按文件名过滤的两条命令命中0项，不计验收；修正为模块路径后重跑。

本项仅调整测试，运行时算法/ABI1.74/state44/格式保持，不重复四ABI或重建Release；本轮前两项Qt修复已完成Windows Release、两后端各九项回归，产物 build/qt/bin/Release/drawverse.exe。未宣称全量测试运行通过，8K/16K仍仅包含规划回归，首次加载与其他长任务迁移等剩余边界不变。

### 2026-10-21 液化会话位移场历史分块读写

会话字段每块改为4KiB有界读写，保持原小端浮点编码、完整校验和及两侧有限/范围校验。读取仅为需要恢复的一侧分配位移数组，未使用的一侧仍逐值校验。不是字段引用历史迁移，也没有新增无预算缓存。

- 核心液化单元16通过/2手工项忽略、公开液化11通过/1忽略；新增逐位字节兼容、截断/非法浮点与有效校验和但未使用侧损坏的原子回滚测试。
- 显式Release字段负载：64块、每个检查点前后共4MiB、4检查点、五次中位数。六次直接跳转累计跨20条：内存174.236→109.497ms，磁盘后备274.228→174.277ms；单检查点提交内存6.743→5.938ms、磁盘17.187→17.591ms，磁盘写入基本持平。磁盘处于OS热缓存，且只测字段处理，不代表UI、完整像素重采样或物理冷盘速度。
- 原生液化1、软件Qt液化发布/事务2及直接历史1通过；D3D11液化发布/常驻网格2及直接历史1通过。D3D11事务用例在3955行等待focus模式像素帧修订失败，两次复现；旧build/qt的改动前程序同项同位置也失败，记录为既有问题，不能称该项通过。
- 四ABI、paint-core/paint-ffi所有目标严格Clippy、fmt、完整Release及Debug应用构建通过。标准输出build/bin/Release/drawverse.exe；ABI1.75/state45不变。

日志：artifacts/liquify-fields-{before,after,core,public,native,clippy,abi}.txt及对应ui/workflow/build日志。未验收完整8K/16K、冷盘或实体持续交互。套索液化、翻转历史、结束编辑焦点及变换首次资源准备按用户新增问题继续处理。

### 2026-10-22 液化会话字段引用

- `FieldHistory` 在原每步字段预算内保留变化表和两侧不可变数组；容量/两侧元数据保守计费，超预算继续原编码与磁盘后备。未新增无界缓存，未提高原步数/磁盘限制，未改ABI1.79/state45。
- 核心液化23通过/2手工项忽略、公开液化11通过/1手工项忽略、原生液化1通过；新增五项字段测试和一项真实文档对照。覆盖负坐标与浮点逐位、写时复制/身份、容量与预算边界、两侧非法值、增删字段、引用/磁盘混合及释放、重建后redo分支/最终提交/全局撤销重做；既有细化/画布外恢复、写失败重试、损坏未使用侧、跳转失败回滚保持。
- 同机Release，64块位移场、每检查点两侧共4MiB、4条记录、五轮中位数：预算内单检查点8.379→0.526ms，六次直接跳转（累计跨20条）160.736→0.044ms。超预算磁盘后备仍使用原编解码/校验，本轮测得18.865ms/176.508ms；不以该波动宣称磁盘路径加速。这里只测会话字段处理，无像素重采样/Qt显示，磁盘为OS热缓存，不代表UI、物理冷盘或完整8K/16K手感。
- 严格Clippy（paint-core/paint-ffi所有目标）、fmt与生成头检查通过。日志：`artifacts/liquify-field-references-{before,after,core-final,public,native,clippy-final,header}.txt`。首次基准命令误构建无关全部集成目标，确认本轮Cargo/子进程身份后停止，改为`--lib`完成基准，未将中断算作通过。
- 完整Release通过并部署到`build/bin/Release/drawverse.exe`；软件实际窗口：2000px局部/全局历史1、三scope直接跳转1、62QML源码/字节码1、2048×1536羽化套索液化1均通过。D3D11同四项加2000/15000px常驻网格显示1通过，含确认/取消、选区保护与最终像素。四ABI顺序通过；日志为`liquify-field-references-{release,ui-software,ui-d3d11,workflow-software,workflow-d3d11,selected-software,selected-d3d11,abi}.txt`。
- H1字段引用已接入，超预算冷记录仍需校验IO；未宣称所有长历史跳转或8K/16K整图瞬时完成。T2复杂栈变换、首次资源P1及实体手绘板持续输入仍待。

### 2026-10-22 多步液化历史的单份候选

直接选择会话历史时只建立一份字段表/图层候选，按顺序应用每条变化且完整校验，成功后一次移动undo/redo游标并增加修订；逐步撤销和直接跳转共用LocalStep::restore。去除逐条完整容器复制与中间dirty更新，失败丢弃候选，既有状态和保留快照不动。

Release显式手工负载：2048字段键、32步、每步只改变一块，初始零字段共享同一数组以隔离容器开销（不是64MiB独立数组内存基准）。五轮六跳中位数5.146→0.198ms；超预算磁盘后备318.435→316.096ms，未见实质IO改善，不宣称磁盘加速。目标序列0/32/1/31/0/32累计跨188步，验证最终字段/未改数组身份与redo深度；只测核心字段恢复，不是UI延迟。
- 最终核心液化24通过/3手工项忽略、公开11通过/1忽略、原生1通过，严格Clippy/fmt、生成头、完整Release与四ABI通过。新增保留会话快照/无变化跳转/非法深度/未结束笔触拒绝用例；既有中途损坏回滚及逐步/直接像素和字段对照通过。
- 新Qt用例`directLiquifyHistoryJumpRestoresTheDisplayedResult`在三步液化内跳0/3/1/2/0/3，检查单修订/redo深度，并直接抓取CanvasItem，原始和最终画面逐像素一致。软件四项（显示跳转、羽化套索、2000px局部/全局历史、三scope跳转）与D3D11同四项加2000/15000px常驻显示通过。日志`artifacts/liquify-history-candidate-{before,after,core-final,public,native,clippy,release,test-build,transform-software,transform-d3d11,ui-software,ui-d3d11,workflow-software,workflow-d3d11,abi}.txt`。
- 标准产物`build/bin/Release/drawverse.exe`更新；ABI1.79/state45保持，无新增GPU算子/缓存/预算。H1真实冷盘IO、T2复杂目标、P1首次资源与实体输入保持待验。


## <a id="layer-move-bounded-fallback-validation"></a>复杂移动有界交互采样验收

2026-10-21，Windows，同工作区Release；[设计](../tools/layer-move-bounded-fallback-design.md)。

### 核心与原生

- `cargo test --manifest-path core/Cargo.toml -p paint-render --locked`：23项通过，含新增2个单元/2个集成。区段工作量上限、负视口、Normal/Multiply/PassThrough组、固定/祖先蒙版、偏移、精确线性参考、sRGB误差≤1、取消/非法请求、最终像素和历史均覆盖。
- `paint-ffi`的`complex_move_coarse_frames_restore_full_resolution_on_commit_and_cancel`：通过。两个视口在固定蒙版移动时从1024降为512，松手/取消恢复1024，最终偏移及历史保持。
- 既有`layer_move_resident_packets_absolute_updates_and_final_barrier`通过；常驻源和最终发布屏障不变。
- Clippy（paint-ffi lib含依赖，warnings deny）与workspace格式检查通过。

### 窗口与构建

- `qt_transform_tests::compoundLayerMovesKeepResidentSources`七行在软件Qt与真实D3D11各通过：链接自身蒙版、带蒙版根组、连续多选、两级Normal/PassThrough组内子层、固定自身蒙版、祖先蒙版。真实鼠标32次移动、松手前显示、一次历史、确认和撤销；前五类硬件常驻源身份与四顶点保持，后两类确认使用回退。
- 完整Release构建（主程序、三类Qt测试、四套ABI）通过；cbindgen头一致。四套C11/C++20静态/动态ABI依次运行通过。
- 产物：`build/qt/bin/Release/drawverse.exe`。Qt测试使用96px画布验证功能，4K性能只依据下面的CPU基准，不混为实体4K交互验收。

### 固定性能样本

`cargo run --manifest-path core/Cargo.toml -p paint-render --release --example move_preview_bench --locked -- 3840 2160`；对应2000×2000再跑一次。完整彩色层、固定自身蒙版、70%祖先组、白底；5次绝对位移，各自中位数。旧CachedCpuRenderer与新有界渲染对同一快照比较，输出请求最长边1024。

| 文档 | 完整预览 | 有界预览 |
| --- | ---: | ---: |
| 3840×2160 | 394.346ms | 42.927ms |
| 2000×2000 | 252.732ms | 48.740ms |

仅CPU画布渲染，不含输入、排队、Qt显示或结束后的最终帧；不是实体连续输入时延。预览最长边512、最近邻及色阶近似；任意深组/混合的合成成本仍与层数有关，首次资产、冷页IO和最终完整渲染仍可能耗时。未跑全量、跨平台或实体持续手感验收。ABI1.74/state44保持，无新增GPU计算。

### 2026-10-21：稀疏坐标合成及真实4K窗口

核心新增 `sampled_rows` 三项通过：连续/稀疏结果逐像素完全一致，覆盖全部27种普通混合（含按原坐标溶解）、普通/孤立剪贴/PassThrough剪贴三条路径、有效黑色组蒙版、透明度/fill、正负偏移、瓦片边界与重复坐标；另外验证隐式白底、空/无序/越界/数量校验。低驻留12瓦片文档只请求两块瓦片的坐标，页面读数不超过2；连续整行需至少10次冷页读，结果一致。

`cargo test -p paint-render --release --locked`共23项通过。新增16K及MAX_DIMENSION稀疏画布/负及全外视口，输出512×8，逐像素与精确中心参考一致；这只是范围和采样工作量验证，不是16K密集整图性能验收。共享groups/clipping/pass_through及新采样/interactive定向Release28项通过。原生 `complex_move_coarse_frames_restore_full_resolution_on_commit_and_cancel` / `layer_move_resident_packets_absolute_updates_and_final_barrier`各1通过，覆盖两个视口、完整分辨率恢复及结束屏障。

真实Qt `complex4kLayerMoveRestoresFullFramesAndHistory`两行使用3840×2160完整红色层、有效黑色固定自身蒙版/祖先蒙版；鼠标12次拖动，松手前512px回退、固定遮挡原位、Esc取消/确认恢复完整帧、单历史及undo/redo像素均通过。连同原七类复合移动回归，软件Qt与D3D11各11行（含init/cleanup）通过，无失败或跳过。自动序列起点到抓图软件142–143ms、D3D11 168–190ms，包含12次QTest鼠标事件及轮询/抓图，不是单输入延迟，未设时间阈值。首轮新测试误用白色蒙版种子（显示而不遮挡）导致初始像素断言失败；已修正黑色，保留遮挡断言后通过，没有改生产蒙版规则。

同机、同一既有 `move_preview_bench`种子/请求，5次绝对位移各自中位数：

| 文档 | 改前区段采样 | 改后稀疏坐标采样 |
| --- | ---: | ---: |
| 3840×2160 | 46.208ms | 20.461ms |
| 2000×2000 | 48.657ms | 32.193ms |

仅CPU预览帧合成，不含GUI、准备、排队、GPU显示、确认或冷盘；种子带固定自身蒙版结构和70%祖先组，其白色蒙版笔触不产生遮挡，实际有效遮挡由上述新4K窗口用例另验。相同帧像素中心、512px尺寸和色阶近似保持，未改变采样质量换取耗时。基准旧完整渲染的4K421.869/397.348ms、2000px264.361/255.013ms用于观察同机波动，不算本次优化对象。

严格Clippy（core/render/ffi全部目标）、fmt、生成头、四套ABI以及完整标准Release构建通过。产物 `build/bin/Release/drawverse.exe` 已更新，ABI1.78/state45/VBR不变。首次常驻资产、深组层数、冷页IO、最终完整渲染及实体持续手感仍待，M1部分完成。

日志：`artifacts/move-sparse-{before,after}-{4k,2k}.txt`、`move-sparse-final-{core,render,software,d3d11,clippy,fmt,header}.txt`、`move-sparse-{regression,native,abi,release-build}.txt`；测试种子修正后Qt目标重编译见 `move-sparse-mask-build.txt`。


## <a id="liquify-resident-preview-validation"></a>液化常驻纹理预览验收

2026-10-19，Windows 11 / Qt 6.8.3 / RTX 4060 Laptop GPU，分支 `feat/wgpu-support`。设计见[常驻预览设计](../tools/liquify-resident-preview-design.md)。

### 范围

ABI 1.62 新增显式 deferred begin 与有身份票据的源/网格读取。兼容无选区顶层 normal 栅格栈在拖动时只执行 Elastic、发布有界几何，Qt 场景图复用三张源纹理；完成才全精度重采样。15000px 为画笔直径。CPU 设置、软件场景图与复杂图层组合保留像素路径。共享算子、原图、完整稀疏位移场与历史仍由核心管理。

### 最小验证

- 核心 `cargo test -p paint-core --release --locked --lib deferred_drag`：1 项通过，覆盖四类工具、15000px、非零图层偏移、负坐标源、拖动无 Remap/RemapBlocks、源/像素瓦片身份保持、局部历史/取消/重置，以及完成与既有像素路径完全相同。
- 既有 `liquify`：11 项通过、1 项性能用例保持 ignored；`liquify_elastic`：3 项通过，含画布外恢复和历史。日志 `artifacts/liquify-resident-core-regressions.txt`。
- ABI `cargo test -p paint-ffi --release --locked --test async_session deferred_liquify_packets`：1 项通过，验证源身份、精确网格 revision、静态源允许同会话旧 revision、错误 generation、容量探测/不足不改缓冲区、直接预览期间 CPU frame 为 BUSY、完成后恢复帧。
- 定向 Clippy：`cargo clippy -p paint-core -p paint-ops -p paint-ffi --lib --locked -- -D warnings` 通过。最终 FFI 重编译受 Rust 1.99 分离 std metadata 的链接模式问题影响，改用 `cargo clippy -p paint-ffi --lib --locked -- -D warnings --emit=metadata` 通过（覆盖其核心依赖），未修改工具链；格式与 cbindgen 生成头检查通过。
- 四项 C/C++ 静态/动态 ABI 运行通过。完整 Windows Release 构建通过，应用位于 `build/verify-ui/bin/Release-wgpu/drawverse.exe`；用户仍运行原 Release，未终止或覆盖运行中的应用。

- 真实 D3D11 场景图 `liquifyResidentMeshRendersAndCommitsWithoutCpuFrames`：1 项通过，2000/15000px 均自动选择直接预览；验证线性空间半透明正常合成（RGB误差≤3）、网格实际改变画面、CPU帧不变、静态源身份不变、64事件合并最多两次变形修订、局部撤销重做、2000px取消与15000px提交/文档撤销。显示网格49601节点。日志 `artifacts/liquify-resident-qt-gpu.txt`。
- 软件 Qt `maximumLiquifySizePublishesPixelsAndKeepsLocalAndDocumentHistory`：1 项通过，原像素预览/局部历史/完成单历史及文档撤销重做正常。日志 `artifacts/liquify-resident-qt-software.txt`。新建/打开已继承会话计算执行器，移除 Qt 随 document generation 再提交一次相同硬件设置的行为，避免与起笔竞争。

Qt硬件用例的64输入突发至异步 GPU 图像取回均约73ms；该数字含 `QTRY_VERIFY` 的50ms轮询步长及异步抓图等待，不能当作正常显示帧延迟或16ms预算已通过。核心及场景图节点同步另经临时计时：实际变形约2ms，节点更新约0.24–0.97ms。临时计时代码已移除。最初使用同步 `QQuickWindow::grabWindow()` 与待处理的线程渲染更新相互同步，产生约1秒 sync 阻塞；改用真实场景图异步 `grabToImage()` 后消失，未改产品渲染循环。基本渲染循环加同步抓图的诊断组合曾抛异常；最终验证使用 Windows 默认 threaded RHI + 异步抓图，不宣称该诊断组合通过。

### 定向性能

使用 `CARGO_TARGET_DIR=build/gpu-target`，执行 `cargo run -p paint-gpu --release --locked --example liquify_compute_performance -- auto --resident`，15000px 另加 `--large`。场景为真实有色/透明的 2048×1536 原图，六次连续推移或旋转；每次包含算子上传/网格读回、核心场更新和预览网格生成，不包含 Qt 轮询、显示或静态源准备。局部历史收笔另计，完成读取原始全精度源。日志为 `artifacts/liquify-resident-profile-{2000,15000}.txt`。

| 画笔直径 / 工具 | 六输入合计 | 单输入范围 | 收笔历史 | 完成重采样 |
| --- | ---: | ---: | ---: | ---: |
| 2000px 推移 | 17.41ms | 2.51–3.52ms | 0.43ms | 433.91ms |
| 2000px 旋转 | 14.57ms | 2.21–2.74ms | 0.39ms | 413.73ms |
| 15000px 推移 | 11.25ms | 1.71–2.54ms | 0.50ms | 468.59ms |
| 15000px 旋转 | 15.96ms | 2.04–3.02ms | 0.44ms | 714.30ms |

首次 wgpu 延迟编译移至进入会话的恒等网格预热；本次记录首次进入约151ms / 22ms，后续约0.4–0.5ms，驱动冷状态会影响结果。静态源代理准备另在后台执行，未计入这些核心数字。不能把单次记录当作所有设备、持续输入手感或 Photoshop 等价结论。

### 限制与环境

- 无选区、顶层正常混合的普通栅格栈才能启用直接显示。组、蒙版、剪贴及特殊混合继续原像素预览。
- 每张代理最长边2048，显示网格最多257×257；源代理与三角插值允许预览近似，完成使用原始像素与权威场。未实现智能对象网格持久化。
- wgpu 计算与 Qt RHI 显示分别拥有设备，网格仍需读回；不存在跨库零拷贝纹理共享。设备选择作用于计算，Qt 显示设备由 Qt 决定。
- 现有全局细化与8M网格预算仍保留；大范围粗网格后切换极小画笔可能触达细化预算，不宣称所有组合恒定成本。
- C 盘可用空间约160MiB，低于默认暂存安全余量512MiB，最初测试初始化失败。测试仅在子进程将 TEMP/TMP 指向 `artifacts/resident-test-temp`（D盘）；没有改全局临时目录、用户配置或删除用户数据。
- 未运行全量 `tools/check.py`、跨平台、实体输入/连续手感或长时间 GPU 占用验收。

### 2026-10-21 套索液化常驻预览

选区不再强制关闭兼容普通根层的deferred预览。CPU场权重和静态遮罩共用规则间距的按行覆盖采样；ABI1.77 bit2/kind2提供最长边2048的目标坐标R8遮罩和原图UV变换。Qt缓存静态遮罩，片元按覆盖混合恒等源与变形源；拖动只更新位移网格，最终仍用完整原图/选区物化。

- 核心deferred测试一项覆盖四工具×无/硬/羽化选区12组合，确认与像素路径逐瓦片相同、源瓦片身份不变、拖动零Remap及局部/文档历史正确。选区采样三项通过，新增规则间距0.25/1/2/8.5/128、自交多边形/羽化/AA及减去椭圆与标量结果一致。
- 公开液化11项通过、1手工项忽略。原生新选区包与既有无选区网格包各1项通过，验证尺寸/覆盖、身份过期、容量不足不写入、结束后NOT_FOUND及CPU帧不变。
- Qt新增硬边与8px羽化套索两行在软件及真实D3D11各通过，实际2048×1536画布/2000px画笔，检查红色形变、选区外蓝色及白色不变、恒等显示、静态mask身份、GPU期间CPU帧不变、局部撤销/重做、取消/确认及文档历史。输入至抓图72–74ms含测试轮询，不能称显示帧延迟。
- D3D11既有2000/15000px无选区网格一项通过；四ABI、paint-core/paint-ffi所有目标严格Clippy、fmt/生成头及完整标准Release通过。

共享回归补充：公开选区10项，4K选区变换五行及复合移动七行，软件/D3D11各12行通过。软件首次整批的masked-group抓图失败，单独及最终整批重跑通过；保留首次失败日志，不称每次均稳定。软件既有大尺寸液化一项通过，未屏蔽或放宽断言。

固定有色/透明2048×1536原图、四边套索/2px羽化、2000px笔刷、六输入、三次中位数：像素预览1441.085ms，场更新和网格生成17.376ms；两路径完成后摘要均28330f25c20ea1cb。只测核心拖动，不含源/遮罩准备、首次上传、Qt显示及最终确认；不能代表实体持续手感或PS等价。

日志artifacts/selected-liquify-{core,coverage,selection,public,native,native-shared,software,d3d11,pixel-perf,mesh-perf,shared-d3d11,abi,clippy,fmt,header,build}.txt。性能示例原来只对deferred执行确认，导致预览与最终摘要不一致；已统一两条路径确认后比较。

目标自身蒙版/组内及其他不支持组合仍像素回退；2048代理/遮罩和网格插值是预览近似。极小选区与巨大笔刷粗场节点漏采语义未改变；12组合有选区时使用128px笔刷，无选区使用15000px，不混称该边界已覆盖。state45/behavior37/VBR1.0保持，用户程序位于build/bin/Release/drawverse.exe。未跑全量、跨平台、实体持续输入或8K/16K整图。

### 2026-10-21 复用祖先快照的组内液化

液化进入时复用移动/变换的resident_hierarchy_context：完全不透明、可见、无蒙版/剪贴且不依赖外部背景的Normal/PassThrough祖先可在显示快照中消去，活动普通层按快照parent与原顺序分割上下栈。原始图层、选区、源、场和历史保留真实层级；通用变换根层判定未放宽。自身/祖先蒙版、半透明祖先及特殊混合仍走像素回退。

- 核心预览4项通过：其中同一测试扩大至4工具×无/硬/羽化选区×根层/两级Normal/两级PassThrough共36组合，拖动零Remap、源瓦片身份/场历史保持，最终逐瓦片与CPU像素路径相同，确认及文档历史不改变parent。另一个测试包含7类不安全源/祖先，均保持回退。新增范围不等于任意深度/任意混合组合已验收。
- 公开液化11项通过、1手工项忽略；共享核心变换14、原生选区mask包1通过。严格core/ffi全目标Clippy、fmt/生成头、四ABI及完整标准Release通过，标准输出build/bin/Release/drawverse.exe。
- 实际2048×1536/2000px笔刷的Qt硬边/羽化根层、两级Normal/PassThrough及祖先蒙版回退，共软件/D3D11各5行通过。验证源/mask身份、GPU拖动CPU帧不变、选区外蓝色与白色不改、局部历史、取消/确认和文档撤销重做；祖先蒙版用例明确不发布resident。既有D3D11无选区2000/15000px路径亦通过。

首次软件批次原根层羽化用例的一次撤销抓图未匹配，独立重跑通过。该断言改为按相同RGB容差等待实际渲染像素匹配，不用固定延时或删除校验；最终软件/D3D11整批通过。首次核心命令使用错误模块过滤得到0项，未作为通过证据，最终按完整真实模块执行4项。

日志artifacts/liquify-nested-{core,rejections,public,transform-core,native,clippy,fmt,build,final-build,software,software-rerun,d3d11,final-software,final-d3d11,shared-d3d11,abi}.txt。ABI1.78/state45/behavior37/VBR保持；未新增wgpu算子或改变CPU最终取样。静态资产进入成本、2048近似、极窄选区粗场边界、复杂蒙版组合及实体持续性能仍待，不宣称全量或任意大图瞬时响应。


## <a id="long-task-progress-validation"></a>长任务真实进度验收（2026-10-20）

对应[设计](../tools/long-task-progress-design.md)。范围为液化完成、自由变换完成、整图水平/垂直翻转。ABI1.74 / bit62，state44、behavior36、VBR1.0与历史磁盘格式保持。

- 核心 `task_accounting_keeps_pixels_history_and_resource_failure_atomic` 1项通过，覆盖三类任务有/无进度记录的真实像素与历史对照、undo/redo，以及低瓦片预算下 ResourceLimit 原像素/历史/修订和编辑会话保持。
- 原生 `live_task_progress_is_readable_before_publication_and_retains_completion` 1项通过：计算尚未完成时另一线程取得真实中间瓦片计数，阶段内单调/不超总数，结束时间冻结；失败状态、无变换会话、指针/短输出/无效句柄、72字节布局与能力检查通过。actor已有 resident_preview_keeps_render_floor_but_controls_advance_it 1项通过。
- 软件与D3D11下各2项真实主窗口Qt测试通过：4096×2160填充后翻转，10000ms延迟不显示、0ms能观察运行状态与实际中间计数、GUI计时器继续运行、完成隐藏；设置界面修改/双文档即时同步/重启保存，浮动文档实际变换和液化确认使用自身进度，其他文档不显示。
- 设置值写入改为GUI线程串行处理，避免不同文档worker的旧写入覆盖新值；仅设置修改时同步小偏好，不在绘画或计算循环写盘。
- 四C/C++静态/动态ABI消费者顺序通过，严格Clippy、Rust格式、生成头与Release构建通过。输出 `build/qt/bin/Release/drawverse.exe`。

百分比是当前阶段，准备和写撤销记录等总量未知阶段显示不定进度；阶段切换可重新计数。使用既有64×64候选瓦片、分页缓存与GPU批次，不将整幅中间结果强制放入内存。低预算测试不等同于任意操作系统OOM、磁盘断开或自适应重试验收；没有新增取消长任务入口，也没有跑全量、跨平台或实体4K长时间连续性能。


## <a id="selection-resident-ants-validation"></a>常驻选区蚂蚁线验收

日期：2026-10-20；master；Windows 11 / Qt 6.8.3 MSVC Release。设计见[常驻遮罩](../tools/selection-resident-ants-design.md)。

- 完整 drawverse Release 与 qt_transform_tests、qt_selection_tests、qt_workflow_tests 构建通过，输出 build/qt/bin/Release；无 ABI/格式变化，生成头检查通过。
- 真实 D3D11：residentSelectionAntsKeepTextureDuringNavigation 通过，无跳过。4096×2160、48 条横纵交织矩形，2836 个路径元素；实际呈现 12 次平移/缩放，maskRasterizations 为 1→1，路径身份不变，相位继续推进。实际图像的黑/白边缘与透明内部断言通过，截图人工检查通过；不把测试耗时当帧延迟。
- 软件：selectionMaskAnimationDoesNotRasterizeAgain、selectionPresentationRetainsSoftwareAndLargeDocumentFallback 通过。相位推进不重画静态 mask，修改选择会重画；软件与宽度 8192 的文档走向量回退。
- qt_selection_tests 4 项（含初始化/清理共 6）通过：复杂几何的 100 次导航、灰度/对角/布尔组合、复杂 mask 边界、密集套索和裁剪。固定样本导航 0.010ms，复杂 mask 构建 0.762ms，均不含 UI 帧呈现。

CPU 仍计算魔棒/套索与选区覆盖率，GPU 只显示既有半覆盖边界；AA 并不删除细小选区。初次路径布尔/栅格化、超过 4096 的文档、软件高复杂度显示尚可能耗时。低倍 mipmap 为视觉近似；未跑全量、跨平台或实体连续输入。画笔、变换物化没有因此获得 GPU 计算加速。


## <a id="transform-fold-consistency-validation"></a>Warp折叠预览与确认一致性验收

2026-10-19，Windows 11 / Qt 6.8.3 / RTX 4060 Laptop GPU，分支 `feat/wgpu-support`。设计更新见[常驻变换设计](../tools/transform-resident-preview-design.md)。无ABI/文件格式变化，仍为ABI1.64。

### 问题与修复

用户两张截图显示强折叠预览和确认结果不同，确认后透明洞、断裂和换面。复现使用按截图控制点归一化的交叉行、反向单元及画布外节点，不声称还原用户原项目的全部像素。

原最终Warp用单初值Newton求逆，折叠时多根/不收敛不能确定覆盖。参考PhotoCraft `d95fdf3181c01ad41e95456091a394b105a9afb2` 的 `crates/algo/src/warp.rs`，采用前向网格/目标瓦片分桶/重心UV/后面覆盖前面。DrawVerse预览和物化共用 `transform_mesh.rs::TransformMesh` 的相同拓扑、坐标精度与三角顺序；六种颜色插值仍在原始源上执行，非Warp透视仍用精确逆矩阵。选区覆盖也使用同一Warp面。

Qt正向源层保持有序透明通道，通过 `QSGMaterialShader::updateGraphicsPipelineState` 使用One/Zero覆盖RGBA。不能直接关闭材质Blending：Qt不透明通道的深度写入会让先画的折叠面固定占据像素。也不能普通over多次叠加同一图层的半透明折叠面。上下层合成仍独立执行，液化/移动保留原材质状态。

输出预算16Mi像素与文档瓦片预算保持；新增最多524288目标桶、4194304三角-瓦片引用，超限在候选发布前报错；每次仅分配一个64×64 UV块，不存全图位移数组。拖动仍只发布有界网格，最多145×145顶点，不回到逐像素预览路径。

### 最小验证

- 核心 `cargo test -p paint-core --locked --lib document::transform`：5项通过。新强折叠用独立的暴力重心三角参考对发布网格逐像素比较，并要求至少100个多覆盖像素，检查确认/撤销/重做；另一项检查共享边、跨瓦片、负坐标、反向绕序和完全退化三角。旧deferred原图/置入/失败原子性3项保持通过。日志 `artifacts/transform-fold-core.txt`。
- `cargo test -p paint-core --locked --test transform`：7项通过。新增强折叠选区与实际内容alpha逐像素对应、完成撤销；原组/多选、插值、置入源、历史和选区6项通过。日志 `artifacts/transform-fold-regression.txt`。
- 原生 `cargo test -p paint-ffi --locked --test async_session transform`：2项通过，包含1000次更新、源身份、精确revision/容量、最新几何与历史。日志 `artifacts/transform-fold-ffi.txt`。
- 定向Clippy `cargo clippy -p paint-core -p paint-ffi --lib --locked -- -D warnings --emit=metadata` 通过；格式及生成头检查通过。日志 `artifacts/transform-fold-clippy.txt` 和构建日志。
- 四ABI和offscreen/software `qt_transform_tests` 的CTest共5项通过，软件测试含两个实际功能用例。日志 `artifacts/transform-fold-ctest.txt`。
- 真实D3D11 `qt_transform_tests` 两个功能用例通过：既有透明上下层/连续拖动/局部历史回归保持；新增96×96白底黑笔触强折叠，分别以1.0、0.5图层透明度比较确认前后全画布，永久撤销恢复。考虑1.5 DPR显示重采样，允许相邻1物理像素、RGB每通道16误差，双向无法匹配比例须小于2%；本次为302/20736（1.46%）、117/20736（0.56%）。这不代表GPU预览与最终像素严格相同；核心几何覆盖另有精确参考测试。日志 `artifacts/transform-fold-qt-hardware.txt`。

置入图片变换/栅格化和液化常驻显示的真实D3D11最小回归各1项通过，日志 `artifacts/transform-fold-qt-regression.txt`。

### 构建与边界

完整Windows Release通过，产物 `build/verify-ui/bin/Release-wgpu-transform/drawverse.exe`；`paint_ffi.dll` 已同步该目录。没有终止用户应用。并行编译最初因本机内存不足失败，设置子进程 `CARGO_BUILD_JOBS=1`、`CMAKE_BUILD_PARALLEL_LEVEL=1` 后完整构建通过；TEMP/TMP继续仅对子进程定向D盘，未改变系统设置。

同步 `QQuickWindow::grabWindow()` 在确认切换离屏层时曾停滞；仅终止本任务测试进程，测试改为根contentItem的有界异步 `grabToImage()`（包含layer.effect）后通过，未改产品渲染循环。比较前固定画布实际像素缩放，避免窗口初始布局/适配变化混入图像比较。

常驻资产仍为最长边2048的RGBA8代理，Warp是有界分片仿射曲面，最终从完整源重新插值，不保证等于连续Catmull曲面的任意精确逆。固定行序为明确的折叠遮挡规则，未移植PhotoCraft预览的位移排序。软件和复杂栈仍使用CPU像素预览，均受共享Warp定位修复。未重跑全量、跨平台、持续实体输入或长时间GPU占用验收；历史初版基准不作为本次新增性能测量。


## <a id="selection-complexity-performance-validation"></a>套索、魔棒与油漆桶性能验收

2026-10-19，Windows 11 / Qt 6.8.3 / MSVC 2022，分支 `feat/wgpu-support`。公开 ABI 保持 1.63，选区、文件与预设格式不变。[设计及代码入口](../tools/selection-complexity-performance-design.md)。

### 固定基准

同机 Release，基线为 `8e945b9` 的算法配合同一基准入口。每种场景三轮取中位数；优化后最终测量在构建结束后顺序执行，避免与编译争用 CPU。魔棒入口为 `core/crates/paint-core/examples/wand_performance.rs`，桶为 `bucket_performance.rs`。轮廓夹具见 `ui/tests/selection_tests.cpp`。

| 场景 | 优化前 | 优化后 | 范围 |
| --- | ---: | ---: | --- |
| 3840×2160 空白透明画布，连续、不透明白色桶填充 | 1996.184ms | 193.603ms | 2040 输出瓦片，含发现、实际像素写入和历史提交 |
| 1024×1024，单图层连续魔棒 | 247.275ms | 53.157ms | 容差20、AA、变化颜色源 |
| 同图，单图层全局魔棒 | 104.639ms | 45.490ms | 顺序扫描 |
| 同图，四图层合成源连续魔棒 | 422.631ms | 98.391ms | 同一合成取样规则 |
| 同图，四图层合成源全局魔棒 | 239.972ms | 87.768ms | 同一合成取样规则 |
| 256×192 碎片/孔洞掩码轮廓构造 | 35.403ms | 0.671ms | 单次几何构造，前后10323路径元素 |

魔棒夹具以16px条带与异或位置改变颜色，四层场景上层透明度0.2，选择结果前后文本 FNV 摘要均为 `c48fa654fb75dd26`。该固定场景覆盖大区域访问，并非任意复杂照片的耗时上界。桶夹具每轮新建空白文档，验证右下角实际像素以及撤销/重做；不把此结果外推为复杂4K图层栈的耗时。上述数字不包含 Qt 取帧、纹理上传及屏幕呈现延迟。

4096顶点密集套索原构造已约0.112ms，优化后记录0.505ms；此微小样本未证明套索几何构造提速。套索的本轮收益主要来自像素合成复用、无效全画布裁切消除和显示纹理保留。轮廓计时只用于记录，不设不稳定的毫秒断言。原始记录在忽略目录 `artifacts/selection-{wand,bucket}-{before,after}.txt` 与 `selection-outline-{before,after}.txt`。

### 核心、原生与接口

- `cargo test -p paint-core --lib color_region --locked`：4项通过。随机小图跨63/64/65/137边界与四邻接参考逐权重一致、孔洞、分数权重、访问预算，以及全局长窄画布超过4096源瓦片但匹配瓦片很少的兼容性。
- `cargo test -p paint-core --test bucket --test wand --test selection --locked`：6+2+10项通过；最终区域缓存修正后另复跑 bucket/wand 8项通过。新增桶逐像素参考覆盖24种组合：对齐/负偏移/跨瓦片偏移、透明锁、羽化选择、连续/全局、部分瓦片边界与撤销。现有测试覆盖平均取样、AA、组合、蒙版、组锁、资源失败和持久化。
- `cargo test -p paint-core --lib history_failure_is_atomic --locked`：1项通过，桶历史写入失败保持像素/历史原状。
- `cargo test -p paint-ffi --lib actor_tests --locked`：4项通过。新增纯选区 lasso/invert/undo/redo/wand/clear 保持像素 Arc 身份、更新发布修订、保持渲染屏障；下一次真实绘画、撤销绘画和新建文档正确刷新。现有常驻预览屏障、取色坐标和失败释放仍通过。
- 公开 API 四项定向通过：`wand_request_validation_copy_mask_query_history_and_undo`、`bucket_dto_validation_copy_real_pixels_and_single_history`、`common_selection_abi_copies_lasso_points_and_publishes_settings`、`selection_abi_publication_validation_history_and_stroke_gate`。
- `cargo clippy -p paint-core -p paint-ffi --lib --locked -- -D warnings --emit=metadata`、`cargo fmt --all --check`（core目录）和 `cargo run -p paint-api-gen --locked -- --check` 通过。metadata参数沿用当前MSVC环境规避链接工具问题，不替代Release构建。
- 最终Release的 C11/C++20 静态/共享四 ABI 用例通过。

核心与原生记录：`artifacts/selection-region-tests.txt`、`selection-core-tests.txt`、`selection-final-region-consumers.txt`、`selection-native-tests.txt`、`selection-public-api-tests.txt`、`selection-final-ctest.txt`。

### Qt 与 Release

- `qt_selection_tests`：3项功能，含初始化/清理共5 passed。随机掩码、对角触点、灰度128阈值、孔洞、Replace/Add/Subtract/Intersect/Invert、密集套索与越界裁切逐点正确；ctest offscreen/software通过。
- Windows software：8项功能，含初始化/清理共10 passed、0 failed。魔棒鼠标/合成平板/浮窗、套索/多边形持久化、密集套索绘画与撤销、桶输入路由与单历史、轮廓组合、蚂蚁线计时、默认光标、纯选区帧身份测试通过。
- Windows D3D11 RHI：5项功能，含初始化/清理共7 passed、0 failed。魔棒、套索、桶、默认光标与纯选区帧身份测试通过。
- 新 `selectionOnlyFramesKeepImageIdentityAndPaintingRefreshesIt` 验证 selectAll/undo/redo 更新发布修订且保留 QImage cacheKey；实际绘画改变 cacheKey 并出现真实像素。既有 CanvasItem 以该身份复用 QSG 纹理。该测试验证缓存条件，不是GPU占用率或持续FPS测量。
- 笔刷轮廓线宽在当前代码中已默认0，本轮只确认新配置与Qt回归，不覆盖用户已保存的线宽；0仍显示自适应细线。
- 完整Windows Release构建通过。产物 `build/verify-ui/bin/Release-wgpu-selection/drawverse.exe`，Qt依赖与许可同目录；最终 `paint_ffi.dll` 已从本轮Rust Release复制到该目录并进行ABI/Qt回归。未终止旧版用户程序。

Qt记录：`artifacts/selection-qt-software.txt`、`selection-qt-hardware.txt`；构建记录 `artifacts/selection-ui-build.txt`。测试临时目录只在子进程指定，未修改系统TEMP策略。

### 边界

区域生长、选色、轮廓几何、蚂蚁线绘制仍在CPU；硬件后端复用Qt画布纹理，没有新增wgpu选色算子。帧像素复用仍经过既有ABI取帧与Qt内容比较，不宣称整条链路零拷贝。多条复杂选区路径的通用布尔组合仍可能开销较大；CPU软件显示保留。

连续区域缓存和待处理段栈有显式资源上限，超限报错而不部分发布。未运行全量 `tools/check.py`、跨平台、实体输入持续手感或用户原始复杂图文件验收；合成Qt事件与固定基准不代表任意图像立刻完成。


## <a id="liquify-gpu-operators-validation"></a>GPU 算子与弹性液化验收

2026-10-19。对应[设计](../tools/liquify-gpu-operators-design.md)。

状态：Windows 功能与目标回归通过，连续大范围输入手感待实机复核。用户在收尾阶段明确要求液化只做最小测试；此后仅运行算子最小回归、三个 Qt 目标用例和四项 ABI，没有重跑全量。

### 2000 px 实机反馈后的交互修订（2026-10-19）

用户确认初版 2000 px 拖拽粘滞、GPU 占用较高，初版性能不予实机通过。此次默认偏好改为“自动选择 GPU”，保留已保存的显式 CPU 选择。当前性能结果与实现以下述修订为准，后文保留初版记录供对照。

修订包括：按半径选择 2/4/8/16 px 网格、较小笔刷细化旧场且历史保存前后间距；无选区预览读回紧凑块颜色后展开，恒等标志恢复原始逐像素数据；复用经一次校验的不可变源数值和 GPU 源槽；小于等于 2048 源瓦片的图像进入液化时预热；GPU 上传/读回缓冲区复用。CPU/GPU 源缓存分别上限 2048 瓦片（各 128 MiB），GPU 持有弱身份，不 pin 已结束会话的 CPU 源。位移场、历史和文档仍由 CPU 管理，画布外恢复和最终全分辨率采样保留。

输入现在仅允许一个在途更新和一个待处理最新位置；忙时合并中间位置，反馈后继续，抬笔先提交末位置再结束历史。此策略会简化繁忙期间的中间轨迹，不能宣称每个设备原始样本均独立执行。单输入预算改计节点更新加一次预览面积，避免快划合并后仍按多次全像素预览误拒绝。

相同 RTX 4060 / Vulkan、2048×1536、2000 px、六输入非零位移的 Release 示例，包含 CPU 准备、GPU 运算、传输和结果采用；不包含 Qt 画面合成。单次本机对照：

| 工具 | 初版六输入预览 | 修订六输入预览 | 修订单次输入 | 修订进入模式预热 | 初版/修订最终完成 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 推移 | 2.433 s | 0.199 s | 31.5–35.7 ms | 47.5 ms | 0.811 / 0.377 s |
| 旋转 | 2.401 s | 0.193 s | 29.6–34.2 ms | 41.5 ms | 0.769 / 0.356 s |

六输入计算约为初版的 1/12；预热明确单独计时，不将其隐藏进初始化之外。两组六输入中执行器内部累计耗时约 28.1/26.0 ms，其余主要是 CPU 文档/像素处理。GPU 利用率百分比没有采集，也没有运行同输入的 Photoshop 基准，不能据此宣称与 PS 等速或 GPU 占用已达标。用户实体设备与全窗口连续手感仍需复核。过程日志：`artifacts/liquify-interaction-profile.txt`；可复现命令仍为 `cargo run -p paint-gpu --release --locked --example liquify_compute_performance -- auto`。

本轮最小回归：`cargo test -p paint-ops -p paint-gpu --release --locked -- --nocapture` 共 10 项通过，含紧凑结果/恒等恢复、GPU 源预热及同坐标不同源身份缓存隔离、CPU/GPU 数值对照和失效回退；`paint-core --test liquify --test liquify_elastic` 共 14 项通过、1 项手动性能忽略；`paint-core --lib large_mesh_refines` 1 项通过，验证画布外场在细化前后保持、撤销/重做恢复间距和场。相关三个库的 `cargo clippy ... --lib --locked -- -D warnings` 通过。日志为 `artifacts/gpu-interaction-final.txt`、`gpu-interaction-lint.txt`。

Qt 只执行 `computeHardwareSelectionPersistsAndFallsBackVisibly` 和 `maximumLiquifySizePublishesPixelsAndKeepsLocalAndDocumentHistory`，2 项功能通过（含初始化/清理共 4 passed）。前者增加新配置默认 auto 检查；后者在同一事件循环内送入 64 个位置并抬笔，确认没有逐事件排队，末位置有像素结果且局部/文档历史精确恢复。512 px 画布上该用例至帧完成约 51 ms，含 UI/轮询等待，不能外推全尺寸窗口。日志为 `artifacts/gpu-interaction-qt.txt`。

Windows Release 构建与 Qt 运行库部署通过。原 `build/verify-ui/bin/Release/drawverse.exe` 被用户运行中的进程锁定，保留该进程，使用本地 CMake `CMAKE_RUNTIME_OUTPUT_DIRECTORY_RELEASE` 构建到 `build/verify-ui/bin/Release-wgpu/`；不修改仓库构建配置、不终止用户进程。日志为 `artifacts/gpu-interaction-ui-build.txt`。本轮未重跑全量验证，不改变后文记载的既有全量图层断言失败。

### 实现范围

分支为 `feat/wgpu-support`。`paint-ops` 提供弹性场更新/重映射契约与 CPU 执行器，`paint-gpu` 使用 wgpu 26.0.1；设备由 FFI 装配，核心不依赖 wgpu。性能设置可选 CPU、自动或真实硬件，并保存偏好、显示失败回退原因。ABI 升至 1.61，新增三个计算设备接口及 bit 56，生成头同步。

液化采用不可变原图、2 px 稀疏弹性网格、局部增量更新和逆向采样。会话中画布外的源与场保留，鼠标/笔均可从画布外向内拖入；支持反向推移、重建、取消及精确历史恢复。预览只生成画布相交区域，大笔刷使用 2 px 双线性预览；完成使用同一权威场生成 1 px 三次插值结果，成功后原子采用并记录一次文档历史。完成期间显示不确定进度条。

### 已执行验证

环境：Windows 11、Qt 6.8.3、MSVC x64；真实计算设备为 NVIDIA GeForce RTX 4060 Laptop GPU / Vulkan。Qt 用例使用 `QT_QPA_PLATFORM=offscreen`、`QT_QUICK_BACKEND=software`，这只控制 Qt 展示，计算测试仍执行真实 wgpu 硬件。

下列 Cargo 命令在 `core` 目录执行。收尾前已经通过的结果保留，不为缩小测试范围而重复执行。

| 命令 / 范围 | 实际结果 |
| --- | --- |
| `cargo test -p paint-ops --locked` | 收尾最小检查：1 项单元、5 项集成通过；含预览块采样复用与独立逐像素计算精确一致 |
| `cargo test -p paint-ops -p paint-gpu --release --locked -- --nocapture` | 算子 6 项、GPU 设备丢失回退 1 项、GPU 数值/缺失设备 2 项、真实 GPU 文档 1 项通过 |
| `cargo test -p paint-core --test liquify --test liquify_elastic --locked` | 11+3 项通过，1 项手动性能用例忽略；含画布外恢复、最终质量、压力/密度、选区/偏移/锁、历史和 CPU 回退 |
| `cargo test -p paint-core --lib liquify --locked` | 4 项通过；含场预算/历史故障原子性和四工具确定性 |
| `cargo test -p paint-ffi --test async_session compute_api --locked` | 1 项通过；枚举、CPU/缺失设备、忙时拒绝、新建保留执行器 |
| 上项增加 `--no-default-features` | 纯 CPU 构建同一目标用例通过 |
| `cargo run -p paint-api-gen --locked -- --check` | 生成 C 头严格检查通过 |
| `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| CMake Windows Release 应用、Qt 测试构建 | 通过；Windows 静态链接补充 wgpu 所需系统库 |
| `ctest --test-dir build/verify-ui -C Release -R "^abi_" --output-on-failure` | 收尾 4 项通过，C/C++ 静态/动态 ABI |
| Qt 三项目标（见下） | 收尾连续执行通过：3 项功能、初始化/清理，共 5 passed，0 failed，约 6.5 s |

Qt 收尾命令：

```powershell
build/verify-ui/bin/Release/qt_ui_tests.exe computeHardwareSelectionPersistsAndFallsBackVisibly liquifyMouseAndPenCanStartOutsideClippedCanvas maximumLiquifySizePublishesPixelsAndKeepsLocalAndDocumentHistory
```

三项分别验证硬件枚举/偏好保存/真实 GPU 选择/可见 CPU 回退，真实 Main.qml 窗口中鼠标与笔从裁剪区外起笔，以及最大 2000 px 液化的完成状态、局部与文档撤销重做。最后一项在 512 px 画布上单次发布至帧完成约 206 ms，不能外推全尺寸连续输入。设置面板的控件存在性与持久化入口另已通过，截图人工检查布局可读。

收尾另修正硬件轮询在状态不变时重复通知界面的行为，防止未保存选择被绑定刷新；只重跑 `computeHardwareSelectionPersistsAndFallsBackVisibly`，增加跨越 650 ms 轮询周期无重复通知的检查，1 项功能通过（连同初始化/清理共 3 passed），日志为 `artifacts/gpu-qt-settings-final.txt`。增量 Release 构建通过，没有重复液化/性能测试。

GPU 对照覆盖四种弹性工具，以及双线性/三次采样、不同预览步长和选区。实际最大浮点误差 `4.9471855e-6`，小于验收阈值 `1e-4`。CPU/GPU 不保证逐位相同，RGBA8 量化摘要可能不同；同一后端撤销/重做按实际像素精确恢复。设备丢失用故障信号注入验证回退，未拔除物理显卡。

本机过程日志位于忽略的 `artifacts/gpu-ops-minimal.txt`、`gpu-final-targets.txt`、`gpu-core-targets.txt`、`gpu-qt-minimal.txt`、`gpu-ui-build.txt`、`gpu-final-clippy.txt`；它们不是仓库交付物，以上命令和测试源码是可复现入口。

### 性能实测与限制

在用户要求缩小测试前，已运行 `paint-gpu` 的 `liquify_compute_performance` Release 示例：2048×1536 图像、直径 2000 px、六次输入，包含源准备、上传、读回、CPU 采用和最终重采样，排除设备初始化。单次同机结果如下，并非统计基准：

| 工具 | CPU 预览合计 | GPU 预览合计 | CPU 完成 | GPU 完成 |
| --- | ---: | ---: | ---: | ---: |
| 推移 | 2.557 s | 2.433 s | 1.392 s | 0.811 s |
| 旋转 | 2.543 s | 2.401 s | 1.302 s | 0.769 s |

该场景 GPU 最终计算约缩短 41–42%，预览仅约 5%。当前每批仍上传输入并读回，CPU 准备与提交占比明显，大范围连续输入尚不能宣称流畅。新弹性场/恢复/最终采样语义与旧逐像素液化不同，旧 0.77/0.87 s 数据不能直接当作同算法加速比；本轮不宣称性能全面优于旧实现。后续可研究驻留场和源缓存，未在本轮扩展。

此前启动过 `python tools/check.py`，在既有 `layer_batch::subtree_delete_normalizes_overlaps_and_failures_are_atomic` 的第 278 行停止：旧断言要求删除全部图层报错，与当前空图层栈行为不符。该测试和对应图层代码本轮未修改，未修复无关行为，也不声称全量检查通过。为使现有测试目标编译，补了三个旧 `BrushDefinition` 初始化的 outline 字段；另移除旧测试/示例的 Clippy 告警，不改变产品笔刷行为。

未验收：用户实体笔与连续拖拽手感、DX12/Metal 与跨平台设备、智能对象持久保存位移场、其他工具/笔刷 GPU 计算、GPU 画布合成。液化会话内可恢复并不代表提交退出后仍保留可编辑液化网格。


## <a id="liquify-bounded-parallel-validation"></a>大尺寸液化有界并行验收

2026-10-19，Windows Release，见[设计](../tools/liquify-bounded-parallel-design.md)。

2048×1536固定RGBA图案，推移/旋转各6次输入，三次中位数，半径128/512/1000（最大直径2000px）。先运行上一提交的原实现，再运行本实现；计时期间没有同时构建或运行其他测试。排除建图/摘要遍历。先前受同时构建影响的初测不用于收益结论。

| 工具 | 半径px | 原实现ms | 并行ms | 减少 |
| --- | ---: | ---: | ---: | ---: |
| 推移 | 128 | 26.390 | 25.347 | 4.0% |
| 推移 | 512 | 464.503 | 275.172 | 40.8% |
| 推移 | 1000 | 1490.605 | 766.460 | 48.6% |
| 旋转 | 128 | 29.569 | 27.480 | 7.1% |
| 旋转 | 512 | 510.571 | 281.678 | 44.8% |
| 旋转 | 1000 | 1790.105 | 874.594 | 51.1% |

六组RGBA浮点位摘要全部相同。记录：`artifacts/liquify-2000-baseline-isolated.txt` / `artifacts/liquify-2000-after-isolated.txt`；命令为`cargo run -p paint-core --release --example liquify_large_performance --locked`。128px仍走串行，微小差异不归因为并行。

最小测试：

- 核心液化内部6项通过：新增两项覆盖四工具/透明与隐式白底/跨瓦片与图层偏移的串行并行位移和逐像素一致、局部撤销重做/取消、共享位移瓦片预算失败后两个分区均未发布；保留四项原采样/分页上限/历史故障测试。
- 原液化集成11项通过；原手工性能测试1项保持ignored，实际性能由上述Release示例独立执行。选区、蒙版、锁、输入与像素预算、四工具参数、局部/文档历史保持。
- Windows完整Release应用/Qt/许可和生成头检查通过；C11/C++20静态/动态ABI消费者4项通过。`cargo clippy -p paint-ffi --all-targets --locked -- -D warnings`及格式通过。
- Qt最大2000px/512×512实际像素与局部/文档历史、真实Main液化/浮动窗口/锁两项通过；额外复核新参数布局与整笔描边三项合计6个Qt函数通过。记录`artifacts/final-feedback-qt.txt`。小文档GUI提交0ms、帧完成50ms，仅为入口回归。

最多两个CPU工作线程，合计256个源瓦片pin，先释放串行缓存；新增位移分配共用8192瓦片计数，8M访问和文档瓦片预算不变。保持原采样数值和原子发布，不改ABI/文件版本。选区和小区域继续串行。

本基准2000px仍约128–146ms/输入，尚不能视为持续输入流畅的实机验收。未跑全量check、设备、跨平台或GPU；用户整体手感待复核。


## <a id="liquify-large-brush-performance-validation"></a>大尺寸液化采样验收

2026-10-19，Windows Release，见[设计](../tools/liquify-large-brush-performance-design.md)。不降低采样精度，不扩大2000px、单输入访问和位移瓦片预算。

### 固定基准

`cargo run -p paint-core --release --example liquify_large_performance --locked`：2048×1536固定RGBA图案，每组6次输入，重复3次取中位数；计时包含液化计算，排除建图及最终摘要遍历。修改前后六组RGBA浮点位摘要全部一致。

| 工具 | 半径px | 修改前ms | 修改后ms | 降低 |
| --- | ---: | ---: | ---: | ---: |
| 推移 | 128 | 45.258 | 26.266 | 42.0% |
| 推移 | 512 | 836.571 | 455.041 | 45.6% |
| 推移 | 1000 | 2113.920 | 1491.918 | 29.4% |
| 旋转 | 128 | 32.478 | 28.823 | 11.3% |
| 旋转 | 512 | 683.689 | 501.419 | 26.7% |
| 旋转 | 1000 | 2239.392 | 1734.083 | 22.6% |

原始记录：`artifacts/liquify-before.txt` / `artifacts/liquify-after.txt`。时间只描述该输入及本机，不外推其他工具、文档、硬件或实体输入流畅度。

### 最小验证

- `cargo test -p paint-core --lib liquify --locked`：4项通过。两个采样/256瓦片固定上限用例覆盖负坐标、瓦片边缘、缺失瓦片、隐式白底边界，与无缓存四读取参考逐位比较；两个历史落盘失败/重试/撤销用例通过。
- `cargo test -p paint-core --test liquify --locked`：11项通过，1项手工性能基准按原标记忽略。覆盖四工具、压力/密度/速度/时间、选区/偏移/蒙版/锁、预算失败原子性、局部/总历史和既有像素摘要。
- `cargo clippy -p paint-core --lib --locked -- -D warnings`与`cargo fmt --all -- --check`通过。
- Windows应用/Qt/许可Release及生成头检查通过。Qt新增2000px/512×512实际推移、局部撤销重做、取消、提交与总历史像素恢复通过；GUI提交0ms，等待帧完成51ms，仅为该小文档入口检查。旧真实Main液化选项/跨窗口/文档锁/历史用例也通过，记录`artifacts/feedback-liquify-qt.txt`。

无ABI、持久化或交换格式变化。未跑全量、实体设备、跨平台或GPU；大文档持续输入和整体手感仍需用户复核。


## <a id="bucket-validation"></a>油漆桶验收（2026-10-11）

参数栏按参考图实现：独立不透明度 100%（百分比编辑及下拉滑块）、容差默认 0（0–255）、消除锯齿和连续的默认勾选、所有图层默认不勾选。工具列可点击，画布 G 激活，状态栏和快捷键说明同步；工具切换保留参数，不改变画笔不透明度。

Rust 新增 5 项集成测试及 1 项内部故障测试：四邻接与全局不连通区域、取样使用填充前状态、容差和一色阶 AA 过渡、不透明度与透明种子、可见合成取样只写活动层、正负偏移、羽化/反选和选区外种子、完全锁/透明锁/祖先组锁、蒙版黑白与明确拒绝蒙版所有图层取样、单步撤销重做、无变化不建历史、逻辑瓦片超限和历史暂存失败原子性。访问工作集上限测试确认第 4097 个瓦片被拒绝；百万尺寸全局填充在预扫描阶段报资源错误，像素与历史保持不变。

FFI 新增异步回归验证 64 字节 DTO、颜色字段偏移 16、空指针/结构长度/reserved/布尔/容差/NaN 拒绝、失败 sequence 归零、调用时复制数据、实际红色帧、历史编号 25、撤销及异步越界错误。四组 C11/C++20 静态/共享 smoke 实际调用新增导出并读取单条油漆桶历史；生成头严格检查验证 ABI 1.16。

Qt 新增真实 QML 参数栏回归：键盘编辑不透明度、容差修改、鼠标点击三个开关、无效范围拒绝、G 激活、状态栏、真实帧像素、鼠标按下/拖动/抬起只填充一次、数位板压力不改变桶的不透明度、历史标题/图标、撤销、切换工具参数保持及独立浮动画布。已纳入普通及两倍 DPI 全量回归。

最终默认包含 Qt 的 `python tools/check.py` 完整通过：6 项 Python tooling、Rust fmt/clippy、220 项 workspace target/doc 测试、Release、生成头严格检查、四组 C11/C++20 静态/共享 ABI，CTest 6/6；Qt 普通 90/90、两倍 DPI 61/61，无失败或跳过。日志为 `artifacts/bucket-current-check.log`、`artifacts/bucket-qt-full.txt`、`artifacts/bucket-qt-highdpi.txt`。

原生 Windows 普通/两倍 DPI 各 6 项实际用例通过（含初始化/清理各 8/8）：油漆桶、密集套索画笔/橡皮、套索/框选参数与持久化、多边形闭合及数位板自由套索、选区拖动组合撤销、Shift 方形/圆形约束。日志为 `artifacts/bucket-native-1.txt` / `artifacts/bucket-native-2.txt`，参数截图为 `artifacts/bucket-ui-1.png` / `artifacts/bucket-ui-2.png`，已检查默认值与无裁切显示。

此前构建/回归失败未计入最终通过：更新 ABI 版本断言、C++ smoke 局部变量重名、QML 类型及资源登记、按实际视口映射帧像素、QWindow 键盘事件 API、新增 G 后快捷键列表条目数。原生与全量并行时一个既有套索用例核心启动超时，串行完整复测通过，未删除或放宽该断言。本轮使用工作区临时目录及两任务构建并发，保持既有存储保护阈值。

已将验证产物 `drawverse.exe`、`paint_ffi.dll` 和 `qt_ui_tests.exe` 更新至 `build/qt/bin/Release/`；三个文件 SHA256 与 `build/verify-ui/bin/Release/` 一致。构建产物、临时工具和本机 SDK 路径不提交。

实现限制沿用设计中的有界策略：连续访问至多 4096 个文档瓦片，非连续扫描至多 16Mi 文档像素，超限原子报错；AA 是颜色阈值的一色阶覆盖过渡。参数在当前 client 生命周期保留，未新增跨启动保存格式。


## <a id="ctrl-layer-pick-validation"></a>Ctrl 选层、搜索焦点与紧凑变换输入验收

2026-10-13，Windows / Qt 6.8.3，原生 windows 平台、software 渲染、缩放 1。

- `cargo test -p paint-core --test layer_pick --locked`：2 项通过；透明区域、空白、隐藏组、祖先位置锁、蒙版、剪贴基底、置入图片与单条移动历史/撤销/重做。
- `cargo test -p paint-ffi --test async_session pick_layer_queues --locked`：1 项通过；真实排队选层与移动、空白无历史、非法位移输出 sequence 清零。
- `cargo test -p paint-ffi --lib capabilities_report_only_real_current_features --locked`：1 项通过，ABI 1.24。
- `cargo clippy -p paint-core -p paint-ffi --lib --locked -- -D warnings`：通过。
- `cargo run -p paint-api-gen --locked -- --check`：生成头严格字节一致；Release Qt 构建通过。
- Qt `firstLayerSearchClickAndCtrlCanvasPickMove`：首次异步面板布局完成后真实点击搜索并输入/Esc，无须重开；橡皮工具下 Ctrl 点击透明穿透选层、拖动 6×3 像素、松开 Ctrl 后保持原工具、快捷键撤销/重做、空白不误移、框选工具下 Ctrl 选层不创建选区。
- Qt `placedImageFreeTransformRasterizeAndShortcuts`：既有变换/置入/栅格化回归通过；数值控件为 52×20、9px 字号，位置与斜切输入以及会话撤销/重做通过。

原生 Qt 报告 `artifacts/ctrl-pick-native-1.txt`：2 项功能用例通过（含 init/cleanup 共 4 passed），0 failed、0 QML warnings。仅执行以上相关检查，没有宣称完整仓库测试通过。

Ctrl 的数位笔路由复用同一开始/结束移动路径；本轮原生交互验收使用鼠标。移动与已有 V 工具相同，在释放指针时提交一条历史。


## <a id="eyedropper-ring-validation"></a>吸色取色环验收（2026-10-12）

按用户此前要求只做最小定向测试，没有运行 tools/check.py 全量检查，也没有运行不受影响的 Rust 测试。核心与 ABI 未改变（仍为 1.18）。

Qt 仅运行新回归 `eyedropperRingComparesColorsDuringMouseAndTabletDrag` 和既有 `altEyedropperSamplesWithoutHistoryAndBracketKeysResize`，Windows 原生窗口在 100% 和 200% 缩放下各一次通过；各 4/4（含初始化/清理），没有失败、跳过或 QML 警告。

新回归验证默认开启、开关不影响实际取色、说明延迟 1000ms、悬停不显示环、按下时保存旧前景色、鼠标拖动从红色到绿色时上半环更新而下半环固定蓝色、越出文档隐藏且不采样、返回恢复、释放隐藏；Alt 临时吸色及数位笔按下/移动/释放共享行为，窗口失焦清理，历史深度和文档修订不变。抓取真实合成像素验证上半环红色、下半环蓝色、外圈 #808080、中心仍显示画布红色；固定 120 逻辑像素不依赖画布缩放。既有回归继续覆盖吸色读帧、临时 Alt 十字、数位笔悬停/平移、快捷键和浮动工具列。

Release 构建、现有生成头严格检查通过；QtQuick.Shapes 运行依赖已部署。检查截图上下颜色、灰圈、空心中心、参数栏开关与主界面布局。日志 artifacts/ring-build.log、ring-native-1.txt、ring-native-2.txt；截图 artifacts/ring-ui-1.png、ring-ui-2.png。生成文件不提交。

取色仍复用已有显示帧合成取样（缩小视图使用该帧的 LOD），没有改变取样算法。显示开关只在 client 生命周期保留，未新增跨启动偏好；本轮未做真实数位板硬件或浮动画布额外测试，浮动/多文档继续复用 CanvasPane。


## <a id="lasso-selection-validation"></a>共用选区与套索验收（2026-10-11）

已实现 ABI 1.15、自由套索、多边形套索，以及矩形/椭圆共用的四种组合、0–1000 像素羽化和消除锯齿参数栏。详情快捷键提示已移除，原组合键保持。套索子类可从详情下拉及工具栏右键面板选择，重新激活记忆子类。

Rust 选区回归 7/7：凹形、自交奇偶填充、抗锯齿开关、矩形/路径一致羽化、椭圆边界、四种组合、真实受限绘画、撤销重做、文本新旧版本、有界百万画布及坏路径/半径拒绝。4096 点路径索引与完整逐边计算逐像素比对一致。磁盘历史新增带羽化路径往返及损坏检测；ORA 往返保留椭圆、带羽化路径及反选，导出不裁剪像素。

FFI 回归验证 72/16 字节新 DTO、参数/空指针/4097 点拒绝、返回前复制 caller 点缓冲、真实多边形历史类型、publication 过期和容量查询。C11/C++20 静态/共享库 smoke 均实际调用新形状提交和路径查询，旧 DTO 大小不变。

Qt 实际鼠标和数位板回归：自由套索拖动只提交一次；多边形悬停下一边、逐点点击、Backspace、Enter、双击和点击起点闭合；无效不足三点及 Escape/工具切换取消不产生历史；空格平移不提交；右键实际选择子类；四种模式按钮、可编辑羽化数值与 AA 复选框生效；跨工具参数共享；真实历史名称/图标、缩放轮廓和 ORA 重开保留选区。

完整 `python tools/check.py` 通过（默认含 Qt）：Rust fmt/clippy、workspace 所有 target/doc 测试、release、生成头严格检查、真实 Git 检出、C11/C++20 静态/共享 ABI；CTest 6/6，Qt 普通 88/88、高 DPI 59/59，无跳过和失败。另在原生 Windows 下普通及 `QT_SCALE_FACTOR=2` 各 6/6（含套索、数位板、子类菜单及既有选区回归），无 QML 警告。

Release 完整目标构建及原生 `--preview` 启动、真实笔触绘制和截图退出均通过，stderr 为空；程序和核心库已更新至 `build/qt/bin/Release/`。验证 SDK 为仓库现有 Qt 6.8.3/MSVC x64；未将机器工具链路径加入构建配置。GPU、液化、魔棒、油漆桶和 Python 插件不在本次套索范围。


## <a id="liquify-history-validation"></a>液化会话历史最小验收

2026-10-12，ABI 1.22。保持既有 DTO 布局，cbindgen 生成头严格检查和 Release 构建通过。

- 核心 `cargo test --release -p paint-core --test liquify`：11 个功能测试通过，1 个手动性能测例未运行。新增覆盖整条笔触、位移场恢复、重置、撤销后分支、空笔触、步数裁剪及正式历史隔离；既有像素 fingerprint 不变。
- 核心 `--lib spilled_history_failure`：1 个测试通过。低内存预算真实落盘，写入失败保留预览及待结束笔触，重试、撤销、重做和取消精确恢复。
- FFI `cargo test --release -p paint-ffi liquify`：1 个 actor、2 个异步会话测试通过，覆盖新边界/撤销/重做操作、发布深度、像素恢复、取消和单次正式提交。C/C++ static/shared ABI 冒烟测试 4 个通过。
- 核心及 FFI all-targets Clippy（`-D warnings`）通过。
- Qt 原生 Windows、缩放 100%、software：仅运行 `liquifyCanvasTransactionOptionsAndDocumentLock`。覆盖鼠标/数位笔整笔触，Ctrl+Z / Ctrl+Shift+Z，主窗和浮动画布的 [ ]，1px 边界与参数保存；液化初始条目、确定/取消的正式历史和实际列表滚动恢复。继续验证 Enter/Esc、文档锁定、专注和浮窗恢复。

测试日志为 `artifacts/liquify-history-{core,spill,ffi,abi,clippy,build}.txt`、`artifacts/liquify-history-native-1.txt`。按用户要求只做相关最小验证，未运行完整 `tools/check.py`，未重跑性能测例。


## <a id="liquify-performance-validation"></a>液化性能最小验收

2026-10-12，ABI 1.21 不变。Release 构建与生成头严格检查通过，paint-core / paint-ffi 的 all-targets Clippy（-D warnings）通过。

相关测试：

- paint-core `--test liquify`：9 个功能回归 + 1 个手动 Release 性能测例通过，覆盖历史/压力/选区/蒙版/锁/失败回滚、固定像素校验及画布外无变化输入。
- paint-core `--lib coverage_cache`：1 个缓存回归通过，验证整数与像素中心覆盖互不混用、边界/上限和身份失效。
- paint-ffi：1 个 actor 屏障回归、2 个 async_session 液化回归通过；连续 dab 保留 render floor，确认（即使未再增加像素版本）、重置和取消提高屏障。
- Qt 原生 Windows、100% 缩放、software：液化、涂抹、油漆桶、魔棒各 1 个相关交互用例通过。液化验证标题分隔宽 1px、共用复选框指示器 13×13px、鼠标/数位笔、专注与会话控制。魔棒原有信号隐式参数警告改为显式参数后，仅重跑魔棒并通过，无警告。

性能测例为 512×512 文档、直径 256px、24 次混合推拉/膨大/扭曲输入，仅计核心变形耗时，不包含合成、FFI 或显示。优化前 263.7637ms；中间版本 154.703ms / 143.2139ms；最终版本 135.7482ms，约减少 49%。最终像素 fingerprint 同为 5537713511484391265。此为同机单场景测量，不推断所有尺寸或实时帧率。性能测试不设置脆弱的固定时间门槛。

日志在 `artifacts/liquify-performance-{before,after,selection,ffi,clippy,build}.txt`、`artifacts/liquify-performance-native-1.txt`、`artifacts/liquify-performance-wand-1.txt`。

核心复现：`cargo test --release -p paint-core --test liquify -- --include-ignored --nocapture`（core 工作目录）。Qt 运行 `qt_ui_tests.exe liquifyCanvasTransactionOptionsAndDocumentLock smudgeSharedBrushParametersInputAndDelayedHelp bucketOptionsMouseTabletAndFloatingCanvasFillOnce wandOptionsSelectRealMaskOnceAcrossMouseTabletAndFloatingCanvas`，设置 Windows 平台、software 后端、缩放 1。

未运行完整 tools/check.py。输入仍逐条保留 FIFO，不改变累计路径；整帧传输、每次输入的事务索引克隆及 GPU/近似预览仍是后续优化方向。


## <a id="liquify-validation"></a>液化验收

- 核心：推拉、膨大、扭曲与重建实际像素；密度/强度/速度/压力改变结果；重复预览、局部重建与完整重置；取消精确还原且 redo 保留；确认单条历史与 undo/redo；选区、位置/透明锁、偏移/瓦片边界、资源及非法参数原子拒绝。
- FFI：参数边界、指针复制、FIFO 事务、活动 flag、确认/取消和历史。
- Qt：滤镜入口、工具详情栏与图标文字、参数默认及保存恢复、压感图标、鼠标与数位笔、静止膨大/扭曲、主窗/浮动画布、取消/重置/确定、预览不污染保存状态、普通编辑隔离。

执行结果（2026-10-12）：

- `cargo test --manifest-path core/Cargo.toml -p paint-core --test liquify --locked`：7/7 通过，四种变形、参数/压力、原始取样与精确重建、单条历史与 redo 保留、选区/偏移/蒙版/继承锁、资源拒绝、显示专注与无效输入。
- `cargo test --manifest-path core/Cargo.toml -p paint-core --lib liquify --locked`：1/1 通过，注入历史写入失败仍保留可取消的预览，磁盘历史 undo/redo 位级还原。
- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session liquify --locked`：2/2 通过，DTO/指针校验与立即复制、真实预览、状态/历史、普通编辑 BUSY、文件拒绝结束后可再次正常保存。
- Qt `liquifyCanvasTransactionOptionsAndDocumentLock`：Windows 原生窗口、100%/200% 各通过；滤镜入口、工具图标、顶部详情栏（主窗与浮窗）、专注图层真实渲染、默认参数与重启恢复、鼠标/压力笔与按住膨大、重置/确认/取消、预览不标记 modified、单条历史与精确撤销、禁止文档切换/新建及浮窗隐藏恢复，无 QML 警告。
- 焦点通知拆分后，Qt `layerContextClipboardFocusShortcutsAndLowerEdgeDrop` 在 100%/200% 各通过；文本 Delete 与图层快捷键继续正确。
- `cargo clippy -p paint-core -p paint-ffi --all-targets --locked -- -D warnings` 与 rustfmt 检查通过；将既有剪贴板编解码辅助函数移到测试模块前，修复 items_after_test_module 警告（无行为改动）。
- Release 构建、cbindgen 严格字节检查及 C/C++ 静态/动态 ABI 构建与 4/4 运行通过（176 字节 DTO 布局和液化新导出函数）。
- 本轮执行液化与直接受影响的焦点回归，未运行全量 `tools/check.py`。


## <a id="selection-performance-validation"></a>框选与套索绘画/擦除性能验收（2026-10-11）

完成共用扫描线覆盖与文档内有界缓存：矩形/椭圆框选、自由/多边形套索的画笔、橡皮及蒙版使用同一路径。缓存最多 4096 个 64 像素行块，覆盖载荷上限 1 MiB，另有有界容器开销；不进入快照、历史或文件。选区编辑、初始化和历史恢复清空缓存，图层偏移按文档坐标查询。无 ABI/文件格式变化，保留原路径、奇偶规则、AA、羽化与组合算式。

### 同机 Release 对照

基线为 `ab2693a` 的真实源码检出，仅加入同一 `selection_performance.rs` 基准；构建目录与当前源码独立。1024×1024 透明文档，半径 32、间距 0.15、不透明度 0.5，120 次移动采样。套索为 4096 点圆形路径，羽化 8 像素。橡皮先在无选区文档绘制真实底图。每轮结束后撤销恢复相同像素；首轮包含覆盖冷缓存，后两轮重用缓存，表中总计为三轮合计。测量顺序执行，避开构建与 Qt 测试负载；这些数字是本机固定负载实测。

| 工具/选区 | 首轮优化前 → 后（ms） | 三轮总计优化前 → 后（ms） | 总耗时变化 |
| --- | --- | --- | --- |
| 画笔，无选区 | 14.91 → 15.45 | 44.87 → 46.56 | +3.8% |
| 画笔，矩形 | 26.95 → 20.73 | 88.09 → 63.71 | −27.7% |
| 画笔，椭圆 | 25.95 → 19.10 | 77.92 → 56.80 | −27.1% |
| 画笔，套索 | 671.25 → 33.90 | 2007.96 → 77.75 | 25.8 倍 |
| 画笔，羽化套索 | 1327.64 → 23.85 | 4011.26 → 61.27 | 65.5 倍 |
| 橡皮，无选区 | 14.59 → 15.53 | 46.09 → 46.48 | +0.8% |
| 橡皮，矩形 | 26.94 → 18.89 | 81.68 → 56.11 | −31.3% |
| 橡皮，椭圆 | 23.19 → 20.36 | 70.29 → 56.71 | −19.3% |
| 橡皮，套索 | 683.35 → 28.11 | 2210.35 → 62.55 | 35.3 倍 |
| 橡皮，羽化套索 | 1306.21 → 22.31 | 3997.49 → 57.55 | 69.5 倍 |

无选区仍走原快速路径，本轮观测的差异约 0.1–0.6ms/笔触，不据此声称改善无选区性能。基准点的 alpha 在前后及三轮之间一致：画笔 0.992188，橡皮 0.007812。完整逐像素正确性另由回归测试验证。原始结果在 `artifacts/selection-performance-baseline-expanded.txt` / `artifacts/selection-performance-current-expanded.txt`。复测入口：

```text
cargo run --manifest-path core/Cargo.toml -p paint-core --example selection_performance --release --locked
```

### 正确性与完整验证

Rust 选区 10 项回归全部通过；新增扫描线与原标量覆盖逐像素比较，覆盖凹形、自交、随机路径、顶点/水平/垂直/小数边界、AA、羽化、组合和反选。真实画笔/橡皮逐像素比较覆盖矩形/椭圆/套索、羽化、图层正负偏移与跨行块、清除/切换选区、重复命中、取消笔触、撤销重做；既有蒙版、历史磁盘及 ORA 选区往返回归继续通过。缓存单元测试验证复用、4096 块逐出、身份变化失效及清空。

Qt 新增 4096 点普通/羽化套索实际异步绘画和擦除：验证事件循环仍推进、最终帧 revision、选区外透明、橡皮降低 alpha、撤销恢复原像素、清空并撤销选区后继续绘画。已接入普通及两倍 DPI 完整测试。

最终 `python tools/check.py` 默认包含 Qt 完整通过：6 项 tooling、Rust fmt/clippy、213 项 workspace target/doc 测试、Release、生成头严格检查、四组 C11/C++20 静态/共享 ABI，CTest 6/6；Qt 普通 89/89、两倍 DPI 60/60，无失败或跳过。日志为 `artifacts/selection-performance-current-check.log`、`artifacts/selection-performance-qt-full.txt`、`artifacts/selection-performance-qt-highdpi.txt`。

此前失败未计入通过结果：MSVC 并发链接内存不足、C 盘临时目录低于存储保留空间、旧 CMake 缓存指向已失效 Python，分别通过降低本轮构建并发、临时目录移至工作区及刷新本地构建缓存处理；没有降低存储保护阈值或修改产品设置。Qt 用例默认设置现隔离到临时目录并逐例清空，真实同步失败仍断言失败；两倍 DPI 并排蒙版用例保留原几何断言并等待异步布局条件，未删除失败项。

原生 Windows 普通/两倍 DPI 各 5 个实际用例通过（各 7/7，含初始化/清理）：密集套索画笔/橡皮、共用套索/框选参数与持久化、多边形双击闭合与数位板自由套索、选区拖动组合撤销、Shift 方形/圆形约束。日志为 `artifacts/selection-performance-native-1.txt` / `artifacts/selection-performance-native-2.txt`。

已将完整验证构建的 `drawverse.exe`、`paint_ffi.dll` 和 `qt_ui_tests.exe` 更新至 `build/qt/bin/Release/`；程序与验证产物 SHA256 一致。构建产物、临时工具和本机 SDK 路径均不提交。


## <a id="transform-validation"></a>图片模型与自由变换验收

2026-10-13，ABI 1.23。实现前验收条件见 [设计](../tools/transform-design.md)。

已完成：文件→置入 PNG/JPEG/WebP；嵌入不可变原始图片、派生显示瓦片、图层图片标记；普通图层/图片层/组/多选 Ctrl+T；八点控制、比例链接、Shift/Alt、外侧旋转与15°吸附、Ctrl扭曲/斜切/透视、翻转、X/Y/W/H/角度/水平垂直斜切、六种插值、3×3曲面网格；Enter/双击/工具切换确认、Esc取消；临时与正式撤销重做、设置步数；普通栅格层选区内像素及覆盖移动；菜单与右键栅格化、栅格化撤销；复制与ORA原图保存恢复。

### 验证证据

- `cargo test --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --no-fail-fast -- --test-threads=2`：230项通过，0失败。原报告 `artifacts/transform-all-rust.txt`。涉及原有组默认穿透的两个旧断言已经更新：剪贴测试明确指定隔离正常组，非法混合模式改为28（27是现有穿透模式）。
- 最新事务收尾修正后 `cargo test --manifest-path core/Cargo.toml -p paint-core --test transform`：6项通过。覆盖原图缩小/放大精确恢复、局部/正式历史、栅格化与剪贴板/嵌入模型、失败与取消保留redo、插值/透视/网格/步数、恒等网格、暂存历史、组与重叠多选原子恢复、空确认无变更、选区像素和覆盖恢复。`artifacts/transform-final-targeted.txt`。
- Rust核心/IO/FFI全target Clippy `-D warnings` 通过，生成头 `paint-api-gen --check` 严格字节通过；MSVC/Qt6.8.3 Release构建成功。报告 `artifacts/transform-clippy-final.txt`、`transform-header-final.txt`、`transform-build-final.txt`。
- Windows原生软件渲染Qt最小测试：`placedImageFreeTransformRasterizeAndShortcuts` 与 `liquifyCanvasTransactionOptionsAndDocumentLock`；验证置入、实际控制点拖动、局部undo/redo、网格节点拖动、方向键、数值与斜切角历史、切换工具自动提交、Enter/Esc、栅格化历史、ORA恢复、浮动画布Ctrl+T，原有液化事务/文档锁定继续正常，零QML警告。报告 `artifacts/transform-native-1.txt`，预览 `artifacts/transform-ui-1.png`。
- C/C++ static/shared 四个 ABI consumer 通过。未运行仓库统一完整 `tools/check.py`，上述结果是本模块与所涉及层的验证，不宣称全仓库验证。

### 边界

本轮是基础自由变换：自定义3×3插值曲面，不包含PS专有变形预设、任意细分网格与切线编辑；采样器是公开CPU实现，不承诺与PS专有重采样内核逐位一致。原图是嵌入图片，外部链接与智能滤镜不在此模块。CPU一次输出上限16,777,216像素；选区覆盖沿用16MiB上限；64页原图工作缓存，逐瓦片分页输出，资源失败保留旧预览。图片像素写入必须先显式栅格化。


## <a id="wand-validation"></a>魔棒验收（2026-10-12）

后续默认值调整：用户要求魔棒初始为“添加到选区”，已改为独立 `wandOperation=1`；参数按钮和鼠标/数位板读取同一属性，切换工具保留手动模式。已更新现有回归断言；按用户“设置后提交即可”要求，本次默认值调整不重复运行测试。下述通过记录为之前功能交付时的定向验证。

按用户要求只做定向最小验证，未运行 `tools/check.py` 全量测试。

已实现四种选区组合、点取样及 3/5/11/31/51/101 方形平均、容差（默认 10）、AA/连续（默认开启）、所有图层取样（默认关闭）。W 激活；鼠标和数位板按下只选一次，Shift 添加/Alt 减去/Shift+Alt 交叉；主窗与浮动画布共用 client。魔棒图标为矢量杆和星光，工具列、参数栏与历史共用。取样平均在画布边缘裁切，按实际样本计数。

核心定向测试：`cargo test -p paint-core --test wand --test bucket --test selection --locked`，17/17 通过。新魔棒两项测试覆盖四邻接与全局不连通区域、四种组合、历史 22、撤销重做、像素不变、七种取样大小与边缘平均、活动层正负偏移、合成取样差异、锁定图层上选择、半覆盖 AA 与关闭 AA、灰度选区文本往返、无效参数与超大文档全局拒绝。既有桶和选区的真实画笔/橡皮限制、羽化/组合/缓存回归继续通过。

FFI 定向测试：`cargo test -p paint-ffi --test async_session wand_request --locked`，1/1 通过。48 字节 DTO、空指针/结构长度/尺寸/容差/布尔/operation/reserved 拒绝、序号清零、调用时复制、实际掩码查询/容量需求、publication 失效、修改标志、单条历史与撤销、越界异步报错。caller-memory 仍仅由 pointers.rs 访问。

Rust fmt、核心/FFI all-targets clippy（warnings 为错误）、paint-ffi Release、生成头严格字节检查及 Qt Release 构建通过；C11/C++20 静态/共享 smoke 已编译链接，此轮未执行其测试。

Qt 只运行 `wandOptionsSelectRealMaskOnceAcrossMouseTabletAndFloatingCanvas`：原生 Windows 普通/两倍 DPI 各一项（含初始化/清理各 3/3），无失败或跳过。验证默认参数、七项取样菜单、参数修改与无效值拒绝、三个实际点击开关及组合按钮、W 激活、实际圆形像素岛选区、包围框角落不被轮廓包含、鼠标拖动不重复选择、撤销、数位板与独立浮动画布、切换套索不污染记忆形状。截图检查真实圆形轮廓及参数布局，日志 `artifacts/wand-native-1.txt` / `artifacts/wand-native-2.txt`，截图 `artifacts/wand-ui-1.png` / `artifacts/wand-ui-2.png`。

本轮限制明确保留：工作集 4096 访问瓦片、全局/包围掩码 16Mi 像素及选区编码 1MiB 上限，超限报错不留下部分选区；AA 使用共用颜色阈值的一色阶覆盖过渡。灰度掩码持久化采用 g 前缀 RLE，旧二值编码仍兼容读取，新编码在旧核心上明确拒绝。参数保留于 client 生命周期，不新增跨启动保存格式。
