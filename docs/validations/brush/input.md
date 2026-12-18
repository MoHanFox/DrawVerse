# 笔刷输入验收汇总

本文合并自原 `docs/validations/brush/input/` 下的 12 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [快捷键光标与鼠标笔触恢复验收](#shortcut-cursor-stroke-recovery-validation)
- [方向角稳定验收（2026-10-29）](#direction-angle-smoothing-validation)
- [WinTab 双设备流隔离验收](#wintab-duplicate-device-validation)
- [主线 B2 — Cursor Pose Continuity & Direction Diagnosis 验收](#cursor-pose-continuity-validation)
- [主线 B1 — Tablet Input & Cursor Ownership 验收](#tablet-input-cursor-ownership-validation)
- [复合笔尖原生几何验收](#brush-composite-pose-validation)
- [后台Actor输入分页验收](#brush-input-paging-actor-validation)
- [Document真实输入分页验收](#brush-input-paging-document-validation)
- [输入分页数值与预算验收](#brush-input-paging-kernel-validation)
- [实时动态光标验收](#brush-live-pose-validation)
- [数位笔悬停修复验收](#brush-tablet-hover-fix-validation)
- [Windows悬停与模式菜单验收](#windows-input-menu-validation)


## <a id="shortcut-cursor-stroke-recovery-validation"></a>快捷键光标与鼠标笔触恢复验收

### 2026-10-22：复用Space即时状态链路

Ctrl/Alt现在与Space一样由当前KeyPress/KeyRelease直接更新CanvasItem状态，并立即通过同一个轻量发布函数同步Item光标、原生窗口光标和QML属性。Hover、TabletMove、MouseMove、MouseRelease不再用缺失或迟到的modifier覆盖键盘状态；16ms轮询只处理丢失KeyRelease的物理状态恢复。笔尖姿态仍只由真实笔样本刷新。

新增 `shortcutKeysUpdateLikeSpaceWithoutPointerMovement`：画笔、橡皮、涂抹及套索连续8轮Space/Alt/Ctrl切换，检查当前事件内的光标与QML可见性，穿插无modifier/旧modifier的TabletMove，笔尖几何不因快捷键闪变。软件与D3D11专项共9 passed、0 failed；另有物理键无Qt事件、漏modifier、重复Press和异常离笔回归通过。日志 `artifacts/shortcut-event-state-software.txt`、`artifacts/shortcut-event-state-d3d11.txt`。

Release应用与生成头检查通过，标准产物 `build/bin/Release/drawverse.exe` 已更新。ABI1.80/state45、工具手势和文件格式保持；实体数位板持续压力/悬停仍需实机确认。

### 2026-10-22：第二点UI的快捷键通知修复

物理按键轮询此前用实时getter比较前后可见性，两次均读到新键态；Alt前后原生光标同为Blank时没有其他变化可触发通知，QML轮廓/十字可能保持旧值。现统一为最近一次光标刷新采样的快捷键快照，轮询先比较旧显示再发布新显示，所有getter及原生光标使用相同快照，笔尖姿态读取保持独立。

新增 `physicalShortcutsUpdateQmlWithoutPointerOrKeyEvents`：真实Windows窗口中用SendInput改变物理Alt/Ctrl，应用事件过滤器阻止KeyPress/KeyRelease/ShortcutOverride进入画布，指针位置不动，分别在鼠标及笔悬停所有权下验证QML绑定的画笔/吸色可见性与窗口原生光标及时切换，按住Alt跨多个16ms周期保持。600ms为测试超时上限，不是响应延迟测量。既有无modifier TabletMove、丢失KeyRelease恢复与鼠标/手绘笔重复Press同时通过。

软件与D3D11各4个功能用例（含初始化/清理各6 passed、0 failed），日志 `artifacts/shortcut-qml-software.txt`、`artifacts/shortcut-qml-d3d11.txt`。Release应用部署和测试目标构建、生成头检查通过；标准 `build/bin/Release/drawverse.exe` 已更新。未改ABI1.80/state45/手势判定或文件格式，未跑全量测试；物理键盘注入与合成笔悬停不能替代实体数位板连续压力/移动验收。

2026-10-22，Windows 11 / Qt 6.8.3 / Release / 原生 windows 平台与 software Quick 后端。

- `shortcutCursorSurvivesModifierlessTabletMoves`：先只用鼠标验证 Alt/Ctrl，收到无 modifier 的 MouseButtonRelease 时立即恢复画笔光标，不依赖手绘板；再验证无 modifier 的 TabletMove 不会冲掉已按下状态，KeyRelease 后再移动仍保持画笔状态且不得重新锁存旧 modifier。另注入只有 KeyPress、没有 KeyRelease 的 Alt/Ctrl，Win32 物理键态短轮询必须清除工具光标；窗口原生 `cursor()` 与 Item 状态一致（Ctrl 时 `SizeAllCursor`，松开后 `BlankCursor`），修复前两者会长期不同步。
- 快捷键轮询路径与笔尖姿态路径已分离，轮询不会反复调用姿态读取；现有真实 Tablet Hover/Press/Move/Release 与 Caps Lock 精确光标用例继续通过，窗口原生光标断言保持。
- `duplicateMousePressStillEndsOnRelease`：真实窗口画布上重复 MouseButtonPress 后仍保持 drawing，Move/Release 正常结束，只提交一条笔触历史。
- 原 `duplicateTabletPressStillEndsOnRelease` 与笔刷/液化 proximity loss 两行继续通过。
- `layerMoveFollowsBeforeReleaseAndCancelsWithSingleHistory` 继续通过，覆盖 Ctrl 临时拾取移动、松手单历史、Esc 取消及移动结束后显示刷新。
- 定向 TransformTests 含初始化/清理共 `7 passed, 0 failed`，日志 `artifacts/tablet-cursor-tool-conflict.txt`；UiTests 相关共 `3 passed, 0 failed`，日志 `artifacts/ctrl-move-tool-conflict.txt`。
- 鼠标长绘停刷候选已从显示与输入两层收口：普通笔触开始和互动工具状态结束都会清除遗留常驻预览；本地/客户端笔触状态分裂可由下一次 Press/Release 恢复。未用实体笔做长时间连续压力与悬停验收。

ABI1.79/state45 保持不变，未运行无关全量测试。

### 2026-10-22：元数据回执竞态导致永久停更

代码检查发现 `BackendWorker::publish` 在最后一次 `paint_session_committed_strokes` 读取前设置 `metadataPending`。该读取按精确 publication 查询，actor 在两次读取之间发布即可返回 BUSY；失败路径没有发送 metadata 信号，GUI 无法清除标记，后续 `poll` 在 publish 处返回，连像素读取也不再执行。现仅在全部读取成功后、发送信号前置位，BUSY 与错误路径均保持可重试。

新增 `continuousStrokesKeepPublishingFramesAndAllowLaterEdits`：真实 Windows 窗口中连续24笔、每笔104次移动并让事件循环与后台并行运行，确认历史增长、帧修订追上以及末笔真实红色显示；液化和自由变换取消后再画第25笔，确认新像素可见。并发覆盖不保证每次命中最后两次查询之间的竞态，未引入生产故障注入接口。

最小专项：新增用例、快捷键、鼠标重复Press、数位笔重复Press、笔刷/液化异常离笔及4K预热移动，软件与D3D11各7个功能用例（含初始化/清理为9 passed、0 failed），日志 `artifacts/publication-retry-software.txt`、`artifacts/publication-retry-d3d11.txt`。4K用例同时检查未预热输入、同源纹理复用、单历史、取消和最终完整帧；抓图耗时不作为实体输入延迟。

补查 `layerMoveFollowsBeforeReleaseAndCancelsWithSingleHistory` 时，旧测试在D3D11首拖强制要求常驻包，未等待预热，与ABI1.80未就绪立即走完整CPU帧的契约冲突。断言改为等待有效网格或完整帧；保留真实像素随动、原位清除、单历史、取消、空白Ctrl拾取、手绘笔和复杂混合检查。预热后的强制网格/纹理复用仍由4K专项验收。

更新断言后，该UI用例软件和D3D11各1个功能通过（含初始化/清理各3 passed、0 failed）；日志 `artifacts/publication-retry-ctrl-move-software.txt`、`artifacts/publication-retry-ctrl-move-d3d11.txt`。两后端合计各8个功能用例通过。

Release应用与专项测试目标构建、生成头一致检查通过；标准交付 `build/bin/Release/drawverse.exe` 已更新。没有改动Rust、ABI1.80/state45或文件格式，未运行全量测试；实体数位板持续压力/悬停与移动手感仍需实机确认。


### 2026-10-30：鼠标窗口光标恢复

鼠标即时刷新和既有16ms恢复轮询同步所属活动画布的窗口光标；保留数位笔所有权，普通变换控制层不被覆盖。生产修改已随共享工作区提交4c44cea包含，本节补最终回归与交付记录。

新增selectedCanvasKeepsToolAndSpaceWindowCursors：有/无选区分别验证画笔、橡皮、涂抹、吸色；主动把窗口恢复Arrow而保持画布Blank，移动及静止均恢复；Space立即OpenHand、鼠标实际平移且历史不变、释放恢复；Ctrl临时移动与窗口边角原光标、变换控件就绪后的SizeAll及取消恢复。Windows原生窗口的软件/D3D11各1功能通过，日志build/selected-cursor-final-proof-software.txt与selected-cursor-final-proof-d3d11.txt。最初反例selected-cursor-recovery-before.txt确实在Arrow/Blank不一致处失败。

原missingSpaceReleaseRecoversWithoutPointerMovement、shortcutKeysUpdateLikeSpaceWithoutPointerMovement、physicalShortcutsUpdateQmlWithoutPointerOrKeyEvents、shortcutCursorSurvivesModifierlessTabletMoves两后端各4功能通过；日志selected-cursor-related-software/d3d11.txt。打包QML源/字节码70对一致在软件后端通过。标准Release重新静态链接，实际D3D11 --preview绘画冒烟退出0并产生PNG，artifacts/selected-cursor-smoke。

保留最初旧测试对象配更新UI库的两次访问异常；重建后不再出现，不把对象不一致推断作为独立崩溃归因。一次PaintingBenchmark对象并发占用构建失败、入窗/悬停未就绪、边角误期望Arrow、惯性误期望精确12×9及变换控件未就绪/落点夹具失败均留在build/selected-cursor-*日志。最终夹具明确入窗/悬停，在控件就绪后用文档中心，不改生产导航、手柄或原断言契约。未跑总check、未做实体手绘板持续操作；此反例验证状态恢复，不代表用户原始实体触发链路已完整归因。无新增ABI或文件格式修改。

最终标准CMake目标qt_workflow_tests重建通过；selected-cursor-delivery-software.txt及selected-cursor-delivery-d3d11.txt各4 passed（新增窗口功能、70对QML及初始化/清理）。变换手柄检查前fitToView停止原有导航惯性，避免真实鼠标落点跑出窗口；旧standard-d3d11失败保留。合并原四项快捷键/数位笔功能，本轮两后端各6个功能通过。标准Release已更新，无需使用旧独立Review包。


## <a id="direction-angle-smoothing-validation"></a>方向角稳定验收（2026-10-29）

每笔新增私有方向anchor/滤波角；主副dab进入时以真实落点累计0.75px有效位移。初移模式此时锁定；绘制方向以最短角差、距离指数响应平滑（半径×0.3、长度1–8px）。只给笔尖几何用过滤角；散布/大小/流量等保留原方向。公共数据、参数和格式不变。

- 新核心两项：微抖不初始化/首次有效方向/新笔重置；跨±π连续/真实急转随位移收敛，build/direction-unit-tests.log。
- device11、direction3通过；新增实际像素对比两种模式在微抖/反向/拐弯轨迹的直接与单事件分页完全一致，build/direction-tests-final.log。
- dual12、dual_path7、taper11、outline_replay5、smudge4通过，build/direction-related-tests.log。
- release paint-ffi构建、核心严格Clippy/fmt、生成头/diff检查及标准Release构建、实际D3D11应用冒烟通过。未跑总check、所有笔刷矩阵或新增实体手绘笔体验验收。

与边框修复同包发布在build/bin/Release/drawverse.exe。先前GPU核优化仍在工作区；本节测试不取代其性能结论，不宣称角度处理端到端延迟改善。


## <a id="wintab-duplicate-device-validation"></a>WinTab 双设备流隔离验收

2026-10-22，Windows 11 / Qt 6.8.3 / Release / 原生 windows 平台与 software Quick 后端。

- 本机 `auto` 实际启用 `wintab`。设备选择回归确认 WinTab 后端接受 `wintab` 并拒绝重复的 `wmpointer`；Windows Ink 路径继续接受 `wmpointer`。
- `duplicateTabletPressStillEndsOnRelease` 在真实窗口上先注入被拒绝的 `wmpointer` Press 和 LeaveProximity，再以 WinTab 风格设备完成 Press、重复 Press、Move、Release。被拒绝流没有开始或结束笔触，重复 Press 后仍正常收笔并只产生一条历史。
- 既有离笔回归两行（笔刷、液化）继续通过：未收到 Release 时 proximity loss 结束任务，迟到 Release 不影响下一笔。
- 定向命令：`qt_transform_tests tabletBackendSelectionChecksDriverStateAndPersistsChoice tabletProximityLossEndsStrokeAndEditingRemainsUsable duplicateTabletPressStillEndsOnRelease`。含初始化/清理共 `6 passed, 0 failed`，日志 `artifacts/tablet-duplicate-device-fix.txt`。
- 标准完整 Release 与 C ABI 生成头检查通过，产物更新为 `build/bin/Release/drawverse.exe`。未运行无关全量测试。

输入仍为真实窗口中注入的 QTabletEvent，未代替实体笔驱动的连续压力、悬停与翻面验收；本机后端探测为 WinTab，ABI1.79/state45 保持不变。


### 2026-10-26 手绘笔按钮重复点击与顶栏菜单

用户反馈高漫驱动启用Windows Ink，笔点击像素增加2px，顶栏菜单打开后立即关闭。单路QWindowSystemInterface Tablet对CompactSpinBox只增加1，附加带Windows笔来源标记的原生鼠标后可增加到2。既有wmpointer Tablet过滤覆盖不到该鼠标消息；Qt在部分WinTab路径可能仍将其交给普通鼠标入口。

生产改动仅TabletInput：WinTab实际启用时安装原生消息过滤器，在dispatcher入口消费具有MI_WP_SIGNATURE且非touch的客户端笔鼠标移动/按钮消息。仅匹配应用已有Quick窗口HWND，普通鼠标、触摸标记、滚轮、非客户区、非Quick系统对话框与Windows Ink后端均放行；Qt未处理Tablet时生成的控件鼠标回退保留。无按时间/位置防抖，不改按钮步长或菜单业务。

最终新增tabletClickWithNativePenMouseDoesNotRepeatControlsOrDismissMenu使用真正Windows SendInput队列携带dwExtraInfo，结合已注册WinTab设备的Qt平台Tablet入口：单笔→按钮+1；伴随笔鼠标→值不再变化；无标记的原生鼠标→正常+1；两次快速独立笔点击→各+1；顶栏文件菜单打开后伴随消息不能关闭；文档未绘画/历史不变。分类断言还覆盖touch标记、滚轮、非客户区和Windows Ink放行。先前用SendMessage的探针能复现原控件重复，但它绕过Qt dispatcher原生输入过滤，不能作为修复后验收；最终改用SendInput，未放宽点击/菜单断言。

ordinaryTabletControlsAndTextFocusRemainNormal追加单路像素按钮+1，原快速点击、复选框/滑条/文本焦点保持；连同selectedBackendAlsoFiltersNativeTabletMenu和duplicateTabletPressStillEndsOnRelease，最终软件/D3D11各6项通过（四功能+初始化/结束）。按用户要求仅跑相关最小用例，未跑全套。Release应用与定向测试构建、生成头检查和diff检查通过，build/bin/Release/drawverse.exe更新。无Rust/ABI1.80/state45变化。

日志：artifacts/pen-click-final-{d3d11,software}.txt、pen-click-final-build.log。测试验证实际Windows输入队列、Qt控件和菜单行为，未使用实体高漫采样，实际驱动持续压感/侧键/翻面与用户点击手感仍待实机确认。

### 2026-10-26 实体反馈未解决，采集进行中

用户确认重复点击仍存在，撤回“已修复”的实体结论。加入默认关闭的DRAWVERSE_TABLET_TRACE诊断，开启时记录点击原生消息/extra标记、实际后端以及到达窗口的Qt指针设备和来源，最多10000行；不记录按键或文档内容，不改变事件接受状态。Qt诊断过滤器只能看到尚未被其他应用过滤器消费的窗口事件，因此缺少Qt事件不能单独证明驱动未发送；原生队列记录用于对照。

drawverse_runtime与qt_transform_tests Release构建通过。开启诊断后仅运行tabletClickWithNativePenMouseDoesNotRepeatControlsOrDismissMenu、ordinaryTabletControlsAndTextFocusRemainNormal，D3D11共4 passed（含初始化/结束）；artifacts/tablet-trace-smoke.txt与tablet-trace-smoke.log确认日志字段，未宣称实体修复。已打开标准exe，实体采集目标为artifacts/gaomon-physical-clicks.log，等待用户单击像素+和文件菜单。

### 实体日志修复与用户复核完成

用户完成像素+、顶部菜单、复选框复现。gaomon-physical-clicks.log显示实际后端wintab；同次点击先送wintab Tablet及Pen设备鼠标回退，再送core pointer的普通鼠标按钮。后一消息时间戳与WinTab完全相同、位置只差取整，extra按下为0x11c/0x48/0x3c等低值、释放为0，上一补丁的Windows笔签名过滤未覆盖。

补充固定32记录的WinTab按钮包配对，在Canvas/Workspace路由前及全局窗口过滤器执行。只消费Mouse设备、同精确timestamp/phase/button且位置距离不超过2逻辑像素的第二路按钮与双击；Pen设备Qt回退、不同timestamp鼠标、Windows Ink及原touch路径保持。不用时间窗口或近邻点击防抖。日志环境变量不设置时不写文件；窗口事件过滤同时承担配对功能，因此不依赖开启诊断。

标准build/bin/Release/drawverse.exe于2026-10-26 20:54:59构建更新后打开，实体复核记录gaomon-physical-recheck.log。用户明确确认“**三项都正常**”：像素+每次只加1、菜单保持展开、复选框只切换一次。本结论覆盖上述实体点击，未扩展为持续压力/侧键/翻面验收。

最小回归仍为四功能：tabletClickWithNativePenMouseDoesNotRepeatControlsOrDismissMenu追加按实体字段保留时间戳的SendInput回放，原生包先排队再交付Tablet，三次像素+各+1、三次菜单保持及三次复选框逐次切换，普通鼠标与快速独立笔点击保留。ordinaryTabletControlsAndTextFocusRemainNormal、duplicateTabletPressStillEndsOnRelease、selectedBackendAlsoFiltersNativeTabletMenu保持。最终软件与D3D11各6 passed（四功能+初始化/清理），日志gaomon-final-{software,d3d11}.txt；Release应用与测试构建、生成头与diff检查通过，无Rust/ABI1.80/state45变化。

中途软件回归的普通鼠标断言失败，点击日志没有对应原生消息；新增WindowFromPoint检查证实落点命中另一个DrawVerse窗口。测试窗口置顶并对原生落点作强断言后，两后端在用户程序仍打开时通过，未放宽按钮或菜单断言。日志gaomon-software-{probe,target}.txt保留失败证据，未作为生产输入过滤依据。按用户要求未运行无关全套。


## <a id="cursor-pose-continuity-validation"></a>主线 B2 — Cursor Pose Continuity & Direction Diagnosis 验收

2026-10-23。关联 [Issue #2](https://github.com/MoHanFox/DrawVerse/issues/2) 的⑥；没有进入主线 C，没有方向滤波或通用性能优化。

### B1 合并与本轮版本

- B1 完整差异核查：`d846e8a03c63a590defc314c792fc2e6be3d6cfd`，产品/测试仍为 `c8c9096`，之后仅文档。复用 23 个功能函数、27 个功能数据行证据，阶段一未重新构建 B1 或重跑整个 B1 组合；阶段二仅为下述两项扩展失败建立独立基线对照。
- [B1 PR #5](https://github.com/MoHanFox/DrawVerse/pull/5) 普通 merge commit 已合并，准确 head SHA 校验；远端确认 MERGED，无冲突、阻塞审查或必需检查，无管理员绕过。
- 合并及 B2 实际基线：`a844abe8797e286af36d429c2533b10496eace22`。fetch 后确认包含 B1 HEAD，才创建 `fix/issue-2-cursor-pose-continuity`。
- B2 修复/测试提交：`f2fb70486b0a41ba2fb9d0ae041fe83ac219fb6a`；本报告及索引另作收尾提交，不改变产品。未沿用已合并分支开发。
- Windows 10 19045；原 Qt 6.8.3 MSVC x64、MSVC 14.43、CMake 4.4.4、Ninja 1.12.1、Rust 1.99.1；无环境/依赖升级。
- Native windows 可见 Release。实际 QRhi：D3D11 / AMD Radeon(TM) Graphics，1002:1638 flags0；日志有实际设备初始化。逻辑 DPI96，TransformTests DPR1，UiTests 与运行包 DPR1.1。不是仅依据环境变量判断。
- 请求 auto，启动及 TransformTests 确认实际 wintab；虚拟 Qt 设备不等于实体 WinTab 驱动认证。

### 失败序列与修复

新测试先在基线产品、仅增加测试时执行：`before.txt` 的 **5 个功能数据行均失败**，不是在修复后推测旧版行为。

| 条件与独立预期 | 旧版实际 | 修复后相同条件 |
|---|---|---|
| 已捕获旋转笔触，角度60°、圆度.35、pressure=.6、radius12；同一调用栈改下一笔的角度控制/角度17°/radius28/圆度.8 | 可见 Canvas 和实际 CanvasPane QML 都从60°回退0°；半径7.2→12 | 保持60°、圆度.35、半径7.2；下一个有效样本rotation45/pressure.8立即显示45°、半径9.6 |
| 同画布旧笔从(230,230)到(240,240)，再由另一笔首次进入(210,230) | 首位置被算为−161.565°，预期尚无方向时基础0° | 首位置0°，其后真实向下10px立即90° |
| 同序列后真实鼠标接管，再提供相应 Quick Hover | 同上−161.565° | 0°→90° |
| 同序列后 Window Leave，再由笔重新进入 | 同上−161.565° | 0°→90° |
| 同序列后同客户端建立新文档，再进入 | 同上−161.565° | 0°→90° |

原始 `captured-pose-before.json`：captured-valid / next-stroke-settings-pending 分别为60°/0°、半径7.2/12，均 visible=true、drawing=true。同栈颜色 pending 本身仍为60°，没有将它写成颜色即时显示缺陷。原 A 固定斜线角度稳定的有限观察，不能排除上述状态问题或真实微小位移问题。

根因及边界：

1. `brushCursorPose` 的全局 persistencePending 早退挡住了**已有捕获绑定**。现在只有 hover 路径等待新偏好及目录匹配；在途使用既有 m_strokePose，未加最后有效姿态缓存。关闭、未就绪、液化、未绑定和 native read 失败仍使用原基础回退；不隐藏真实错误，不新增重试机制。
2. 显示位置历史原来没有设备和文档身份，悬停退出也未清理。现在以 CanvasItem 自身、client/document generation、pointing device、笔尖 tool 和连续归属为边界；生命周期/悬停离开清理。有效接触越过画布边缘仍保留其接触方向。下一笔 Press 仍按既有语义重置方向。
3. Quick Hover 只继承同设备、同笔尖的最近笔样本几何；新笔不会借用旧笔的旋转/倾斜。新有效样本立即接管。

**必须失效与接管**：切换笔刷/尺寸/形状时，hover 原有清除、catalog source/preparation 匹配与当前 base 姿态路径保持；不显示旧笔刷来掩盖准备。捕获笔触内的参数变更属于下一笔，结束时立即转为当前17°/radius28/圆度.8，即使仍 pending。换 client/document/device、离开、隐藏、禁用、窗口交接清除显示采样历史；无样本时回当前基础姿态。没有“所有 ready=false 一直保留旧轮廓”的规则。

### 三类诊断结果

| 类别 | 本轮观察 | 结论边界 |
|---|---|---|
| A 显示状态跳变 | 上述 captured ready→pending base→captured 恢复已证明不必要，已修；hover 新设置准备仍会回当前基础姿态 | 没有证明所有 hover 准备回退均可消除；不无限保留旧轮廓 |
| B 方向输入/上下文 | 四类首位置污染已修；静止重复5次维持45°，慢移.1/.05px三次为26.565°，真实转弯立即90°；缩放1→1.5和平移后向下移动仍90° | 不等于排除真实噪声 |
| B 合成微位移 | .0001逻辑px 四向往复仍依次0°/90°/180°/−90° | 这是代码响应的合成探针，不是学生驱动噪声分布；未改变1e-9方向阈值，无新滤波参数 |
| C 表示/对称性 | (−10,+.01)/(−10,−.01) 为+179.9427°/−179.9427°；椭圆模180°差约.1146° | 数值差约359.885°不代表椭圆旋转近一圈；只适用于此对称椭圆，不外推不对称图片笔尖 |

角度、半径、圆度、可见性、位置/位移、设备/画布及 pending 记录于 `final/extended-direction/direction-diagnosis.json`（19个状态）和 `final/captured-pose.json`（6个状态）。原 InteractionTrace 仍有界200000条、默认关闭，仅补采样上下文/方向及最终几何字段；无逐事件同步写盘，测试结束统一导出。ready 与 pending/captured、相邻单调时间和调用 Scope 一起解释；单次 ready=false 不能独立证明可见抖动。没有普通文本或系统键盘记录。

### 专项结果与已有失败

| 运行日志 | 功能函数 | 功能数据行 | 结果（不含 init/cleanup） |
|---|---:|---:|---|
| final/transform.txt | 12 | 13 | 13通过，0失败，0跳过 |
| final/ui.txt | 7 | 10 | 8通过，2失败，0跳过；下述修复前对照 |
| final/color.txt | 1 | 1 | 1通过，0失败，0跳过 |
| **合计（按独立用例计数，不叠加重跑）** | **20** | **24** | **22通过，2既有失败** |

每组 init/cleanup 各2行，不计上述功能用例。新增4个功能函数/7行全部通过；`final/simple-dynamic.txt`、`final/direction-coverage.txt` 分别是补充简单/动态显示及慢移/实际平移断言后的1行定向补跑，均通过，不重复累计。其余组合的产品实现未变化。

- 新捕获用例在真实 CanvasPane QML 上作**同栈**断言；没有用 QTRY 等到暂时回退过去。QTRY 只等待真实准备、历史与帧状态，不作为延迟指标。
- 相同位置、压力、旋转与按键的有效 Press/Move/Release 序列（自然时戳不同，未启用时间动态），参考笔触与中途改下一笔参数/颜色的笔触，完整 QImage 像素逐一相等；单历史、撤销、重做后的完整帧仍相等。没有修改 tabletSample/mouseSample 或核心提交路径。
- 同设备 Quick Hover 保持80°/.25，新设备无几何时0°/.5；补充压力.5下实际/简单轮廓宽度12/24，切回实际12，pending时仍按捕获样本显示45°。
- 既有实时压力/倾斜/旋转与捕获、Windows Ink缓存Hover/帧、原生光标恢复；B1接触归属、窗口交接、Space漏松键、静止快捷键、失焦/隐藏/销毁、重复Press及画笔/液化离笔、连续24笔加后继编辑均通过。
- 颜色仅跑 `beforeDebouncePixelsSaveAndReopen`：未到保存防抖时绘画的实际新色、保存和重开通过。

两项既有失败原样保留：

- `brushCursorPreferencesAreGlobalPersistentAndNeverExported`：新文档客户端 cursorWidth=2 未传播至首客户端，实际0。
- `cursorImageQmlWhiteAlphaIndependentOutlineCapturedStrokeAndRestart`：复合第二图片的 isVisible=false。其涉及历史双重/第二轮廓路径，未放宽断言、改为skip或将其算通过。

`expanded-standalone.txt` 在B2单独运行仍为这两项失败。为区分回归，新增独立工作树 `E:\Git\DrawVerse-main-b2-baseline`，准确检出B1合并提交a844abe；独立CMake build和Cargo target，复制既有Cargo缓存后按原入口实际构建（不是替代构建契约）。`baseline-expanded.txt` 在该未修改产品/测试上也得到完全相同的两项断言失败，2 failed，0 skipped；基线配置与构建日志均保留。未扩大修复。

首轮新捕获用例最后的 .8 与 f32 返回0.800000011921精度不匹配，记录在 `after-first/ui.txt`；最终独立预期改为 `qreal(float(.8))`，未放宽此前60°、半径、QML、真实像素或方向归属断言。

没有跑全量 check.py、A矩阵、软件后端矩阵或新CI。增量构建的 cbindgen 检查通过；无依赖、锁、ABI、格式、state版本或Rust代码变更。

### 重复运行

沿用英文入口的 Developer PowerShell 和既有 Qt/CMake/Ninja PATH：

```powershell
Set-Location E:\Git\DrawVerse-local-build
cmake --build build --target qt_transform_tests qt_ui_tests qt_color_state_tests drawverse_runtime -j 2
$run=Join-Path $PWD ('artifacts/issue-2-main-b2/repro-'+(Get-Date -Format yyyyMMdd-HHmmss-fff))
New-Item -ItemType Directory -Path $run -ErrorAction Stop | Out-Null
$env:PATH=(Join-Path $PWD '.tools/qt/6.8.3/msvc2022_64/bin')+';'+$env:PATH
$env:QT_QPA_PLATFORM='windows'; $env:QT_QUICK_BACKEND=$null
$env:QSG_RHI_BACKEND='d3d11'; $env:QSG_INFO='1'; $env:QSG_RHI_DISABLE_DISK_CACHE='1'
$env:QML_DISK_CACHE_PATH=Join-Path $run 'qml-cache'
$env:TEMP=Join-Path $run 'temp'; $env:TMP=$env:TEMP
New-Item -ItemType Directory -Path $env:TEMP | Out-Null
# 仅这些专项测试显式启用有界诊断，设置输出目录；正式应用不读取此测试变量。
$env:DRAWVERSE_B2_EVIDENCE_DIR=$run
& ./build/bin/Release/qt_ui_tests.exe capturedCursorPoseSurvivesPendingPreferences cursorDirectionStartsAtOwnershipBoundary liveTabletPoseTracksTiltRotationPressureAndCapturedStroke windowsInkTabletPositionSurvivesCachedQuickHoverAndFrames tabletDirectHoverEntryAndWindowCursorRestore -o "$run/ui.txt,txt"
& ./build/bin/Release/qt_transform_tests.exe cursorDirectionTurnsRebasesAndWraps quickHoverDoesNotReuseAnotherPensGeometry tabletContactMoveBelongsToPressedCanvas tabletWindowHandoffClearsPreviousOutline missingSpaceReleaseRecoversWithoutPointerMovement tabletFocusAndMouseUngrabCancelOnlyAcceptedStroke shortcutKeysUpdateLikeSpaceWithoutPointerMovement physicalShortcutsUpdateQmlWithoutPointerOrKeyEvents shortcutCursorSurvivesModifierlessTabletMoves duplicateTabletPressStillEndsOnRelease tabletProximityLossEndsStrokeAndEditingRemainsUsable continuousStrokesKeepPublishingFramesAndAllowLaterEdits -o "$run/transform.txt,txt"
& ./build/bin/Release/qt_color_state_tests.exe beforeDebouncePixelsSaveAndReopen -o "$run/color.txt,txt"
```

已知扩展失败另用 `qt_ui_tests.exe brushCursorPreferencesAreGlobalPersistentAndNeverExported cursorImageQmlWhiteAlphaIndependentOutlineCapturedStrokeAndRestart` 复现，保留失败，不混入通过数字。Qt合成设备和事件为本轮主输入；只有复用的B1键盘用例用了OS SendInput，没有原生笔包注入、实体数位板或肉眼无闪烁验收。

### 完整运行包及学生复测

B2新目录 `E:\Git\DrawVerse-local-build\artifacts\issue-2-main-b2\runtime`，含Qt DLL、platforms/qml、LICENSE、BUILD.json和隔离脚本。EXE SHA256：`CCDFE4156004448DD439A40B75D1C51061568570B1DB8C7E6C5C73DBC724655E`。复制整个目录；没有执行附带VC安装器。移除Qt SDK PATH的preview完成三笔、截图并退出0；包内启动脚本普通可见窗口也正常关闭0，日志在runtime-preview/和launcher-smoke/。

B1包仍为 `artifacts/issue-2-main-b1/runtime`，EXE摘要仍为`6EBD5B0D7ADB94EC7EF170F97A4F0F3BBCCBFABA761AEF6398F187904E5ADD0C`，没有覆盖或删除。对照工作树 `E:\Git\DrawVerse-main-b2-baseline` 及原颜色对照工作树均保留，独立CMake/Cargo产物；仅复用Qt SDK和复制的编译缓存。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File E:\Git\DrawVerse-local-build\artifacts\issue-2-main-b2\runtime\Start-DrawVerse.ps1 -TabletApi auto
```

每次创建新的 sessions/student-*，配置/笔刷/工作区/暂存均隔离；不读写原用户笔刷与绘画文件，不自动上传。正式普通运行仍不开 InteractionTrace。本轮没为实机新增通用事件采集器，测试JSON不能冒充学生真实流。

学生清单，当前均为实体待验收：

1. 记录板型号、驱动、Windows缩放、屏幕、请求和实际输入后端；保留会话启动日志、BUILD.json。先用隔离默认笔刷，不覆盖真实资源。
2. **B1**：静止悬停按/松Ctrl/Alt/Space，普通按钮点击、菜单打开关闭、画布和浮窗往返、连续绘画/离笔回来、鼠标接管；观察Windows光标残留和肉眼闪烁。
3. **B2**：设大小24、圆度30%的非圆形轮廓，角度控制direction；分别静止、慢移、停下再移和明确转弯。再用可用的倾斜/旋转动态，切笔刷、尺寸、工具及文档，缩放/平移后移动。不要用圆笔证明角度稳定。
4. 调参/切笔刷时区分在途捕获轮廓与抬笔后的新设置。若仍跳变，录制画面及按顺序的操作，记录当时笔刷、参数、接触/悬停、是否跨窗口和输入设备；仅保存到新会话。需要学生真实近静止位移/倾斜/旋转数据后再决定是否做B2后续方向噪声处理，不能从.0001px合成探针确定滤波参数。

**结论**：自动化确认两类状态缺陷已修：在途捕获姿态被pending挡回基础、显示方向历史跨输入上下文污染。真实微小位移仍按原算法响应；真实资源、实体设备、肉眼抖动及输入到显示延迟未验证。不能宣称主线B或Issue⑥已全部关闭。仅推送B2功能分支，不创建PR、不合并，不进入主线C。


## <a id="tablet-input-cursor-ownership-validation"></a>主线 B1 — Tablet Input & Cursor Ownership 验收

2026-10-23。关联 [Issue #2](https://github.com/MoHanFox/DrawVerse/issues/2) 的②及⑥输入污染；这是主线 B1，不是历史颜色专项，也没有进入 B2 方向滤波。

### 版本与环境

- 实际基线：`d89fb9ebada77f870b1433a37d4e2b4bad51c63f`；开始及收尾 fetch 后 upstream/develop 均未变化。
- 修复与测试提交：`c8c9096da2a6245f97918d5502fd1bd677116941`。后续本报告/索引提交不改变产品代码。
- 分支：`fix/issue-2-tablet-input-cursor`，从该基线新建；未沿用颜色分支。
- Windows 10 家庭中文版 19045；原有 Qt 6.8.3 MSVC x64、VS 2022 / 14.43、CMake 4.4.4、Ninja 1.12.1、Rust 1.99.1。没有升级环境或依赖。
- Native `windows` 可见 Release 窗口；实际 QRhi 为 **D3D11 / AMD Radeon(TM) Graphics**，vendor `1002`、device `1638`、flags `0`。不是仅根据环境变量判断。
- 屏幕 LQ156M1JW26，逻辑 DPI 96。TransformTests 最小窗口 DPR 1；UiTests 和正式应用沿用 `configureUiScale()` 的 1.1，正式启动日志 DPR **1.1**。没有把不同入口的倍率写成相同。
- 请求输入后端 `auto`，Qt 实际启用 `wintab`；菜单拒绝测试请求 `wintab` 后也确认实际为 `wintab`。这不等于实体数位板已验收。
- 正式 EXE SHA256：`6EBD5B0D7ADB94EC7EF170F97A4F0F3BBCCBFABA761AEF6398F187904E5ADD0C`。

### 失败证据与最小修改

前四行是在产品代码尚未修改的基线上确认；没有只凭源码猜测复现。事件位置、设备、按钮与接触状态由专项明确设置。

| 修复前序列 / 断言 | 实际失败 | 根因与修改 | 修复后 |
|---|---|---|---|
| 同窗口 A/B 两画布；A Press(150,150)，接触 Move(430,150) 越过 B | A 仍停在 (150,150)，预期 (430,150) | B 后安装的应用过滤器把 A 的接触 Move 当悬停消费；接触归属独立于悬停归属，只有已接纳画布及设备可续接 | A 收到移动；B 无历史；实际红色像素、单历史、撤销/重做和继续绘制通过 |
| 鼠标笔触进行时，无关笔设备 LeaveProximity | `client.drawing()` 变 false | 原来所有画布按 client.drawing 收尾；现在只结束本画布接纳、设备匹配的笔接触 | 鼠标及另一设备的笔触保持；所属笔离笔正常结束 |
| 笔从第一窗口直接 Hover 到第二窗口，未收到旧 Quick HoverLeave | 第一窗口 QML 轮廓仍 true | 只转移原生光标，没有结束旧悬停显示；释放归属同时发布 QML 状态，并避免恢复失效 Blank | 旧轮廓 false、旧窗口非 Blank；新窗口持有；缓存 Hover 不复活旧轮廓，鼠标可接管 |
| 实际启用 WinTab；wmpointer Press/Release 直接到原生混合模式菜单 | `activated` 为 1，预期 0 | 原过滤在 Canvas 窗口边界，菜单可先转成 mouse；两个处理入口前复用同一后端拒绝函数 | 被排除流动作 0、菜单保持；有效 WinTab 风格点击动作 1、模式 0→3、菜单关闭，无绘画历史 |

原始证据分别为 `contact-before.txt`、`ownership-before.txt`、`routing-before.txt`，修复后初次四项为 `ownership-after.txt`。均在 `artifacts/issue-2-main-b1/`。

扩展验收又发现以下缺口。它们在本轮已有部分修改的中间版本上增测，不冒充整版 d89 的重新测量；对应路径修改前的失败仍保留。`pre-space-product.patch` 保留 Space 调查开始时的产品差异。

| 追加失败序列 | 证据 | 收尾 |
|---|---|---|
| OS SendInput 按下 Space，应用内仅吞掉松键；物理已松开、指针不动 | `space-before.txt`：QML pan 在 600ms 验收等待内不恢复 | 复用原 16ms 轮询，连续两次物理松开后清除**已接纳** Space；不通过轮询获取 Space，不读取完整笔尖姿态 |
| A 拥有笔悬停，B 的应用过滤器先消费 Space | `space-owner-before.txt`：窗口 Blank，预期 OpenHand | 有笔悬停归属时，非所属画布让出 Space；即时检查窗口光标与轮廓，不靠后续指针移动 |
| 接纳笔接触后隐藏画布 | `hidden-contact-before.txt`：drawing 仍 true | 隐藏、禁用、取消交互、换窗口/客户端及销毁复用已有取消路径，释放接触归属；隐藏/销毁专项均不新增历史，后继画布可继续绘制 |
| 销毁替代画布，再在同进程建立下一窗口 | `lifecycle-pair-console.txt`：计时事件中 access violation | QQuickItem 基类析构仍发出一次 windowChanged，回调可访问已析构的成员计时器；派生析构入口断开自身信号到自身回调。`lifecycle-reentry-pair.txt` 及最终组合通过 |

生命周期测试也检查了原生光标的旧 Blank 恢复：它可能来自同一画布先前的鼠标轮廓，失去悬停后不能继续恢复该隐藏值；普通 Wait 光标的原有恢复仍由既有专项确认。

早期夹具与开发中失败未删除：最初双客户端夹具未采用运行时共享目录连接，未到达移动断言；最终改用实际共享连接。伪造 UngrabMouse 不会调用 Quick 的失抓回调，事件投递外 grabMouse 也被 Qt 拒绝；最终使用真实 Quick 鼠标抓取再 `ungrabMouse()`。连续窗口测试显式提供 Enter，因为激活窗口并不意味着鼠标已进入；原来的快捷键断言没有放宽。上述夹具失败不计作学生驱动缺陷。

### 最终专项结果

| 入口 / 最终日志 | 功能函数 | 实际功能数据行 | init/cleanup | 结果 |
|---|---:|---:|---:|---|
| qt_transform_tests / `transform-passed.txt` | 14 | 15 | 2 | 17 passed，0 failed，0 skipped |
| qt_ui_tests / `ui-passed.txt` | 7 | 10 | 2 | 12 passed，0 failed，0 skipped |
| qt_color_state_tests / `color-passed.txt` | 2 | 2 | 2 | 4 passed，0 failed，0 skipped |
| **合计** | **23** | **27** | **6（不计功能用例）** | **27 个功能数据行通过** |

具体核对：

- 静止 Ctrl/Alt/Space 的 item/窗口光标和 QML 轮廓；缺 modifier 移动、丢失松键；文本框实际得到 `a b`，没有被画布抢走 Space。
- 仓库 CompactCheckBox：Press 后 8 次按住移动仍为 0 动作，Release 后 1 次；再连续两次合法点击累计 3 次；右侧键不当作左键。真实 CompactSlider 可拖动。输入使用 Qt WindowSystemInterface，再走 Qt 事件与正常控件合成路径。
- 实际 QML 原生/兼容混合模式菜单，鼠标/笔各一行：选择、关闭、菜单外关闭不穿透绘画；下一次独立落笔正常。另复用真实菜单跨浮窗打开/关闭专项。
- 多画布接触归属、另一设备离笔、重复 Press/Release、异常离笔（画笔与液化）、WindowDeactivate、Quick 失抓、隐藏与销毁后继续绘制；只保留应有历史。
- 既有 Windows Ink 缓存 Hover/真实帧、伴随鼠标接触隔离、真实鼠标接管、压力/倾斜/旋转与在途姿态专项通过。没有改采样字段、方向阈值、滤波或 Rust 算法。
- 连续 24 笔的最新帧与实际显示像素，液化/变换取消后第 25 笔仍发布；保持“画布停更但能保存”修复的专项。
- 颜色路径：QML 色块立即更新，以及防抖未到期前绘画的真实像素、保存及重新打开；既有吸色环鼠标/笔拖动也通过。

未跑全量 check.py、A 性能矩阵、软件后端矩阵或无关旧失败；无 CI、依赖、ABI、配置格式变更。增量构建内既有 cbindgen 字节检查通过。

### 复制运行

在现有英文入口的 Developer PowerShell 中，沿用原 Qt/CMake/Ninja PATH。以下创建新的证据目录，不清空旧数据：

```powershell
Set-Location E:\Git\DrawVerse-local-build
cmake --build build --target qt_transform_tests qt_ui_tests qt_color_state_tests drawverse_runtime -j 2
$run = Join-Path $PWD ('artifacts/issue-2-main-b1/repro-' + (Get-Date -Format yyyyMMdd-HHmmss-fff))
New-Item -ItemType Directory -Path $run | Out-Null
$env:PATH = (Join-Path $PWD '.tools/qt/6.8.3/msvc2022_64/bin') + ';' + $env:PATH
$env:QT_QPA_PLATFORM='windows'; $env:QT_QUICK_BACKEND=$null
$env:QSG_RHI_BACKEND='d3d11'; $env:QSG_INFO='1'; $env:QSG_RHI_DISABLE_DISK_CACHE='1'
$env:QML_DISK_CACHE_PATH=Join-Path $run 'qml-cache'
$env:TEMP=Join-Path $run 'temp'; $env:TMP=$env:TEMP
New-Item -ItemType Directory -Path $env:TEMP | Out-Null
$cases=@('tabletContactMoveBelongsToPressedCanvas','proximityLossDoesNotEndMouseOrOtherPenStroke',
 'tabletWindowHandoffClearsPreviousOutline','selectedBackendAlsoFiltersNativeTabletMenu',
 'ordinaryTabletControlsAndTextFocusRemainNormal','missingSpaceReleaseRecoversWithoutPointerMovement',
 'tabletFocusAndMouseUngrabCancelOnlyAcceptedStroke','shortcutKeysUpdateLikeSpaceWithoutPointerMovement',
 'physicalShortcutsUpdateQmlWithoutPointerOrKeyEvents','shortcutCursorSurvivesModifierlessTabletMoves',
 'duplicateTabletPressStillEndsOnRelease','duplicateMousePressStillEndsOnRelease',
 'tabletProximityLossEndsStrokeAndEditingRemainsUsable','continuousStrokesKeepPublishingFramesAndAllowLaterEdits')
& ./build/bin/Release/qt_transform_tests.exe @cases -o "$run/transform.txt,txt"
& ./build/bin/Release/qt_ui_tests.exe tabletDirectHoverEntryAndWindowCursorRestore tabletHoverTracksOutlineThroughWindowAndItemDelivery windowsInkTabletPositionSurvivesCachedQuickHoverAndFrames liveTabletPoseTracksTiltRotationPressureAndCapturedStroke toolComboMouseAndTabletOwnerWindowClicksNeverPaintThrough menusReopenWithoutGhostsAndFloatBesidePanels eyedropperRingComparesColorsDuringMouseAndTabletDrag -o "$run/ui.txt,txt"
& ./build/bin/Release/qt_color_state_tests.exe qmlSwatchesUpdateImmediately beforeDebouncePixelsSaveAndReopen -o "$run/color.txt,txt"
```

按日志中的实际结果判断成功；QTRY 只等待状态/回执，不是交互延迟指标。没有新增通用追踪或性能框架，也没有把截图、等待或进程时长作为性能结果。

### 可运行交付与学生清单

完整部署目录：`E:\Git\DrawVerse-local-build\artifacts\issue-2-main-b1\runtime`，对应修复提交 c8c9096，包含 Qt DLL、platforms、qml、LICENSE 与启动脚本，约 115 MiB。保留原部署附带的官方 VC 运行库安装器，但本轮未执行安装。交付时复制**整个目录**；不是单独 EXE。

```powershell
# 包内入口；每次建立新的 sessions/student-* 隔离配置，不覆盖原用户数据。
powershell -NoProfile -ExecutionPolicy Bypass -File E:\Git\DrawVerse-local-build\artifacts\issue-2-main-b1\runtime\Start-DrawVerse.ps1 -TabletApi auto
# 仓库入口，也可显式选择 wintab 或 windows-ink；实际值以 stderr.log 为准。
powershell -NoProfile -ExecutionPolicy Bypass -File tools/run-tablet-input-check.ps1 -TabletApi auto
```

已从完整复制目录启动：移除 Qt SDK PATH 后，以现有 `--preview` 接口绘制三笔、生成 `runtime-preview.png` 并正常退出；另以学生脚本打开普通窗口，经原生 CloseMainWindow 正常关闭。`launcher-smoke-2/stderr.log` 记录请求 auto、实际 wintab、D3D11 和 AMD 硬件；`binary.json` 可核对 EXE。最初 GUI stderr 未强制输出、以及启动探针读取正在独占写入的日志等夹具问题保留在早期日志，不计入功能通过。首次脚本启动遇到本机 Windows PowerShell 的 Get-FileHash 不可用，已改用 .NET SHA256；该失败与产品行为无关。

`--profile-dir` 将输入偏好、笔刷资源、文档客户端及工作区统一隔离；脚本将临时文件和缓存指向同一新会话，退出后恢复进程环境。本机默认路径的 DrawVerse.ini 启动前不存在、启动后仍未创建（`user-settings-before.json` / `user-settings-after.json` 的哈希均为 null），这不是已有文件的哈希校验。没有写原笔刷资源或绘画文件。

人工验收，当前全部为**实体设备待验收**：

1. 记录板型号、驱动版本、请求/实际输入后端、Windows 缩放及屏幕；保存新会话的启动日志。
2. 新建测试画布，悬停不动依次按/松 Ctrl、Alt、Space；检查轮廓与 Windows 光标是否残留或肉眼闪烁。
3. 笔点击普通开关、混合模式及主菜单，再选择、菜单外点击或 Escape 关闭；一次有效点击只发生一次动作。
4. 在画布、浮动面板/画布和弹窗间往返；以鼠标接管再回到笔，检查位置、轮廓和光标归属。
5. 连续绘制、离笔再回来、重复按下/放开与切换窗口；核对一笔一历史、撤销/重做及继续绘画。只保存到会话目录。
6. 观察固定方向、慢移、近静止位移的残余方向抖动；记录是否仍出现，不把本轮状态修复写成方向稳定算法已经完成。

本轮没有为证明代码问题新增真实逐事件采集器，也没有系统键盘监听。学生脚本的启动元数据是按需入口，关闭应用即停止；不记录普通文本输入，不自动上传。正式普通启动不启用这些图形诊断环境变量，原 InteractionTrace 默认仍关闭。

### 结论与未覆盖

**自动化确认的修复**：排除后端不再绕过菜单过滤；接触归属不被其他画布抢占；无关设备离笔不结束鼠标/另一笔笔触；窗口交接和生命周期退出释放显示状态；Space 漏松键可恢复，非所属画布不抢其显示更新；销毁时不再重启已析构计时器。

**仍需学生实机确认的表现**：Windows 光标肉眼无闪烁、真实驱动是否重复发动作、未标明来源的 OS 伴生鼠标包是否仍污染悬停。Qt 合成设备即使命名为 wintab/wmpointer 也不是实体认证。OS 原生注入仅用于键盘 SendInput，没有进行原生笔包注入。

没有学生真实笔刷、实体数位板连续压力/倾斜/翻面数据，未测输入到显示延迟；不声称学生全部卡顿或⑥已修复。有效微小位移的方向更新保持原样，剩余真实方向噪声候选交给 B2 实采后判断。本阶段止于代码、专项与实体复测交付，不创建 PR、不合并、不关闭 Issue。


## <a id="brush-composite-pose-validation"></a>复合笔尖原生几何验收

2026-10-15，Windows/MSVC，ABI1.49。仅相关最小回归，未运行完整tools/check.py。

- paint-core brush_composite_pose：3个用例通过。主几何与旧入口一致、第二关闭/开启、灰度/双色有效溢出、主/第二图片角色、独立旋转倾斜与能力回退、相对半径使用绑定主标称大小、固定边宽使用主实际压力、独立PCHIP曲线与关闭压感配置、无效几何输入拒绝。
- 内部composite_cursor_radius_matches_actual_base_dabs通过：2种尺寸模式×2种边宽规则×5个正负/零偏移×3个标称半径×4个压力，共240组；已知与未知悬停压力均和真实无抖动配对dab半径比较（按DTO f32精度）。
- paint-ffi brush_pose：2个用例通过。新旧读取同主姿态、复合64字节布局、两种压力已知状态/绑定半径覆盖、所有标志/向量及无效point错误清空两套结果；库销毁后保留捕获，clear与失效句柄清空。准备Busy分支若发生也检查清空，不声称强制触发Busy调度。
- C/C++静态/共享4项ABI smoke通过，新入口实际链接调用、64字节/字段偏移断言与clear后输出清零检查。
- Release构建、cbindgen生成头--check、paint-core/paint-ffi全目标clippy -D warnings通过。Qt旧动态数位笔/在途姿态与描边模板真实像素/历史2项回归通过。

日志：artifacts/brush-composite-pose-{core,dabs,ffi,clippy,header-check,build,abi}.log及brush-composite-pose-qt.txt。FFI调用者内存只经pointers读写，先清输出再验证，注册表锁在姿态snapshot前释放；不保留调用者内存。

这是基础几何接口阶段；Qt尚未接入双轮廓/第二图片轮廓，不包含随机散布/形状抖动、时间平滑队列与独立路径当前印章推演，也不宣称完整复合光标完成。湿混、收尖、非分隔绘制、高级ABR及其他全系统范围继续后续。


## <a id="brush-input-paging-actor-validation"></a>后台Actor输入分页验收

2026-10-17，Windows。对应[设计](../../brush/input/brush-input-paging-actor-design.md)，接续[Document验收](input.md#brush-input-paging-document-validation)。会话实际Move/End现已使用Document分页，公开C ABI调用方式和Qt提交方式保持；不是仅增加未调用的Rust入口。

SerialWorker新增可恢复回调，明确报告后续工作和暂存命令数；队列、执行中及Actor暂存共同计入原容量与保留取消槽。页间接收命令，空邮箱立即继续；重页结束后重设周期时间，并保证即使再次错过周期也给排队命令一次执行机会。回调不持有邮箱锁，非法暂存信用或panic隔离工作线程。

Move的完成水位在全部输入页完成后推进，End等笔尾和单历史成功后才完成并采用载色。湿混租约跨页持有；取消、New、stop或执行错误丢弃在途载色，普通单载体仍保留工具已有副色。未完成的笔尾恢复/重放不发布，其他安全中间页可正常渲染。取消只跳过所属当前笔触的Move前缀，不越过End/其他命令屏障；后续笔触的取消不能丢弃已结束的前笔。

必要结果：

- 任务调度8项通过：新增3项覆盖立即续页与重页公平性、暂存/执行中容量及保留取消槽、stop和非法信用隔离；保留5项旧回归。
- 新Actor 6项通过：5项直接检验真实Engine的完成水位、笔尾发布、屏障、取消/New及预算失败状态；1项真实Session线程连续两条大跨度输入，完整像素、两角色网格/revision与Document参考保持，并在第三笔中途stop验证租约释放及上一成功载色保留。不是所有6项都称为真实线程测试。
- 旧湿混双色Actor及旧入口保护7项通过；公开准备/交换/两笔等9项通过。公开图片用例新增准确旧修订重建后单次64px原始输入，密集三图片角色与起收笔开/关均对照完整像素、历史及双载色，无缩短输入或拆成8px轨迹。
- 队列溢出整笔回滚、Busy控制不取消活动笔触，两项旧回归通过。
- Qt最终Release两项功能通过（连同init/cleanup为4 passed）：`wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels`现直接提交16.5到80.5的一次64px输入后End；当前设置/颜色在途变化捕获、图片三用途VBR新目录导入及重开像素保持。`wetDualControlsLoadBothCapturedColorsPreviewAndHistory`验证两色装载、白色预览及历史。未运行无关Qt整套或硬件手感验收。
- paint-task/paint-core/paint-ffi全目标Clippy `-D warnings`、Windows最终Release及4项C/C++ static/shared ABI通过；生成头构建检查通过，无ABI、state或VBR版本变化。

初次编译漏补测试Queue新增字段及迭代器类型，修正后通过；Qt复现替换脚本因缩进未匹配时未改文件，核对后直接替换原帮助函数为64px单输入。最后补强重页调度公平条件，并重新运行任务/Actor相关回归、Clippy、Release、Qt两项及4 ABI。没有通过改变测试终点、放宽单页限制或丢弃印章消除失败。

此阶段修复原64px输入因旧单调用8M预算而整笔回滚的问题，不承诺所有大笔刷已流畅。每页8M访问/8192印章、单原子印章及原始输入总512M访问/131072印章等限制仍保留；超出明确拒绝并回滚。更广泛密集大笔刷测量/优化及其他剩余功能见[清单](../../planning/brush-system-remaining.md)。Windows整体设备手感由用户自行验收；前述偶发参数输入根因仍未定位，跨平台后置。

本机日志：`artifacts/brush-input-paging-actor-{task,tests,legacy,public,overload,busy,clippy,release-final}.log`、`brush-input-paging-actor-qt-final.txt`及控制台日志，不入库。开发exe/DLL仅在无运行中的DrawVerse时同步。


## <a id="brush-input-paging-document-validation"></a>Document真实输入分页验收

2026-10-17，Windows。对应[设计](../../brush/input/brush-input-paging-document-design.md)，前置[数值调度](input.md#brush-input-paging-kernel-validation)。本轮完成Rust Document明确入口；Actor和公开C ABI笔触仍走旧同步入口，当前Qt大跨度输入问题尚未宣称修复。

新增begin_stroke_input / continue_stroke_page / begin_stroke_finish和StrokePageResult。原始滤波一次捕获，主副调度事件直接执行既有像素算子；结束不能越过输入和尾部重放。输入分页不创建历史，完整结束才提交单历史并返回完整WetInk，包括无像素修改但已拾色的载体。取消或任意执行/存储错误清空在途状态，恢复整笔before。

起收笔准备、重放页和采用分离。保留原活动尾日记和检查点，一次恢复后按页重放；索引获取TaperUpdate因素为O(1)，不按每个事件扫描整尾。主副RGBA、几何场、随机和载色均用同一原算子。旧同步渲染也复用这个执行器，但保留原累计8M/8192预算。新执行页继续受同一页预算限制，总调度和尾部重放累计512M/131072预算；每页先收窄到剩余额度。

最小相关结果：

- `paint-core --lib input_paging_document_` 新13项通过。24组湿混开/关、双色开/关、起收笔开/关及页事件上限3/19/8192，逐输入对照旧同步真实像素，结束后主副完整采样网格/revision/几何、单历史及undo/redo保持。
- 原64px密集图片湿混双色在明确新入口完成，旧同步入口仍明确拒绝并回滚。8组图片/纹理、配对或独立双流、起收笔开/关、页大小5/8192，与不使用活动尾重放/待执行输入的已知终点一次性参考比较，完整像素和两个载色保持。参考共享已独立验过的原始段调度及原写入算子，独立取消活动尾而使用已知终点因素，不能把它说成另一套Photoshop引擎。
- 时间平滑/压力/旋转跨角度/缺失设备能力/散布，以及原地压力主副单事件页通过；无采样输出的subtick输入只采用滤波状态、不重放、不修改可见revision，后续实际笔触保持。
- 擦除、湿混涂抹、蒙版、椭圆AA选区、偏移和透明锁、低驻留分页组合与原同步像素保持。不同目标不绕过现有取样限制。
- Busy保护、输入与结束不能越过未完成页、早期或重放中Cancel、非法坐标、缩小页预算、瓦片限额、暂存写入和历史提交失败均恢复整笔像素及历史；无在途输入残留或假成功载色。每个待执行页观测工作增量在预算内；总预算包含尾重放，耗尽后失败回滚。零不透明度仍拾色并返回完整双载色，不生成伪历史。
- `--lib input_page` 10项通过（前9项加关闭独立副流正无穷哨兵1项）；接入时发现现有Document使用该哨兵，调度器仅在副流关闭时保留接受，活动副流仍拒绝。旧14400组预算分类保持。
- `--lib taper` 12项通过（包括新增分页长输入1项，其余相关旧11项），`--lib wet_dual_` 10项通过；筛选间有交叉，不能相加说成全部互不重复测试。
- paint-ffi旧Actor/拒绝保护7项及公开API9项通过，检查旧会话和准备/包/实际两笔像素、历史及工具所有权兼容。新Actor路径仍待接。
- paint-core全目标Clippy `-D warnings`、Windows Release、cbindgen头字节一致性、4项C/C++ static/shared ABI通过。无C ABI、state或VBR版本变化。没有运行无关Qt整套、跨平台或整体设备手感验收，后者由用户进行。

初始检查有两处API类型/连接问题：压力变化检查传参误用InputPoint而非f32 pressure导致编译失败；未兼容关闭副流的正无穷哨兵导致首轮像素测试准备失败。均修正并新增哨兵回归。Clippy指出枚举尺寸悬殊，改为Box持有调度器。未通过放宽像素预算或缩短64px原始输入消除测试失败。

本机日志`artifacts/brush-input-paging-document-{check,tests,kernel,legacy-taper,legacy-wet,clippy,actor,public,release,abi}.log`，不入库。下一步：Actor接入分页、页间让出执行和渲染发布、完成序列/Move/End顺序、Cancel/New/stop及共享WetTool原子采用，最后通过公开API和Qt真实64px复现才能解除用户入口限制。


## <a id="brush-input-paging-kernel-validation"></a>输入分页数值与预算验收

2026-10-16，Windows。对应[设计](../../brush/input/brush-input-paging-design.md)第1阶段。本轮交付可执行的原始输入段分页调度器和Document共用预算权重，不是画布分页入口；Document像素/起收笔重放及Actor分块仍未接，真实Qt单次64px密集图片输入限制仍存在，不宣称已经修复。

调度器保留原始输入段的主副独立步长/余量、同位置第二优先及静止压力的副后主顺序、累计弧长/方向和现有设备插值（包括原有时间戳语义）。prepare_page只生成有界事件并保留原游标，成功后adopt；过期或异实例页拒绝。保存段和小游标而非整笔印章数组。每页不超过原8192/8M预算或8192事件；单印章超页、最多4096滤波段/131072实际估算印章/512M估算访问等边界明确拒绝。

最小验证结果：

- `paint-core --lib input_page` 9项通过：8项调度事务/几何用例及1项原预算对照。不同页事件上限1/2/7/31/8192、主或独立双流、原始短段/折返/静止压力、倾斜/跨角旋转/缺失设备通道/时间与按钮逐事件完全等于独立保留的旧Document循环参考；不插终点，不让分页成为新输入点。
- 真实密集64px数值调度超过一页后完整发出所有印章；空计划、4096个无印章段、单印章/总访问/实际散布计数、极小步长导致计数溢出、非法坐标/压力/单调时间/步长/预算、缩小预算失败不前进、过期和异实例采用拒绝通过。未建立全部印章的事件数组。
- Document的原预算分支提取成主副每操作权重，并继续用于旧同步入口。4尺寸×2资源组合×3算子×4双笔刷分支×3湿混工作量×10主计数×5副计数，共14400组与保留的旧公式核对，接受/拒绝分类保持，含usize极值；旧8M/8192限制没有放宽。
- `paint-core --lib wet_dual_` 10项、`--lib taper` 11项通过（包含交叉筛选的起收笔湿混组合项，不能把二者说成21个互不重叠用例），真实像素/载色/原子回滚等旧行为保持。
- paint-core全目标Clippy `-D warnings`通过；Windows Release、cbindgen生成头一致性及4项C/C++ static/shared ABI通过。无C ABI、state或VBR变化。

只改Rust内核及预算计算，未运行无关Qt整套或跨平台验收；Windows整体设备/手感验收由用户进行。相关本机日志为`artifacts/brush-input-paging-kernel-{tests,wet,taper,clippy,release,abi}.log`，不入库。首轮测试代码的Rust小数字面量缺少整数部分导致编译失败，已修正测试代码后完成上述检查。

下一阶段必须把事件页真正应用于Document，并处理原始滤波一次采用、起收笔活动尾回放预算、单历史/失败取消和准确载色，再接Actor公平调度、完成序列与End/Cancel。不能仅将调度器存在视为用户问题解决。


## <a id="brush-live-pose-validation"></a>实时动态光标验收

2026-10-14，ABI1.38 / BRUSH_POSE=8589934592。新Pose句柄create/bind_prepared/read/clear/destroy；24字节PaintTipPose半径/角度/圆度。每客户端悬停与绘画各一个句柄，跨笔触复用，clear释放捕获资源；就绪后只持有所选不可变预设，释放整目录ticket。读取使用try_result，不等待编译或在GUI读取文件。基础几何与目录签名按参数变化缓存，移动不序列化目录；原生缓存就绪后不复制ID字符串。

Qt实际轮廓使用原生返回值。未知悬停压力保留名义大小，旋转/倾斜通道仍有效；落笔后按压力缩放。方向采用实际输入位移向量，角度计算在Rust。绘画期间保留起笔几何/图片身份与轮廓，后续编辑不改变本笔光标；结束/取消释放并切回当前配置。简化圆按既有偏好使用名义大小。视口只变换显示，失活/离开数位板重置输入，原轮廓缓存及DPI线宽保留。

最小验证通过：

- 核心brush_device共8项，新增pose已知/未知压力、角度/圆度与绘画几何共用、方向与坏向量；原设备像素/图片角落/捕获/历史回归通过。
- FFI brush_pose：准确准备、可重复绑定、库销毁后仍读捕获结果、clear/错flags/陈旧句柄清输出。准备期间Busy分支检查输出清空；未做故意阻塞编译的时延基准，不把此测试称为GUI延迟测量。
- Qt 5项，见本地artifacts/brush-live-pose-ui-tests.txt：真实Qt TabletHover/Press/Move/Release与窗口/item两种递送，角度90°、60°倾斜后的圆度、悬停名义大小/落笔压力变化；绘画中改参数仍保持捕获值，释放后新配置生效；鼠标方向；旧静态程序光标与图片孔洞/旋转/缩放/DPI实际渲染；切换程序笔尖时本笔图片路径保留，取消后恢复；设备设置/真实预览与保存回归。无QML警告。
- Release构建/cbindgen检查、核心/IO/FFI all-target clippy -D warnings、C/C++静态/共享4项ABI smoke通过。新增24字节布局/字段偏移与create-bind-read-clear-destroy实际调用。

未跑完整tools/check.py、真实数位板硬件、跨平台或性能基准；未宣称PS/Procreate手感达到目标。随机/散布/纹理/双笔刷/颜色/平滑/湿混、ABR动态及VBR分组扩展仍继续，完整笔刷系统未完成。


## <a id="brush-tablet-hover-fix-validation"></a>数位笔悬停修复验收

2026-10-15，Windows / Qt 6.8.3 / Release，原生 windows 平台与 software Quick 后端。

- 双色绘制页不再出现两个创建描边预设按钮；保留已有预设、模板构造与真实描边能力。像素、压力边宽、在途捕获、撤销重做、VBR交换/重开回归通过。
- 新增直接数位笔 HoverEnter/Move（无先行鼠标输入）、笔触期间伴随悬停隔离、松笔后继续悬停、窗口原生光标 Blank 与恢复、真正鼠标接管、画布外鼠标移动、窗口离开、隐藏及离开感应范围回归。
- 原 Tablet 窗口/Item 输入、压力大小、倾斜圆度/旋转、主第二轮廓与真实浮动画布笔触历史均通过。

Release构建通过（artifacts/tablet-hover-build.log）；构建中生成头检查通过，无 ABI 或格式变化。

QT_SCALE_FACTOR=1：6个相关测试函数通过，含初始化/清理共8 passed，0 failed（artifacts/tablet-hover-qt-1.txt）。QT_SCALE_FACTOR=2：4个光标测试函数通过，含初始化/清理共6 passed，0 failed（artifacts/tablet-hover-qt-2.txt）。这是环境缩放覆盖，非实际硬件DPR1/2或实体数位板认证。

测试在原生窗口暴露完成后设置已知恢复光标，所有同步光标断言完成后再等待异步历史，避免等待期间真实桌面鼠标正常接管改变预期；鼠标接管本身通过显式真实鼠标设备事件验证。未运行无关全量测试。实体数位板的驱动与硬件悬停仍需实机确认。


## <a id="windows-input-menu-validation"></a>Windows悬停与模式菜单验收

2026-10-16。对应[Windows Ink设计](../../brush/input/brush-windows-ink-hover-design.md)和[菜单路由设计](../../brush/input/tablet-menu-routing-design.md)。Windows11 / Qt6.8.3 / Release / windows平台与software Quick后端。无Rust、ABI、state或VBR变化。

数位笔最后实际输入持有悬停位置，Quick缓存的默认鼠标Hover不能覆盖笔的位置、设备姿态或恢复系统箭头。真实鼠标Move/Press接管；数位笔绘画中的伴随鼠标保持隔离。离开后不被旧Hover重新显示，合并的零延迟任务只重申原生光标且释放时取消，不生成重绘循环。实体驱动未录制，该路径为与用户反馈吻合的代码与受控Qt回归。

模式菜单同时修复鼠标和数位笔：原生与兼容窗口完整登记、置顶、透明模态输入屏障，仍送原窗口的点击按全局坐标交给实际菜单；菜单外点击只关闭。兼容宿主不激活，避免ComboBox失焦立即关闭。测试把菜单移到真实文档上方，将事件故意送原窗口，要求模式真实切换、文档revision/modified/历史及真实像素保持，关闭后下一次独立落笔正常。

最小相关验证：

- Release构建及生成头字节检查通过（artifacts/windows-input-menu-release.log），临时QML输入诊断日志已移除。
- 环境倍率1：7个功能函数、含数据行及初始化清理13 passed、0 failed（artifacts/windows-input-menu-final-1.txt）。包括新帧同步悬停、原生/兼容×鼠标/数位笔四种菜单路由，既有菜单跨原生浮窗置顶及Escape/选择、直接Hover进入/窗口和Item入口、设备动态/在途姿态、可选复合光标。
- 环境倍率2：4个功能函数、含数据行及初始化清理9 passed、0 failed（artifacts/windows-input-menu-final-2.txt）。同样覆盖两个新问题、菜单四种配置及直接进入/鼠标接管/原光标恢复。
- 悬停回归使用实际Quick窗口Enter缓存及后续真实帧，并追加默认鼠标HoverEnter/Move/Leave。原生桌面鼠标移动仅在这一受控等待期间局部隔离；合成测试鼠标及所有Tablet/Quick Hover照常传递。原始光标恢复用应用过滤阶段探针精确断言，随后Qt为新目标解析的正常Cross等形状不强制等于之前的Wait；并独立核对窗口离开、隐藏和离开感应范围都不保留Blank。

环境倍率不等于实体硬件DPR；兼容路径在Qt6.8.3上通过强制禁用Popup.Window来验证，不代表实际Qt6.5或macOS/Linux已验证。未运行无关全量测试。Windows Ink实体数位板/驱动仍需用户实机复测，不能把受控Qt输入称为该硬件认证。完整笔刷系统其余范围保持进行中。
