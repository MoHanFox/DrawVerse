# 笔刷性能验收汇总

本文合并自原 `docs/validations/brush/performance/` 下的 8 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [颜色与基础参数增量发布验收（2026-10-26）](#shared-settings-publication-fix-validation)
- [颜色与参数共同发布链路定位（2026-10-26）](#shared-settings-publication-investigation-validation)
- [主线 A · Brush Parameter Responsiveness 验收](#brush-parameter-responsiveness-validation)
- [Issue #2-B — Color-only State Invalidation](#color-state-invalidation-validation)
- [Brush Interaction Baseline — Issue #2-A](#brush-interaction-baseline-validation)
- [大目录切换与起笔延迟验收](#brush-library-switch-latency-validation)
- [非完全覆盖图片笔尖性能验收](#brush-image-tip-performance-validation)
- [大笔刷密集笔触性能验收](#brush-large-dense-performance-validation)


## <a id="shared-settings-publication-fix-validation"></a>颜色与基础参数增量发布验收（2026-10-26）

设计：[增量发布](../../brush/performance/shared-settings-publication-fix-design.md)。修复前因果与基线：[调查验收](performance.md#shared-settings-publication-investigation-validation)。本轮基于 HEAD eb0a6316268fc7c110bbba8bbaaa3c55d3cac523 的工作区修复；不把相同 HEAD 误当作相同产品二进制。

### 行为与边界

- `BrushLibrary::update` 对 radius/flow/opacity 只补丁有效快照的执行行及当前工具 profile；冷构造仍保留，reset 不改，原先即时 settings/preset/preview 通知与35ms发布保持。
- `restoreSharedSettings` 扩展已验证模型的选择同步，允许颜色与上述三值。其他内容、ID/顺序、schema、reset/目录和隔离模式精确比较；不同工具按接收方 context 投影。部分隔离的无效旧共享字段沿用既有处理，无变化行保持引用。
- 比较全部成功才应用候选，保留预览、接收方工具与单写入者；候选等于来源时共享来源字节与数组编码缓存。外部字节不能启用此分支，PaintCoreClient 仍核对来源快照与发布字节一致。复杂编辑或不等状态继续完整恢复。
- 无 Rust、ABI1.80/state45、VBR 或 QML 行为格式变更。

### 功能验证

Windows Release、软件和 D3D11 各通过以下定向集，无失败、跳过或 QML warning：

- `qt_color_state_tests`：10 passed（含初始化/清理），8条功能行。新增三档隔离×三种发送工具×三种接收工具共27组合，与独立完整恢复的 JSON/目录/后续工具切换值比较；颜色/三参数组合、零整库通知与零持久化反馈、复杂编辑快路径拒绝、外部非法状态原子拒绝。正式隐藏服务与历史采用初始客户端两种启动行均验证跨工具参数、颜色和保存；原立即起笔实际像素/重开、冷热缓存与混合修改也通过。
- `qt_workflow_tests` 六项：sharedSelectionAcrossToolContextsKeepsProfilesAndPreviews、partialToolSwitchIgnoresStaleInactiveSharedParameters、sharedBrushPreferencesRetainEachDocumentsIsolatedToolWithoutFeedback、brushToolIsolationRoundtripNativeSyncAndInvalidStateAreAtomic、fullPreferenceRestoreReusesRowsWithoutSkippingRoleValidation、brushToolIsolationLevelsPreserveParametersAndSharedCatalog。8 passed 含初始化/清理；512项选择/工具投影与预览、严格角色校验保留。
- `qt_ui_tests` 五项：brushParameterEditsKeepRowsAndImmediateStroke、resetBaselineSurvivesNativePreferencesReopenAndCapturedStroke、batchedBrushPreferencesFlushFromActiveDocumentOnCreateAndQuit、activeAndRecentColorsPersistAcrossRestartAndStayOutOfPresets、colorDynamicSettingsUseCapturedForegroundBackgroundAndRoundTrip。7 passed 含初始化/清理。

日志在忽略目录 `artifacts/shared-settings-20261026/regression-{software,d3d11}-optimized/`。开发中旧断言要求目录必须从偏好对象投影一次，而现在可以直接补丁既有目录对象，已更新为接受两种复用并保留字节/独立冷构造等价断言。一次脚本误指定了属于另一个测试目标的函数，未运行功能测试；更正后全部上述定向集通过，不计作通过证据。

### 连续输入与耗时

沿用调查探针与同一489项源配置/资源摘要、round-pressure、部分隔离档1、正式 Main.qml 启动（包含隐藏服务）。Windows窗口1600×1000，DPR1.5，D3D11日志确认 NVIDIA RTX 4060 Laptop GPU；软件日志确认 software。每后端1/2/3可见文档×4输入×2节奏×8移动=192次，两个后端共384次真实窗口合成移动。不是实体数位板/物理鼠标操作。

最终探针 SHA256 `92b6135364bc904c89df68f80802b76e2f3fb138faa0bc135921e78198a53ace`。最终完整报告：`fix-real-normal-optimized`、`fix-real-software-optimized`，均24场景通过、最终模型/所有接收方与实际 INI 一致、input_invalid=false、trace丢弃0。场景内 `preferences.restore.full`、`snapshotObject.rebuild` 和接收方 `presetsChanged` 全部0；创建文档本身不纳入连续场景。

正常单文档、请求50ms间隔慢速移动时的最大 GUI 心跳间隔（ms）：

| 操作 | 修复前 D3D11 | 修复后 D3D11 | 修复后软件 |
|---|---:|---:|---:|
| 色轮 | 296.818 | 22.144 | 24.503 |
| 大小 | 361.289 | 32.696 | 41.370 |
| 流量 | 366.287 | 31.878 | 33.848 |
| 不透明度 | 381.731 | 38.041 | 50.407 |

单文档请求8ms快速移动后的收尾最大心跳，D3D11由272–354ms变为19–29ms，软件22–31ms。最终三文档慢速段最大心跳仍有D3D11 87.915ms、软件64.026ms；共享对象比较/数组编码/原生目录准备仍有开销，不能称所有文档数量都零停顿。单文档 D3D11 广播槽最大从约271–287ms降为12–24ms。嵌套 spans 不相加。

这是每场景8次移动的一轮最大值，不是稳定p95、输入到显示延迟或跨机器承诺。修复前对照仅采用原报告正常单文档，不能把旧采用初始客户端的多文档结果冒充正常启动基线。中间 `fix-real-normal-1` 在末段检测到非计划输入而失败，保留原始证据；`fix-real-normal-final` 是更早实现的完整通过数据，均不作为最终性能数字。

复现（MSVC/Qt构建环境；每次输出新目录）：

```powershell
cmake --build build --target drawverse_runtime qt_color_state_tests qt_workflow_tests qt_ui_tests qt_brush_interaction_baseline -j 2
python tools/measure_shared_settings.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/shared-fix-d3d11 --settings artifacts/user-brush-repro/DrawVerse.ini --documents 3
python tools/measure_shared_settings.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/shared-fix-software --settings artifacts/user-brush-repro/DrawVerse.ini --documents 3 --backend software
python tools/analyze_shared_settings.py artifacts/shared-fix-d3d11/report.json artifacts/shared-fix-d3d11/analysis.json
ctest --test-dir build -R '^abi_' --output-on-failure
```

用户资源/偏好不提交；runner复制仓库已有隔离配置副本，不修改用户设置。未提供配置时可跑默认4项库。

### 交付与检查

Release `drawverse_runtime`、三个Qt功能目标和探针构建通过；Rust Release依赖、生成头一致性和着色器产物检查随应用构建通过，四项 C/C++ 静态/动态 ABI smoke 通过。`git diff --check`、两个Python工具 py_compile 通过。未运行仓库全量 `tools/check.py`，不称全量测试通过。部署工具有已有 translations/catalogs.json 缺失提示；使用 --no-translations 的标准部署仍成功。

标准应用已更新：`build/bin/Release/drawverse.exe`，SHA256 `764675c5fa91520cab5772086a2aa26aa0f05620ddb639428b1be9b54d5546e0`。生成头不变。实体持续输入与首次冷加载不在本轮验收范围。


## <a id="shared-settings-publication-investigation-validation"></a>颜色与参数共同发布链路定位（2026-10-26）

本报告保留修复前调查。后续实现与交付见 [增量发布修复验收](performance.md#shared-settings-publication-fix-validation)。

已复现用户提出的共同路径：颜色、大小、流量、不透明度变化都会触发完整偏好广播；**正常启动即使只有一个可见文档，也会把完整偏好同步给无画布的初始服务客户端**。该客户端是磁盘偏好写入者，仍拥有 BrushLibrary；普通颜色/参数编辑不满足只允许选择差异的快速恢复条件，进入 GUI 线程整库恢复。这是可定位且已测到数百毫秒阻塞的产品路径。

本次只添加默认关闭的计时 spans、opt-in 探针和分析工具；没有改变通知、缓存失效、35ms 定时器、线程调度、产品输入或保存逻辑，没有部署优化后的应用。设计见 [调查协议](../../brush/performance/shared-settings-publication-investigation.md)。

### 调用链与额外开销

1. 色轮 `ColorWheelItem::picked` 或画布 `CanvasItem::updatePicking` → `PaintCoreClient::setBrushColor` → `BrushLibrary::setActiveColors`。大小/流量/不透明度分别进入 `BrushLibrary::update` → `changed` → `queuePersistence`。
2. 两者均重新启动35ms单次定时器，timeout 执行 `persistRequested(snapshot())`。颜色保留有效对象缓存；普通参数调用 queuePersistence 清空完整偏好及执行目录对象缓存，故其 snapshot 在 GUI 重建全库活动行、reset 基线和工具 profiles，再编码。
3. `DocumentManager::track` 对 persistRequested 的槽同步遍历 `m_clients`，调用每个接收方的 `restoreBrushPreferences(state, source)`。`m_clients` 包括 configure 中 track 的初始客户端，不只 documents() 中的可见文档。
4. 正常 Main.qml 的 createInitialDocument=false。首个真实文档由 create 创建新的 PaintCoreClient；初始客户端继续作为应用服务/偏好写入者。一个可见文档实际有两个客户端。
5. `restoreSharedSelection` → `restoreSelectionOnly` 只接纳选中项差异。颜色变化使 colorState 不等；参数变化使 presets/profiles 不等，`expected!=root` 拒绝快路径。随后 restore(bytes) → restoreObject 的完整校验/解码，包括 reset、三个 profiles、预览复用和整库通知。原有预览复用并不免除验证成本。
6. DocumentManager 随后调用写入者 persistBrushPreferences(state)。其 synchronizeBrushCatalog 中，表达式 `state==m_brushLibrary->snapshot()` 再查询刚被完整恢复清空的服务端快照，追加一次 GUI 全库构造/编码。目录未变化的颜色编辑也会付这笔成本。实际磁盘保存另排到 BackendWorker，不把后台耗时直接加到 GUI 上。

因此参数编辑除接收方恢复外，还多出源文档的整库快照构造；颜色编辑虽在源侧保留缓存，却绕不过接收方和写入者的工作。增加可见文档会再增加接收方数量。快速拖动可暂时合并发布，慢速连续移动一旦反复超过35ms，就会在拖动中多次卡住；快速拖动则常在停止后顿一下。

### 实测与启动方式消融

产品基线 HEAD `eb0a6316268fc7c110bbba8bbaaa3c55d3cac523`。本机原生 Windows 可见 Release Main.qml 窗口1600×1000、DPR=1.5，Qt实际初始化 D3D11 / NVIDIA RTX 4060 Laptop GPU，非只根据环境变量判断。使用仓库既有 `artifacts/user-brush-repro` 的489项真实配置/资源副本，选择 round-pressure；工具隔离原值1。配置及78MB资源复制到新实验目录，用户配置不修改。

最终相同二进制 SHA256 `230b5fa1399d25382e4a619953fbf2e14e4b9878725217b064f67dbbb89ad24b`，分别运行：

- `real-normal-3`：正常启动，一个可见文档+初始服务客户端，8场景×8移动=64次，全部改变并验证最终保存及接收方值；3 passed含初始化/清理，零失败/跳过/输入异常/trace溢出。
- `real-adopt-final`：同一二进制与同一源配置，历史基准 createInitialDocument=true，把初始客户端直接当作首个文档，无额外服务接收方；同样64次，全部通过。
- `default-normal-final`：同一二进制、正常启动、默认4项，8场景64次，全部通过。

以下为每段8次移动的**最大 GUI 心跳间隔**，单位ms；8/50ms为请求的事件间等待，阻塞后实际节奏变慢。不是输入到显示时延，不是跨机器性能承诺。

| 操作 | 正常单文档，489项：快速拖动 / 收尾 | 正常单文档，489项：慢速拖动 | 采用初始客户端的单文档对照，489项：慢速拖动 | 默认4项正常单文档：慢速拖动 |
|---|---:|---:|---:|---:|
| 色轮 | 14.583 / 272.278 | 296.818 | 15.818 | 19.955 |
| 大小 | 14.565 / 348.452 | 361.289 | 96.663 | 13.163 |
| 流量 | 15.072 / 340.673 | 366.287 | 116.277 | 12.282 |
| 不透明度 | 14.032 / 353.710 | 381.731 | 101.461 | 12.178 |

正常单文档慢速段，颜色发布8次、服务端目录重建8次；大小5/5、流量6/6、不透明度7/7。快速段各合并一次发布与一次服务端重建。颜色原始HSV结果按既有HexArgb的8位精度核对接收方；四项实际INI与最终模型一致。

正常启动489项慢速段分层最大方法耗时：

| 操作 | 广播槽（包含恢复与调用写入者） | 接收方restoreBrushPreferences | 写入者synchronizeBrushCatalog | snapshotObject单次重建最大 |
|---|---:|---:|---:|---:|
| 色轮 | 287.333 | 210.165 | 86.626 | 75.738 |
| 大小 | 271.299 | 184.540 | 90.587 | 72.461 |
| 流量 | 270.879 | 175.687 | 95.631 | 80.338 |
| 不透明度 | 285.481 | 194.840 | 98.451 | 78.391 |

这些为嵌套span或不同次调用的最大值，**不可相加**。正常参数段每次发布出现两个 snapshotObject 重建（源文档+写入者），颜色段每次一个（写入者）。色轮 paint 最大约2.9–3.0ms、三角色图重建约2.1ms；输入派发最大约1.2–1.3ms（色轮）、4.6–4.8ms（三参数），无法解释数百毫秒的GUI阻塞。上述整库工作直接发生在GUI线程并与长心跳对应，后台保存不是这段阻塞的归属。

较早 `real-2` 使用采用初始客户端的1/2/3可见文档矩阵，24场景192移动全部通过。489项慢速色轮广播最大0.001/288.875/545.736ms；最大GUI间隔14.597/295.962/553.044ms。它说明恢复成本随接收方数量增长，但单文档栏不代表正常启动。`default-1` 同样24场景通过，4项的对应广播最大仅0.001/1.088/2.066ms。

### 测量边界与保留的失败

- 初版 `real-1` 在心跳计时内轮询INI，QSettings读取可与后台写入相互等待，因此其心跳不用于结论；另因HSV内部精度与HexArgb恢复精度不同触发颜色相等断言失败。最终改为计时区间结束后才读INI，颜色按原持久化通道精度比较。没有改产品行为或保存精度。
- `real-normal-1`、`real-normal-2` 检测到非计划窗口输入并失败退出，完整日志/报告保留，不计完整通过。第二次报告保留一条非计划MouseMove。最终 `real-normal-3` 无非计划输入，通过同一断言。
- 快速与慢速仅各8次，最终成对启动方式对照各一个进程；不声称p95稳定分布或通用提升倍数。配置是仓库保存副本，不能证明与用户此刻运行的全部偏好逐字节相同；未测实体手绘板或物理显示时延。
- 原有A/B/参数基准默认采用初始客户端，且多为合成小库，不能用它们的单文档结果否定这里正常启动的隐藏接收方。旧报告保留，本次没有重标历史数据。

### 复现与下一步

在已有MSVC/Qt开发环境中构建同一个opt-in目标（本次Rust Release、生成头检查、Qt编译/链接均通过）：

```powershell
cmake --build build --target qt_brush_interaction_baseline -j 2
python tools/measure_shared_settings.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/shared-settings-new-normal --settings artifacts/user-brush-repro/DrawVerse.ini --documents 1
python tools/measure_shared_settings.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/shared-settings-new-adopt --settings artifacts/user-brush-repro/DrawVerse.ini --documents 1 --adopt-initial
python tools/measure_shared_settings.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/shared-settings-new-default --documents 1
python tools/analyze_shared_settings.py artifacts/shared-settings-new-normal/report.json artifacts/shared-settings-new-normal/analysis.json
```

输出目录必须不存在；runner记录HEAD、二进制及工具摘要、源配置摘要。最终证据在忽略目录 `artifacts/shared-settings-20261026/`，每次含report/test/qt日志、隔离INI与资源；最终三次另含invocation.json及analysis.json。Python编译检查和git diff --check通过；未跑全量check，没有功能优化或新应用交付。

修复应先收窄已验证模型之间的颜色/单预设参数同步，避免为这些差异完整恢复全库；同时消除参数编辑的全库偏好对象重建和服务写入者重复构造。服务客户端承担持久化职责，不能直接删除或跳过最终保存。保持立即起笔捕获最终参数、工具隔离、原子无效输入拒绝与外部完整恢复；增加正常欢迎页启动的回归入口。延长防抖仅改变卡顿时机，不能消除已定位的同步工作。


## <a id="brush-parameter-responsiveness-validation"></a>主线 A · Brush Parameter Responsiveness 验收

2026-10-24。实际产品基线为 C3 PR #10 的 merge commit
`a7fb6773cce94769a07bc7a1a6bf274bc7088ca3`；分支
`perf/issue-2-brush-parameter-responsiveness`。本轮只对应 Issue⑤。

### 修改前证据与范围

默认4/固定256预设规则复用 A：反复选择 round-pressure，再用合法 saveCopy 创建
issue2a-NNN 名称，恰好256项，最后选择 round-pressure。真实 Main.qml、1280×800、
512×384画布、实际 D3D11 AMD 1002:1638、DPR1、DPI96，不使用实体手绘板。
控件的窗口事件逐个登记实际对象，发现非计划输入/窗口失活则停止，不吞真实输入。

小样本 `pilot-256-v2`：大小、流量、不透明度各同值/离散/连续3次，共27次输入，
各独立目标与实际保存终值一致；另 pressureOpacity 真实开关一次改变成功。
三类离散同步约1–2ms；每次偏好对象构造约3.5–3.6ms后，目录又构造同样256行
约1.6ms。光标刷新约0.03–0.06ms。异步准备仍发生，不能跳过。
这些少量样本不用于稳定p95或真实资源结论。

首次默认库试跑 `pilot-default` 保留失败：流量轨迹恰落 .605 的 .01 量化中点，
oracle 的浮点舍入方向与控件位置运算不同。测试修订为内部位置略高于中点
（+0.00001），起点.38/终点.83保持，仍独立计算期望；不改产品或阈值。
同时使测试 teardown 的 Hide 不被误标为运行期间干扰，并避免失败后补发未执行终点。
这不解释任何历史学生问题。

新增精确参考测试在未优化代码中失败：
`catalogReusesCurrentPreferenceRowsWithoutChangingState` 观测到额外
`catalogSnapshot.presetRows=1`，期望0；完整目录像素无关，比较完整JSON和原冷路径。
原始证据 `artifacts/issue-2-brush-parameters/duplicate-before.txt`。
这证明重复构造，不证明学生卡顿的全部根因。

设计与独立参考边界见 [设计](../../brush/performance/brush-parameter-responsiveness-design.md)。
后续测量与最终验收在本记录追加，历史数据保持。

### 最终版本与实现（2026-10-24）

- C3 已正常合并 [PR #10](https://github.com/MoHanFox/DrawVerse/pull/10)，准确 head
  `dc5138b5e895bbd48b49c17d88e01076a6747694`，merge/base 为上述 a7fb677；
  构建前提和OFF回退已进入常规说明，Issue原进度评论仅③补充本轮边界，Issue保持开放。
- 共用窗口探针/runner/初版分析器：`0859a85ea6b5c294b1103f5b9969d0033a4a62ad`。
  before独立工作树 `E:/Git/DrawVerse-parameters-before`，自己的build和core/target，
  HEAD0859a85，无未提交修改；产品是a7fb677加相同默认关闭诊断。
  after仅增加 `38f8df2522e570ce92ef0afbf84b58e820474a29` 的11行产品修改。
- 正式12进程中，runner/Qt探针/InteractionTrace/参数辅助头摘要全部相同，
  见 `identities-threaded.json`。before/after探针EXE分别为
  `32da618f41ba0561f21a97d8b8d61f55b312116a650835b7787f9dfc4a9c3d59` /
  `05b76bc1550efaf8d14ebf9ffd98b1181deab05fb84d50d7e50bc549daa73c25`。
  CMake/Ninja Release、Qt6.8.3/MSVC x64，原Rust与SDK复用。实际原生可见Main.qml，
  D3D11 AMD Radeon Graphics 1002:1638、DPR1/DPI96、1280×800、
  512×384画布、zoom1，各invocation和Qt初始化日志保留。
- 离线分析收尾 `8b3147026fb70382bae01bd8c6b1a624caf81984` 按实际input.dispatch
  线程区分GUI与并行后台对象构造，对双方相同原始记录重新离线分析，不重测输入。
  保留初版all-thread字段/目录，当前表格使用GUI字段。after-256-1同值段曾重叠一个
  worker线程4行冷目录构造，operation=-1；不能把它归给同值操作或混入GUI热点。
- 最终探针 `7285590c784b4cd3878ef6da0188b1e2525b92ee` 仅修失败记账：
  未尝试的收尾不标成超时，已超时输入不再被收尾重复计数。成功路径和产品未变。
  单独重建后3场景×3次诊断关闭冒烟通过，见final-tool-smoke；不将此新工具身份
  改写进上述正式数据或重新声称测了性能分布。

**唯一产品修改**是从本对象仍有效的偏好对象复用活动预设行及其版本/组织。
目录对象仍生成并编码，不把“catalogSnapshot调用”当作“全库行重建”。
`queuePersistence`、35ms、防抖到期、参数通知、目录失效/准备、保存与广播均未改。
冷缓存仍用旧循环。该对象的全部赋值入口已经核对：

|入口|保持正确性的边界|
|---|---|
|snapshotObject|活动presetRow与原目录同一实现、同一版本计算；reset/其他工具版本分开|
|queuePersistence / restoreObject|参数、结构或整体恢复清除对象，不能复用旧行|
|restoreSelectionOnly|只接受与自己已验证对象精确一致的状态，当前选择单独更新|
|prepare/applyPreparedPreferences|候选先完整恢复/验证并生成快照与目录，原子采用同一组对象|
|BrushToolIsolation::setToolContext|原有活动行/版本投影或清空路径保留，不借用其他工具参数|
|setActiveColors|只修colorState，活动目录行未变；此前参数脏状态不会被颜色覆盖|

没有新增缓存框架、ABI、版本、依赖或锁文件变更。没有更改绘画算法、回执、
预热、画质、线程或图层缓存资格。

#### 同条件正式对照

各库按 before1→after1→before2→after2→before3→after3 交替。每行51次；首次n=1单列，正常段n=50，单位ms。实际变化分别为同值0、离散51、连续50；每行51/51完成，失败/超时0，终值均正确。

|库/进程|场景|首次同步|后50次同步p50/p95/max|
|---|---|---:|---|
|before-4-1|radius-same|0.605|0.518/0.677/0.689|
|before-4-1|radius-discrete|1.855|2.110/2.720/4.838|
|before-4-1|radius-drag|0.469|1.530/2.126/4.346|
|after-4-1|radius-same|0.730|0.507/0.650/0.697|
|after-4-1|radius-discrete|1.739|2.095/2.596/5.941|
|after-4-1|radius-drag|0.443|1.503/1.824/4.253|
|before-4-2|radius-same|0.687|0.541/0.693/0.717|
|before-4-2|radius-discrete|1.788|2.111/2.781/6.456|
|before-4-2|radius-drag|0.462|1.515/1.725/4.837|
|after-4-2|radius-same|0.640|0.623/0.777/0.852|
|after-4-2|radius-discrete|1.749|2.060/2.652/4.852|
|after-4-2|radius-drag|0.540|1.558/2.144/4.574|
|before-4-3|radius-same|0.693|0.528/0.686/0.720|
|before-4-3|radius-discrete|1.659|2.121/2.881/4.880|
|before-4-3|radius-drag|0.481|1.439/1.750/4.536|
|after-4-3|radius-same|0.594|0.577/0.750/0.780|
|after-4-3|radius-discrete|1.723|2.089/3.101/4.625|
|after-4-3|radius-drag|0.432|1.446/1.752/4.241|
|before-256-1|radius-same|0.585|0.534/0.687/0.735|
|before-256-1|radius-discrete|1.729|1.976/2.471/4.523|
|before-256-1|radius-drag|0.466|1.481/1.713/4.084|
|after-256-1|radius-same|0.585|0.518/0.648/0.697|
|after-256-1|radius-discrete|1.914|1.970/2.725/5.254|
|after-256-1|radius-drag|0.468|1.492/1.760/4.338|
|before-256-2|radius-same|0.666|0.572/0.709/0.897|
|before-256-2|radius-discrete|1.766|1.971/2.346/5.716|
|before-256-2|radius-drag|0.485|1.486/1.825/4.425|
|after-256-2|radius-same|0.602|0.562/0.654/0.754|
|after-256-2|radius-discrete|1.736|1.940/2.655/4.304|
|after-256-2|radius-drag|0.443|1.468/1.659/4.040|
|before-256-3|radius-same|0.689|0.573/0.764/0.779|
|before-256-3|radius-discrete|1.940|1.979/2.591/4.717|
|before-256-3|radius-drag|0.470|1.494/1.762/4.771|
|after-256-3|radius-same|0.584|0.578/0.736/0.758|
|after-256-3|radius-discrete|1.793|1.951/2.155/4.781|
|after-256-3|radius-drag|0.451|1.446/1.700/4.338|

离散后的GUI工作（ms）。下列span嵌套，**不能相加**；目录对象仍构造/编码，减少的是其内部全库预设行构造。准备是准确票据请求→worker完成观察，不是纯Rust执行或显示延迟。每行51个请求全部匹配。

|库/进程|偏好对象重建p50/p95/max|目录对象p50/p95/max|额外序列化行/复用行|目录准备观察p50/p95/max|
|---|---|---|---:|---|
|before-4-1|0.143/0.159/0.180|0.051/0.058/0.077|204/0|0.464/0.711/1.391|
|after-4-1|0.141/0.163/0.174|0.015/0.017/0.029|0/204|0.468/0.682/1.149|
|before-4-2|0.142/0.151/0.171|0.052/0.059/0.062|204/0|0.480/0.675/1.388|
|after-4-2|0.141/0.163/0.183|0.015/0.016/0.021|0/204|0.477/0.642/0.720|
|before-4-3|0.141/0.167/0.177|0.051/0.058/0.062|204/0|0.475/0.650/2.248|
|after-4-3|0.138/0.149/0.166|0.015/0.017/0.018|0/204|0.498/0.656/0.764|
|before-256-1|3.609/3.738/3.779|1.736/1.837/2.011|13056/0|13.106/21.489/21.607|
|after-256-1|3.625/3.768/4.087|0.065/0.082/0.096|0/13056|15.298/22.388/35.133|
|before-256-2|3.567/3.756/4.167|1.714/2.245/3.719|13056/0|15.188/21.498/22.260|
|after-256-2|3.574/3.745/3.817|0.063/0.078/0.089|0/13056|13.877/20.902/21.875|
|before-256-3|3.539/3.734/5.334|1.736/1.825/2.490|13056/0|16.343/22.179/22.881|
|after-256-3|3.593/3.807/3.837|0.066/0.082/0.088|0/13056|14.576/22.325/22.988|

实际节奏和收尾观察（ms）。连续段是GUI事件循环驱动，目标8ms；离散段允许保存结束，实际间隔包含测试等待。同值目标8ms，全部原始节奏仍保留。收尾观察包含既有80ms信号安静判定和INI读取，**不当作产品完成/显示延迟**。

|库/进程|离散间隔p50/p95/max|连续间隔p50/p95/max|离散心跳p50/p95/max|连续心跳p50/p95/max|Release同步|拖动收尾观察|
|---|---|---|---|---|---:|---:|
|before-4-1|132.402/144.162/144.327|10.006/10.800/12.973|10.989/11.669/13.995|10.057/11.029/12.848|0.394|117.525|
|after-4-1|132.242/142.941/144.889|10.014/10.525/14.005|10.996/12.880/13.996|10.135/11.130/12.858|0.458|119.602|
|before-4-2|132.703/143.821/144.291|10.002/10.746/14.007|10.993/12.832/13.984|10.091/11.017/13.281|0.440|129.673|
|after-4-2|133.154/143.332/144.437|10.007/11.102/14.024|10.994/12.492/13.985|10.241/11.165/13.206|0.528|118.949|
|before-4-3|133.656/143.203/143.724|10.007/10.509/13.547|10.995/12.153/13.798|10.098/11.007/13.156|0.431|128.899|
|after-4-3|132.393/144.087/144.473|10.010/10.657/14.006|10.990/12.523/13.329|10.117/11.004/12.963|0.466|117.124|
|before-256-1|140.226/150.347/151.873|10.007/10.625/12.845|10.995/17.999/22.008|10.069/11.017/19.028|0.463|139.117|
|after-256-1|138.668/149.678/151.307|10.006/10.707/14.018|10.990/16.023/18.003|10.102/11.028/18.030|0.425|139.514|
|before-256-2|140.620/153.373/154.173|10.007/10.571/14.008|10.989/17.922/22.023|10.070/11.133/19.030|0.388|127.898|
|after-256-2|138.963/149.701/150.222|10.013/10.461/13.857|10.994/16.015/17.970|10.182/11.142/18.012|0.466|139.273|
|before-256-3|140.226/151.109/153.074|10.003/10.345/13.025|10.991/17.973/21.021|10.069/11.002/20.005|0.477|129.839|
|after-256-3|139.031/150.826/152.095|10.007/10.733/13.630|10.993/16.117/17.282|10.143/11.095/17.965|0.452|127.768|

#### 计数、连续终值与解释

正式12进程共1,836次逻辑操作，实际变更1,212次，全部完成；窗口层登记3,180条
具体计划事件（包含计时外控件定位），无非计划输入/失活、产品错误、失败、超时、
崩溃或记录溢出。原始Press/Move/Release均保留，不把一次点击等同于单条窗口事件。

每进程同值段0次settingsChanged/brushChanged/persistRequested，GUI无新目录准备；
离散段51次变更，各51次通知/保存及51个匹配准备票据。连续段首点是已保存的.38，
后50点改变大小，各50次settingsChanged/brushChanged，停止后一次保存及一次准备；
两侧计数相同。大小此前保存3.5→起点13.5→独立目标308.5，model/QML control/INI均
达到308.5；未只检查两个getter相等。事件节奏实测约10ms中位数，不能称恒定125Hz。

256库每轮离散目录额外构造51×256=13,056行→0，复用13,056行；GUI目录对象p95
1.824–2.245→0.078–0.082ms。偏好对象仍每次完整重建，约3.5–3.8ms中位数。
同步输入约2ms，没有一致改善；连续末尾的总观察段和Release同步也没有一致改善。
准备、保存仍发生，没有将其跳过或拖到起笔才处理。心跳p95在256离散段约18→16ms，
但包含测试观察和INI轮询，不能写成输入到显示延迟改善或学生体验已经修复。
完整后台保存span与准确准备票据见analysis-threaded，不与GUI嵌套区间相加。

#### 有限对照与正确性

- 256库诊断关闭before/after各1进程、每场景51次，全部完成。离散同步p50/p95/max
  为1.949/2.263/5.614→1.968/2.637/4.759ms；连续为
  1.580/2.022/4.497→1.450/1.726/4.261ms；离散心跳p95
  17.991→16.010ms。关闭组trace为空，仍有共同的输入/状态/保存观察开销，
  不声称零扰动，也不据单对断言纯诊断开销。
- 修复后controls-after-256再次执行流量/不透明度同值、离散和连续各3次，
  加大小共27次全部完成，pressureOpacity真实开关1次改变成功。
  连续终值各.83，独立oracle、模型、控件与实际INI一致；与pilot-256-v2的
  相同控件路径前后相符。这是有限功能对照，不构成三对参数性能矩阵，
  不外推所有压感开关或实体压力输入。
- `qt_color_state_tests` 4个功能函数通过：新增目录复用/冷精确参考（3种隔离×7状态，
  21次完整JSON/字节对照，冷路径构造断言、真实复用断言）、mixedDirtyStatesRoundTrip、
  beforeDebouncePixelsSaveAndReopen、documentBroadcastRetainsIsolatedToolsAndSingleWriter。
  原循环在新增“额外构造应为0”断言失败；修复后相同条件通过，不将优化特征断言
  的失败称作原产品像素错误。
- `qt_ui_tests` 3个功能函数通过：brushParameterEditsKeepRowsAndImmediateStroke
  （防抖前下一笔实际alpha=.125与行/预览保持）、resetBaselineSurvivesNativePreferencesReopenAndCapturedStroke
  （真实像素验证在途笔触保留已捕获大小、下一笔采用重置大小、保存重开）、
  batchedBrushPreferencesFlushFromActiveDocumentOnCreateAndQuit（创建文档/退出时最后参数保存）。
- `qt_workflow_tests` 3个功能函数通过：sharedBrushPreferencesRetainEachDocumentsIsolatedToolWithoutFeedback、
  brushToolIsolationRoundtripNativeSyncAndInvalidStateAreAtomic、
  partialToolSwitchIgnoresStaleInactiveSharedParameters。保留不同文档工具上下文、
  原子无效输入拒绝及不同工具参数恢复。总计**10个功能函数**，不计init/cleanup；
  本轮没有新增取消/准备策略，旧准备结果的票据检查保持原实现。正式连续变化后
  保存/广播没有恢复旧终值；没有声称人为控制过全部异步乱序。
- Python runner准入2项、线程/票据分析2项通过；增量Release构建与严格生成头检查通过。
  不跑全量check、不重跑A/B/C矩阵，不涉及实体手绘板验证。

#### 命令、证据与运行包

先沿用现有Developer Shell、Ninja与Qt进程环境；双方各自构建，无共享Rust产物：

```powershell
cmake --build build --config Release --target qt_brush_interaction_baseline qt_color_state_tests -j2
# below: use the same 0859a85 probe/runner on both products; one fresh directory per process
python tools/measure_brush_interaction.py <exe> <fresh-directory> --parameters --trace --count 51 --repeats 1 --presets 256 --product-revision <product-sha> --tool-revision 0859a85ea6b5c294b1103f5b9969d0033a4a62ad
# omit --presets for default4, omit --trace for the limited off comparison
python tools/measure_brush_interaction.py <exe> <fresh-control-directory> --parameters --parameter-controls --trace --count 3 --repeats 1
python tools/analyze_brush_parameters.py artifacts/issue-2-brush-parameters <fresh-analysis-directory>
python tools/test_measure_brush_interaction.py
python tools/test_analyze_brush_parameters.py
```

原始证据根 `artifacts/issue-2-brush-parameters/`：before/after-4-{1,2,3}、
before/after-256-{1,2,3}、off-before/after-256、pilot-default（失败保留）、
pilot-256-v2、controls-after-256、final-tool-smoke。每进程保留invocation/摘要、
raw、test.txt/qt.log与隔离配置。分析有analysis-main、analysis-final、analysis-threaded
三份独立目录；末者为当前线程口径，旧数据没有被覆盖。全部表格/身份仍可独立审阅，
不只依赖本机日志。像素与保存恢复专项在独立正确性运行，不混入输入同步计时。

完整Release在 `artifacts/issue-2-brush-parameters/release-38f8df2/`：
包含Qt DLL/QML/plugins、LICENSE、BUILD.txt、SHA256.json和start-isolated.ps1，
约79MB/1,346文件（含清单），保留原包。应用EXE SHA256：
`407e6eac4362b66178b689aa79e1dcd436c6e253cde834323b246b9bb9a49cfe`。
先增量drawverse_runtime，再复用相同C3 SDK部署依赖，只替换新应用；launcher按次创建
隔离profile和QML/pipeline cache，不覆盖原用户配置。运行用户仍无需fxc。

移除SDK PATH后，Python显式等待正式EXE的隔离--preview入口，绘制/输出PNG/退出0，
见package-smoke-waited-v2/process.json。早先PowerShell GUI启动没有可靠等待退出，
仅作启动记录；另一Python脚本首次在启动进程前因环境键大小写出错，空目录保留，
不计为产品失败或成功。未把包冒烟写成新增性能样本。

#### 结论与未覆盖

**已确认**：当前GUI目录重复构造可以由自己的有效偏好表示替代；完整目录、像素、
保存/恢复和工具隔离专项通过。必要准备与保存没有减少，未新增尾部终值恢复。
**测量支持**：256库的这段GUI目录工作明显减少；同步输入、连续拖动及整体收尾
没有一致改善。剩余完整偏好对象构造仍是本机可见GUI成本，本轮不继续实施第二项优化。
**未证明**：学生实际卡顿的因果链、真实图像资源/复杂笔刷、多文档数量增长下的耗时、
实体设备和物理显示延迟。仅pressureOpacity开关有限对照，不等同于所有压感设置验收。
历史A/C调查的未归因异常保持原记录，本轮不重新调查或声称修复。

产品只有一项局部优化，可提交Fork审查；不创建/合并调参PR，不关闭Issue或继续扩大性能工程。


## <a id="color-state-invalidation-validation"></a>Issue #2-B — Color-only State Invalidation

### 版本、边界与状态依赖

A 的 [PR #3](https://github.com/MoHanFox/DrawVerse/pull/3) 已正常 merge commit 合并，执行后重新 fetch 确认 upstream/develop=`ead85b36eb76df345427407abaad99165d24622b`。B 分支 `fix/issue-2b-color-state-invalidation` 从该提交创建；没有继续在 A 分支添加产品修改，也没有修改 master/pre-master 或关闭 [Issue #2](https://github.com/MoHanFox/DrawVerse/issues/2)。

- 修复前产品：上述 A merge；叠加双方共用测量探针提交 `91322cea0065732bee83be00f29fa3c3849b06f4`，before 二进制编译 revision 为该探针提交。
- 修复后产品/测量二进制：`f83a2de0a53563ca01571be2db1e578fdcfe312d`。产品差异仅 `BrushLibrary::setActiveColors` 的失效边界，另含专项测试和统一离线分析器。后续测试/文档收尾不改变该产品代码或测量二进制。
- 两侧 runner、Qt harness、记录器文件 SHA256 完全一致；每个 invocation 记录同一个 tool revision=`91322ce…`、实际 product revision、Git HEAD 和二进制摘要。14 次启动时源码树差异摘要均为空，旧报告没有作为本轮 before 数据。
- before exe SHA256：`f30539d520f5a41c307666c805aeeaeb89acdd1f7f6d6cc7ca84347ef515eafa`；after：`4eb55abf39a4274d3de97518de922576127040ab14171d3da14a708e0b4662b5`。

颜色存于 BrushLibrary 的全局 foreground/background 及偏好顶层 `colorState`；完整偏好另含预设、resetState、工具隔离 profiles、cursor/recentColors。执行目录只含 version/selected/presets/organization；工具 profiles 不含活动颜色。参数、目录结构、工具切换等仍通过既有路径使缓存失效。修复仅对**已有有效对象缓存**局部更新 colorState，清除编码偏好，保留执行目录；缓存为空时保持为空，让下一次 snapshot 正常全量重建。没有用“最近是颜色修改”替代已有脏状态。

`activeColorsChanged` 的顺序、35ms timer、完整 persistRequested、PaintCoreClient 校验/目录比较/后台保存均保留。客户端同步取得活动颜色，普通笔触起笔捕获新色；DocumentManager 仍在提交时广播完整偏好、保持各文档工具上下文且只有一个磁盘写入者。接收端不满足既有快速校验时仍完整恢复，未优化跨文档恢复。湿混等既有载色策略没有改成“所有工具立即使用新色”。详见对应 [设计](../../brush/performance/color-state-invalidation-design.md)。

### 同条件方法与命令

2026-10-23，本机 Windows 10 19045 / Ryzen 7 5800H，复用 Qt 6.8.3 MSVC2022 x64、MSVC 19.43.34809、SDK 10.0.22621.0、Rust 1.99.1、CMake 4.4.4、Ninja 1.12.1、Python 3.10.8。Release、Windows 可见窗口1280×800，画布512×384，zoom=1，逻辑DPI=96、DPR=1，面板/当前 round-pressure 与原 A 工具一致。所有进程均在实际初始化日志选择 AMD Radeon(TM) Graphics / vendor1002 / device1638 / flags0、Prefer software device=0，运行接口为 D3D11；没有仅依据环境变量断言，也没有软件全矩阵。

before 独立工作树 `E:/Git/DrawVerse-issue2b-before`，after 复用 Fork 英文入口。各自独立 build 和 core/target，Qt SDK/下载缓存共用，两个目录保留供审阅，未覆盖二进制或清理旧数据。未升级/安装工具。

只测 A0/A1/A2，首次1次和后续50次分离。A0请求16ms间隔；A1/A2为匹配的125ms离散节奏（实际间隔见表），真实 CanvasItem/QML 窗口合成鼠标吸色；生成红蓝色块和绘制/撤销/重做冒烟在计时外。默认4预设；256档通过 saveCopy 从 round-pressure 生成252个副本，固定名字 issue2a-004…255，每次选回原预设，UUID由合法接口生成，规模/参数规则固定而非逐字节相同库。它不代表学生真实资源。

每档3组 before/after，顺序为 before-1/after-1、after-2/before-2、before-3/after-3；最后 after-256-off、before-256-off 各1次无诊断对照。每次独立进程/隔离 INI、workspace、TEMP/TMP 和 QML 缓存；图形磁盘缓存关闭。raw 保留所有样本和失败字段，最终实际 INI 颜色核对独立在计时/trace 结束后完成。最终均为前景红、背景白。

复现时先激活既有 MSVC、CMake、Ninja 进程环境；使用新的英文路径和不存在的输出目录，Qt DLL 路径加入进程 PATH：

```powershell
$tool='91322cea0065732bee83be00f29fa3c3849b06f4'
$productBefore='ead85b36eb76df345427407abaad99165d24622b'
$productAfter='f83a2de0a53563ca01571be2db1e578fdcfe312d'
$qt=(Resolve-Path .tools/qt/6.8.3/msvc2022_64).Path
$env:PATH="$qt/bin;"+$env:PATH
git worktree add --detach ../issue2b-before-new $tool
git worktree add --detach ../issue2b-after-new $productAfter
foreach($side in 'before','after') {
  cmake -S "../issue2b-$side-new" -B "../issue2b-$side-new/build" -G Ninja -DDRAWVERSE_BUILD_UI=ON -DCMAKE_BUILD_TYPE=Release "-DCMAKE_PREFIX_PATH=$qt"
  cmake --build "../issue2b-$side-new/build" --target qt_brush_interaction_baseline -j 2
}
# 对 presets=0、256 和 repeat=1..3，按上述顺序交替调用；以下是一次 before 示例
python ../issue2b-before-new/tools/measure_brush_interaction.py ../issue2b-before-new/build/bin/Release/qt_brush_interaction_baseline.exe artifacts/issue-2b/new-pairs/before-4-1 --a2-only --trace --presets 0 --count 51 --repeats 1 --product-revision $productBefore --tool-revision $tool
# after 同样参数，换 executable/output/product-revision；256关闭对照各去掉 --trace
python tools/analyze_color_interaction.py artifacts/issue-2b/new-pairs
```

本轮逐次启动脚本和顺序为 `artifacts/issue-2b/run-paired.ps1`、`paired/run-order.json`；未提交本机绝对路径脚本。离线分析器对双方同一套原始字段计算，queue_us 使用 point.value 而非零长度 point span。内部 span 用单调时钟，GUI 与后台线程分别记录，operation 捕获关联保存请求；不相加嵌套/并行耗时。心跳是事件循环代理，收尾为观察时间，均不代表输入/显示延迟。

### 每次运行摘要

14进程×3场景×51=2,142次尝试；全部完成，失败/超时/trace溢出0。诊断关闭组 trace 为空，所有运行最终颜色实际保存一致。以下耗时均毫秒；内部事件统计含首次，共51条，输入统计单独列首次与后50条。

| 版本/库/重复 | A1首次 ms | A1后50次 p50/p95/max ms | A2首次 ms | A2后50次 p50/p95/max ms |
|---|---:|---|---:|---|
| before-4-1 | 3.965 | 0.615/0.741/0.860 | 1.531 | 1.557/1.970/4.445 |
| after-4-1 | 4.970 | 0.612/0.816/0.997 | 1.585 | 1.541/1.859/3.935 |
| before-4-2 | 5.016 | 0.619/0.787/0.791 | 1.799 | 1.536/1.859/3.972 |
| after-4-2 | 4.896 | 0.620/0.712/0.851 | 1.595 | 1.543/1.833/3.954 |
| before-4-3 | 5.260 | 0.624/0.789/0.818 | 1.707 | 1.561/1.855/4.074 |
| after-4-3 | 3.132 | 0.617/0.795/0.818 | 1.437 | 1.558/1.998/4.253 |
| before-256-1 | 4.803 | 0.610/0.711/0.768 | 1.563 | 1.714/2.198/4.232 |
| after-256-1 | 5.068 | 0.625/0.818/0.869 | 1.628 | 1.611/1.952/4.585 |
| before-256-2 | 4.979 | 0.612/0.774/0.846 | 1.719 | 1.746/2.039/4.400 |
| after-256-2 | 4.950 | 0.621/0.803/0.960 | 1.503 | 1.546/1.851/3.802 |
| before-256-3 | 4.795 | 0.618/0.865/0.871 | 1.600 | 1.774/2.280/4.481 |
| after-256-3 | 4.899 | 0.622/0.812/0.880 | 1.663 | 1.587/2.027/4.710 |
| before-256-off | 4.895 | 0.622/0.804/0.839 | 1.852 | 1.776/2.287/4.340 |
| after-256-off | 5.279 | 0.623/0.790/0.939 | 1.808 | 1.547/1.962/4.411 |

每个输入场景尝试/完成均51/51，A1实际变更0，A2实际变更51；每行首次n=1，不计算首次p95。

| 运行 | snapshotObject调用/重建/复用 | 对象重建或复用 p50/p95/max ms | 目录同步 p50/p95/max ms | 目录重建/复用 | 新准备票据 | 后台保存 p50/p95/max ms |
|---|---|---|---|---|---:|---|
| before-4-1 | 51/51/0 | 0.141/0.164/0.178 | 0.054/0.068/0.070 | 51/0 | 0 | 3.101/3.419/3.601 |
| after-4-1 | 51/0/51 | 0.023/0.038/0.050 | 0.002/0.003/0.019 | 0/51 | 0 | 3.163/3.403/3.744 |
| before-4-2 | 51/51/0 | 0.141/0.168/0.179 | 0.052/0.062/0.066 | 51/0 | 0 | 3.180/3.482/3.644 |
| after-4-2 | 51/0/51 | 0.022/0.039/0.042 | 0.002/0.003/0.004 | 0/51 | 0 | 3.155/3.469/3.581 |
| before-4-3 | 51/51/0 | 0.137/0.169/0.186 | 0.052/0.061/0.063 | 51/0 | 0 | 3.201/3.409/3.516 |
| after-4-3 | 51/0/51 | 0.022/0.035/0.041 | 0.002/0.003/0.005 | 0/51 | 0 | 3.108/3.489/3.537 |
| before-256-1 | 51/51/0 | 3.576/3.726/3.982 | 1.690/1.758/1.794 | 51/0 | 0 | 7.553/8.060/8.296 |
| after-256-1 | 51/0/51 | 0.024/0.031/0.040 | 0.010/0.015/0.033 | 0/51 | 0 | 7.550/7.995/8.978 |
| before-256-2 | 51/51/0 | 3.489/3.643/4.112 | 1.658/1.730/1.757 | 51/0 | 0 | 7.612/8.402/9.341 |
| after-256-2 | 51/0/51 | 0.024/0.037/0.058 | 0.010/0.020/0.021 | 0/51 | 0 | 7.655/8.127/8.463 |
| before-256-3 | 51/51/0 | 3.515/3.678/4.056 | 1.645/1.696/2.023 | 51/0 | 0 | 7.605/8.003/8.047 |
| after-256-3 | 51/0/51 | 0.023/0.036/0.037 | 0.009/0.015/0.047 | 0/51 | 0 | 7.658/8.124/8.455 |

有样本的耗时项各n=51，未走的路径n=0；重建与复用按真实路径统计，目录复用指完整编码字节复用。颜色缓存保留观察：before每组0/51，after每组51/51。诊断关闭组不收集内部事件，不能把事件数0解释为没有执行。

| 运行 | A0心跳 n; p50/p95/max ms | A1心跳 n; p50/p95/max ms | A2心跳 n; p50/p95/max ms | A1/A2实际间隔 p50/p95/max ms | A2收尾观察 ms |
|---|---|---|---|---|---:|
| after-256-1 | 95; 10.07/17.00/17.80 | 634; 10.82/11.40/18.31 | 668; 10.99/13.88/19.15 | 126.78/127.43/127.59; 137.15/148.29/149.10 | 136.31 |
| after-256-2 | 95; 10.22/17.03/18.00 | 635; 10.88/11.30/17.00 | 658; 10.99/13.91/18.01 | 126.76/127.48/127.66; 137.22/148.39/149.05 | 125.78 |
| after-256-3 | 97; 10.06/17.02/17.99 | 631; 10.92/11.31/18.04 | 653; 10.99/13.89/17.03 | 126.88/127.42/127.45; 136.30/148.26/148.60 | 135.67 |
| after-256-off | 93; 10.06/16.88/17.54 | 631; 10.86/11.25/18.50 | 645; 10.99/14.02/17.04 | 126.89/127.38/127.58; 137.02/148.07/148.55 | 126.00 |
| after-4-1 | 94; 10.17/17.08/17.99 | 633; 10.97/11.32/17.97 | 631; 10.99/14.15/18.00 | 126.85/127.44/127.57; 136.43/146.60/148.04 | 145.95 |
| after-4-2 | 98; 10.04/16.99/17.84 | 621; 10.93/11.29/18.02 | 640; 10.99/14.02/17.00 | 126.88/127.29/127.52; 127.44/138.36/149.49 | 147.64 |
| after-4-3 | 95; 10.06/16.99/17.50 | 638; 10.82/11.34/18.02 | 664; 10.98/13.52/17.34 | 126.78/127.59/127.75; 136.68/147.83/148.54 | 125.76 |
| before-256-1 | 91; 10.38/17.01/18.05 | 629; 10.93/11.26/17.99 | 660; 10.98/14.09/19.01 | 126.83/127.52/127.57; 137.55/147.55/149.70 | 135.46 |
| before-256-2 | 97; 10.07/16.90/18.06 | 635; 10.90/11.21/17.75 | 663; 10.90/14.78/17.92 | 126.99/127.51/127.85; 137.43/146.72/149.54 | 134.60 |
| before-256-3 | 96; 10.05/16.62/17.05 | 633; 10.87/11.35/18.08 | 669; 10.94/13.90/17.18 | 126.99/127.59/127.66; 137.37/149.13/160.71 | 146.75 |
| before-256-off | 94; 10.07/17.01/18.03 | 633; 10.97/11.27/16.97 | 657; 10.88/14.00/17.99 | 126.91/127.59/127.76; 136.36/147.90/148.67 | 137.07 |
| before-4-1 | 92; 10.09/17.02/18.00 | 632; 10.85/11.33/18.88 | 642; 10.99/14.02/18.02 | 126.97/127.59/127.63; 136.32/147.82/159.59 | 136.39 |
| before-4-2 | 93; 10.57/16.99/18.03 | 623; 10.95/11.28/17.03 | 643; 10.99/14.03/17.32 | 126.71/127.47/127.63; 136.85/147.76/148.09 | 125.69 |
| before-4-3 | 92; 10.11/16.97/17.01 | 634; 10.90/11.35/17.95 | 651; 10.99/13.92/16.86 | 126.87/127.40/127.53; 136.77/138.49/148.44 | 136.43 |

### 正确性与结论

- 新 `qt_color_state_tests` 最终7 passed/0 failed/0 skipped（含初始化/清理）：真实 QML 前后景色块同步更新、真实色块点击交换；同色 no-op、缓存快照真实 JSON/目录等价；冷/热缓存以及颜色在参数/切换/新预设/工具隔离前后的同窗口交错恢复；在 pending=true、无中间事件循环等待时起笔的蓝/红真实像素；实际保存并重新打开后绿色/黄色及 radius=13/flow=.41；真实 DocumentManager 非写入文档改色、单写入者保存/广播、各文档半径3/7及工具上下文保持。旧产品运行新断言时，缓存测试因3次颜色导致3次对象重建而失败，其他原始正确性测试通过；修复后不放宽断言。
- 既有 `activeAndRecentColorsPersistAcrossRestartAndStayOutOfPresets`、`colorDynamicSettingsUseCapturedForegroundBackgroundAndRoundTrip` 通过（同进程 totals4 passed）；颜色动态专项验证起笔后改色不会改变已捕获笔触的真实像素与恢复。两个双载色专项明确 QSKIP“双色绘制已删除”，没有记作通过或恢复该能力。
- 既有 `sharedBrushPreferencesRetainEachDocumentsIsolatedToolWithoutFeedback` 3 passed；`wetSettingsPageManualInkAndPreviewStaySeparateFromCanvas` 3 passed（含初始化/清理）。湿混实际像素证实：载入红色后改选蓝色仍画红，清空/重新载色后画蓝，撤销/重做和预览隔离保持。
- 运行命令：`cmake --build build --target qt_color_state_tests qt_ui_tests qt_workflow_tests -j 2`，在隔离 TEMP/TMP、QML缓存和 `QT_QPA_PLATFORM=windows` 下分别执行上述明确函数名；未运行全量 tools/check.py。14个测量进程各自还完成计时外绘画/撤销/重做/退出。新增 QML 测试早期有 resize 尚未布局的越界点击警告；最终夹具先等待控件坐标落入所属窗口后再改色，最终7 passed且无该警告，未改产品布局。

**证据支持的改善**：在有效缓存下，颜色变化不再引发不必要的全库对象重建/执行目录重建。256档每次 A2 的 snapshotObject 方法仍调用51次，实际重建51→0、复用0→51；重建路径p95为3.643–3.726ms，复用路径p95为.031–.037ms。目录同步p95为1.696–1.758→.015–.020ms，两侧新 Rust 准备票据都为0；不是“消除每次吸色的 Rust 编译”。

**没有夸大的部分**：256档同步输入p95由2.039–2.280降至1.851–2.027ms，但幅度远小于后续工作变化，max有两组上升；默认4项同步p95重叠，第三组after略高，不能声称普遍同步延迟改善。必要偏好编码仍执行，256档 encodeSnapshotObject p95由.259–.268变为.336–.484ms，未改善；后台保存p50仍约7.55–7.66ms，GUI心跳没有明确整体改善。保存请求队列p95范围.315–.733ms，与GUI并行，不归入输入同步时间。没有将任何这些数据称为屏幕呈现延迟。

256关闭诊断对照的A2 p95：before2.287、after1.962ms；与各自开诊断组大体接近，单次关闭对照不足以分离纯埋点扰动，不声称零开销。关闭组仍有共同测试观察成本。原 A 表格不替换成本轮统计。

未提供学生真实笔刷资源、实体手绘板；没有真实库外推、跨机器统计或输入到显示关联测量。参数性能、方向抖动、WinTab/Ink、图层/GPU架构均不在本修复范围。仅能声称上述颜色失效边界改进，不能声称学生报告的全部卡顿、调参或轮廓抖动已修复。后续优先在合法真实笔刷资源下验证残余卡顿；不扩大本次实现。

### 证据与停止

忽略目录 `artifacts/issue-2b/paired/` 含每次 invocation/summary.json、summary.csv、run-1/raw.json、test.txt、qt.log、计时外 window.png，以及合并 analysis.json/analysis.csv、run-order.json。构建日志、regression-before.txt、correctness-ui-final/color-state.txt、existing-specialties/、wet-specialty/ 均在 `artifacts/issue-2b/`。没有覆盖 issue-2a 数据、提交配置/真实资源/二进制，未改配置格式、state版本、Rust ABI、依赖或锁文件。

B 仅提交并推送 Fork 分支留待审查，不创建/合并 B PR，不关闭 Issue；本阶段到此停止。


## <a id="brush-interaction-baseline-validation"></a>Brush Interaction Baseline — Issue #2-A

### 基线、目的与结论边界

关联 [Issue #2](https://github.com/MoHanFox/DrawVerse/issues/2) 的④吸色、⑤大小/流量/不透明度/压感设置；⑥仅做有限方向姿态观察。本阶段只调查，没有性能优化，没有更改防抖、通知策略、缓存、画质、线程调度、Rust ABI、依赖或锁文件。

- 预审与实际产品基线：`7f5bd4c3acd507fc24069350a7a66a276b992976`，执行前 fetch 的 `upstream/develop` 与之相同，无需混入上游更新。
- 测量代码提交：`e7950d754d7b374e76ac5cc4be6e67aca23856bf`。所有正式进程的 raw.json / invocation.json 均记录该 SHA，且可执行文件 SHA256 一致。报告在后续独立文档提交中补齐；文档提交不是另一份产品测量。
- 本地分支：`feature/issue-2a-brush-interaction-baseline`；仅操作 Fork。英文目录入口仍指向同一个 Fork 工作区。
- Windows 10 19045、Ryzen 7 5800H（8核16线程）、MSVC x64 19.43.34809、Windows SDK 10.0.22621.0、Rust 1.99.1、Qt 6.8.3 MSVC2022 x64、CMake 4.4.4、VS 自带 Ninja 1.12.1、Python 3.10.8；复用既有安装，未升级或重装。
- Release，真实可见 Windows 窗口。初始化日志实际选择 **AMD Radeon(TM) Graphics，vendor 0x1002/device 0x1638/flags 0x0**，Prefer software device=0；初始化后接口为 `QSGRendererInterface::Direct3D11`。不是仅根据 `QSG_RHI_BACKEND` 宣称启用硬件。未发现需要展开软件后端对照的证据，因此没有软件全矩阵。

本机条件下确认存在“异色比同色工作更多”和“规模增加后的后续快照工作增长”。**尚未取得可确认的、与报告者实际环境等价的明显卡顿复现**；这不等于 Issue 不存在。未建立输入到屏幕呈现延迟指标，也没有新增性能通过阈值。

### 场景、数据与隔离

每档3个独立进程，进程内按表顺序执行固定21行；每行51次（首次1次单列，正常重复50次统计）。另对256档 A0/A1/A2 关闭诊断重复3进程。共9进程、6,885个场景采样（包括空闲、辅助 setter 和方向观察，不能全部称为鼠标点击）。每个正式采样均保留，没有过滤异常尾部。

- 原生 Main.qml，1280×800 **逻辑像素**；报告 DPR=1、逻辑 DPI=96，物理 DPI 保留于 raw.json；512×384白色画布，`actualSize()`、zoom=1。默认停靠布局，当前预设始终为 round-pressure。A0为画笔工具空闲，A1/A2切为专用吸色工具；侧面板布局保持，工具栏按产品原行为改变。A0用于背景活动观察，不能将不同工具的差值解释为因果。
- 计时外用合法绘画 API 生成半径48、无大小/流量/不透明度压感、flow/opacity=1的实心红蓝色块，中心(128,192)/(384,192)；先等待历史提交并核对两个实际显示快照像素。诊断开启前完成绘制、撤销蓝块、重做蓝块验证。
- 默认库为4个内置预设；256档保留4个内置，反复 select(round-pressure) + `BrushLibrary::saveCopy("issue2a-NNN")` 生成252个合法副本，最后选回 round-pressure。名称/参数生成规则固定，API内部UUID可变，无外部笔刷或图片资源。**合成库仅观察数量效应，不代表学生真实笔刷库。**
- A1重复吸取红色，初始颜色红；A2从蓝开始，红/蓝交替，匹配51次、目标125ms离散节奏。使用发往原生 QQuickWindow 的**合成 Qt 鼠标事件**，不是实体输入或OS SendInput。
- A3大小使用现有设置页 `settingsBrushSizeSliderTrack`，流量/不透明度用现有顶部 QML slider。大小设置页 category=0；没有复制一套替代控件。相同位置(.3)点击为同值对照；离散在轨道归一化.3/.7间交替；连续拖动从.3向.7单向发送51个位置，目标16ms，停止时真实 Release 另计同步耗时。每个场景只操作一个参数。大小使用产品原指数映射，数值取决于真实控件；flow/opacity用原步长，部分微小位移量化为同值，仍计入尝试与完成。
- A4明确切换大小压感（设置页category=1）、流量压感、不透明度压感（顶部checkbox），每次一个布尔开关。相同值 setter 行明确标作**辅助 C++ 对照**；它不替代真实checkbox交互，不等于实体压感测试。
- A6方向控制 direction、roundness=.4；固定方向/慢速/近静止位移步长分别为1、0.1、0.0001逻辑px，dy=dx/2。只有有限合成鼠标悬停，不涉及驱动、WinTab、Windows Ink或滤波修改。
- 每个进程的配置、workspace、brush-resources、TEMP/TMP、JSON/截图位于它的独立 run-N 目录。正式运行关闭Qt图形磁盘缓存，QML缓存显式指向run目录；不读入或删除用户笔刷配置/绘画文件。原始结果均在忽略目录 `artifacts/issue-2a/`。

### 时钟、指标与关联规则

1. `steady_clock` 单调纳秒；同步段从构造/发送窗口事件前至事件返回及即时getter校验后。它包括工具端轻量验证开销，**不是纯 setter 耗时，也不是端到端输入/显示延迟**。不含 QTest 的等候、截图或写盘。
2. 离散行在同步段外按125ms目标节奏让事件循环运行，并检查持久化定时器不活跃、相关信号已静默80ms，最多5秒。连续行每次同步段外运行事件循环约16ms；Release后同样观察收尾。表中 tail 是**含人为节奏/静默条件的观察时间**，不是后台处理时间。状态不要求新 frameChanged。
3. 8ms PreciseTimer GUI心跳只代理事件循环响应性；Windows实际心跳通常约11ms。不用QTRY、固定等候或进程总时间充当处理时间。报告未保存逐心跳时间戳，因此不能把某个心跳最大间隔严格归因到某条span。
4. 每条span有单调起点、duration、线程、id/parent和operation（行号×1000+样本号）。同线程嵌套span是inclusive，不相加；后台span可以与GUI并行，也不相加。计时段内诊断工具不截图、不逐事件打印/同步写盘；产品原有的后台偏好保存行为保留并观测。原始记录上限200,000，正式6次均未溢出；结束前关闭采集并等待已进入的scope返回。
5. GUI延迟回调的operation是**当时的时间上下文**，连续拖动时不代表最初触发输入。偏好保存队列额外捕获提交时operation和入队时间，`preferences.queue_us` 对应该Qt queued job；`worker.saveBrushPreferences` 包括当次poll，BUSY后另一次poll不能误算成原调用的同步时间。
6. 目录准备以真实 preparation票据连接 GUI request 与 worker完成观察。request时间在prepare调用返回后，complete在worker轮询确认/等价检查后、INI同步之前；包含轮询/调度，是**完成观察上界**，不是Rust纯计算时间。未匹配票据单列。没有可靠状态→呈现关联，显示延迟为**未测**。
7. 每次实际参数变化由颜色、radius、flow、opacity及三个压感值的前后比较计算；通知独立计数。近静止角度不是配置变化，因此A6参数变更计数为0。样本始终保留，包括同值、慢样本、失败或超时；本次正式数据全部状态校验成功。
8. p50/p95用nearest-rank，正常段N=50；首次单值不算p95。span表若N<20只作为该次个别观察，不外推稳定分位数。

### 可复制命令

在已有英文仓库入口运行，不重新安装环境。先激活既有MSVC环境并临时加入工具路径：

```powershell
$vs = & "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products '*' -property installationPath
& "$vs/Common7/Tools/Launch-VsDevShell.ps1" -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
$env:PATH = "$PWD/.tools/qt-installer/Scripts;$PWD/.tools/qt/6.8.3/msvc2022_64/bin;$vs/Common7/IDE/CommonExtensions/Microsoft/CMake/Ninja;" + $env:PATH
cmake --preset build
cmake --build build --target qt_brush_interaction_baseline -j 2
python tools/measure_brush_interaction.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/issue-2a/default --trace
python tools/measure_brush_interaction.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/issue-2a/presets-256 --trace --presets 256
python tools/measure_brush_interaction.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/issue-2a/perturbation-off --presets 256 --a2-only
```

输出目录必须是新的；runner拒绝复用已有run目录以免混入旧配置。`--count 3 --repeats 1`仅供夹具预检，不作为正式统计。目标 `EXCLUDE_FROM_ALL`，未注册CTest，未加入默认全量性能门禁。原 `tools/measure_painting.py`、PaintingBenchmark.cpp及main.cpp未改。

### 关键数值（完整分布见下表）

- 默认库 A2 同步p95三次为1.878 / 1.912 / 2.112ms；256库为1.912 / 5.727 / 2.384ms。256库第2次尾部偏高，保留全部样本，没有按慢样本剔除。
- A2真实snapshot重建p95：默认0.227 / 0.231 / 0.260ms；256库3.942 / 4.111 / 3.947ms。其中snapshotObject构造p95为3.664 / 3.848 / 3.662ms，不能把这部分笼统叫成字节编码。
- 256库A2目录同步GUI调用p95为1.831 / 1.854 / 1.906ms；Qt保存队列p95为0.283 / 0.274 / 0.372ms（准确原始数值见span表）；后台保存调用p50约7.54–7.75ms，不能加到GUI同步耗时上。
- 全部正式重复段的最大同步样本10.262ms（256/run-2大小离散）；最大GUI心跳间隔20.364ms（default/run-2近静止观察）。这两个值发生在不同场景，不能互相归因，也不是显示延迟。

### 每次运行摘要

以下所有时间单位为ms。同步列为正常50次 **p50/p95/max**；心跳列为 **N:p50/p95/max**。首=该行首次同步时间；变更=实际配置变更次数；通知为 `activeColors/settings/brush/persist`；尾=上文定义的收尾观察时间，含静默窗口/节奏。每行尝试/完成均51/51，超时/失败均0；没有静默删除的慢样本。空闲行同步只是工具空操作开销。


#### default / run-1（预设4，trace记录24797，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.018|0.002/0.004/0.029|91:10.531/17.003/18.009|17.00|0/0/0/0|
|A1-same-color|0|0.788|0.605/0.655/0.714|629:10.984/11.399/18.067|126.28|0/0/0/0|
|A2-alternate-color|51|1.371|1.524/1.878/3.895|655:10.985/13.685/16.881|136.64|51/0/51/51|
|A3-radius-same|0|1.072|1.074/1.164/1.257|615:10.919/11.161/18.228|125.71|0/0/0/0|
|A3-radius-discrete|51|2.494|2.336/2.944/4.939|629:10.965/11.994/17.439|134.10|0/51/51/51|
|A3-radius-drag|51|2.318|1.782/2.112/4.227|113:10.173/11.228/18.994|119.55|0/51/51/1|
|A3-flow-same|0|0.417|0.420/0.470/0.584|628:10.798/11.120/17.003|125.79|0/0/0/0|
|A3-flow-discrete|51|1.535|1.573/1.902/4.260|648:10.821/11.761/17.620|135.02|0/51/51/51|
|A3-flow-drag|45|1.406|1.270/1.520/3.878|110:10.349/11.067/17.184|117.61|0/45/45/1|
|A3-opacity-same|0|0.605|0.423/0.566/0.605|619:10.838/11.139/18.171|126.30|0/0/0/0|
|A3-opacity-discrete|51|1.683|1.605/2.078/4.027|631:10.991/11.982/18.123|133.10|0/51/51/51|
|A3-opacity-drag|45|1.484|1.261/1.576/3.716|113:10.240/11.091/18.445|118.85|0/45/45/1|
|A4-pressureSize|51|3.736|2.093/2.523/2.661|639:10.986/12.445/17.741|124.97|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.003|0.003/0.004/0.007|623:10.972/11.091/18.059|126.96|0/0/0/0|
|A4-pressureFlow|51|3.483|1.660/2.111/4.524|637:10.980/12.025/18.015|125.43|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.003|0.003/0.004/0.005|623:10.849/11.117/17.561|126.57|0/0/0/0|
|A4-pressureOpacity|51|3.358|1.708/1.903/2.057|643:10.978/11.984/18.205|125.16|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.019|0.017/0.024/0.026|624:10.933/11.221/17.994|125.77|0/0/0/0|
|A6-fixed-direction|0|0.751|0.638/0.866/3.136|81:10.774/16.708/17.267|16.99|0/0/0/0|
|A6-slow|0|0.695|0.568/0.717/0.874|78:10.594/16.984/17.641|17.48|0/0/0/0|
|A6-near-still|0|0.693|0.567/0.724/3.822|81:10.245/17.023/18.827|16.50|0/0/0/0|

#### default / run-2（预设4，trace记录24811，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.009|0.002/0.004/0.028|92:10.290/17.015/18.000|17.67|0/0/0/0|
|A1-same-color|0|0.864|0.624/0.788/0.823|632:10.927/11.248/17.202|126.46|0/0/0/0|
|A2-alternate-color|51|1.457|1.550/1.912/3.713|642:10.992/14.026/17.069|135.18|51/0/51/51|
|A3-radius-same|0|1.100|1.093/1.288/1.365|630:10.813/11.088/17.189|125.00|0/0/0/0|
|A3-radius-discrete|51|2.583|2.363/2.946/4.784|646:10.980/11.947/18.041|133.90|0/51/51/51|
|A3-radius-drag|51|1.984|1.771/2.241/4.601|112:10.242/11.145/17.708|107.64|0/51/51/1|
|A3-flow-same|0|0.570|0.437/0.583/0.593|634:10.777/11.166/15.993|126.29|0/0/0/0|
|A3-flow-discrete|51|1.596|1.564/1.882/4.359|648:10.930/11.485/17.175|124.77|0/51/51/51|
|A3-flow-drag|45|1.295|1.243/1.583/4.047|113:10.414/11.230/18.007|128.32|0/45/45/1|
|A3-opacity-same|0|0.517|0.433/0.510/0.577|625:10.851/11.114/17.030|126.79|0/0/0/0|
|A3-opacity-discrete|51|1.670|1.589/4.314/4.394|651:10.971/11.982/16.999|124.68|0/51/51/51|
|A3-opacity-drag|45|1.430|1.233/1.646/3.564|109:10.250/16.974/17.910|117.22|0/45/45/1|
|A4-pressureSize|51|3.434|2.020/2.384/2.666|638:10.989/12.065/18.369|124.25|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.002|0.003/0.005/0.008|625:10.889/11.297/18.293|125.85|0/0/0/0|
|A4-pressureFlow|51|3.513|1.624/2.144/4.297|629:10.987/12.024/18.710|135.54|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.003|0.003/0.004/0.007|624:10.948/11.118/17.998|125.94|0/0/0/0|
|A4-pressureOpacity|51|3.369|1.686/2.053/2.129|654:10.971/11.971/18.152|125.50|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.018|0.017/0.025/0.026|625:10.877/11.070/17.465|126.26|0/0/0/0|
|A6-fixed-direction|0|0.706|0.631/0.823/3.314|78:11.286/17.099/18.651|17.62|0/0/0/0|
|A6-slow|0|0.638|0.580/0.710/0.814|83:10.309/16.829/17.867|17.45|0/0/0/0|
|A6-near-still|0|0.593|0.565/0.662/3.008|81:11.016/17.044/20.364|21.81|0/0/0/0|

#### default / run-3（预设4，trace记录24904，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.008|0.002/0.004/0.010|89:10.609/17.020/17.680|17.06|0/0/0/0|
|A1-same-color|0|0.803|0.625/0.706/0.770|628:10.891/11.246/18.655|126.24|0/0/0/0|
|A2-alternate-color|51|1.529|1.532/2.112/4.339|634:10.968/14.182/18.021|125.73|51/0/51/51|
|A3-radius-same|0|1.007|1.066/1.244/1.326|628:10.882/11.226/17.208|125.56|0/0/0/0|
|A3-radius-discrete|51|2.561|2.360/2.748/4.730|640:10.982/12.061/17.002|124.95|0/51/51/51|
|A3-radius-drag|51|1.887|1.767/2.483/4.632|112:10.259/11.176/17.271|119.88|0/51/51/1|
|A3-flow-same|0|0.444|0.425/0.603/0.686|621:10.756/11.124/18.011|125.74|0/0/0/0|
|A3-flow-discrete|51|1.586|1.597/3.659/4.378|629:10.994/12.140/17.184|136.30|0/51/51/51|
|A3-flow-drag|45|1.353|1.293/3.748/5.238|112:10.283/17.022/18.495|119.45|0/48/48/1|
|A3-opacity-same|0|0.372|0.426/0.886/1.381|619:10.982/11.464/18.065|126.28|0/0/0/0|
|A3-opacity-discrete|51|1.492|1.656/2.465/4.347|630:10.989/11.992/18.002|125.31|0/51/51/51|
|A3-opacity-drag|45|1.353|1.332/2.363/5.887|112:10.318/12.088/18.558|117.40|0/45/45/2|
|A4-pressureSize|51|3.335|2.089/2.719/3.374|635:10.992/12.571/17.907|124.81|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.002|0.003/0.004/0.005|609:10.990/11.403/17.417|126.41|0/0/0/0|
|A4-pressureFlow|51|3.567|1.649/2.139/6.297|631:10.994/12.363/18.410|136.09|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.037|0.003/0.004/0.004|619:10.982/11.162/18.045|127.13|0/0/0/0|
|A4-pressureOpacity|51|4.300|1.674/2.003/2.092|642:10.993/11.985/18.024|125.38|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.017|0.017/0.026/0.080|623:10.970/11.106/17.528|126.25|0/0/0/0|
|A6-fixed-direction|0|0.875|0.634/0.779/0.887|82:10.215/16.980/17.725|16.29|0/0/0/0|
|A6-slow|0|0.874|0.570/0.716/0.783|78:11.124/16.727/17.872|16.76|0/0/0/0|
|A6-near-still|0|0.723|0.555/0.773/3.578|80:10.476/17.010/17.960|16.46|0/0/0/0|

#### presets-256 / run-1（预设256，trace记录25728，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.010|0.002/0.025/0.027|88:10.445/16.969/17.511|17.55|0/0/0/0|
|A1-same-color|0|0.984|0.619/0.696/0.763|630:10.817/11.308/18.216|126.05|0/0/0/0|
|A2-alternate-color|51|1.765|1.674/1.912/4.102|662:10.951/14.041/17.009|136.94|51/0/51/51|
|A3-radius-same|0|1.017|1.060/1.291/1.354|623:10.896/11.249/18.205|125.00|0/0/0/0|
|A3-radius-discrete|51|2.296|2.406/2.995/4.915|695:10.809/12.094/18.023|123.75|0/51/51/51|
|A3-radius-drag|51|2.065|1.856/2.540/4.674|112:10.187/16.443/18.586|133.94|0/71/71/1|
|A3-flow-same|0|0.432|0.424/5.872/6.229|627:10.900/12.001/17.500|126.36|0/0/0/0|
|A3-flow-discrete|51|1.743|1.654/2.202/9.191|692:10.819/12.005/18.041|136.26|0/51/51/51|
|A3-flow-drag|45|1.429|1.321/1.773/4.901|112:10.359/11.569/17.806|123.97|0/45/45/1|
|A3-opacity-same|0|0.472|0.414/0.499/0.530|624:10.917/11.322/18.134|126.68|0/0/0/0|
|A3-opacity-discrete|51|1.866|1.697/2.462/6.993|685:10.909/12.107/19.371|135.83|0/51/51/51|
|A3-opacity-drag|45|1.524|1.259/1.418/4.004|110:10.322/11.303/17.985|109.98|0/45/45/1|
|A4-pressureSize|51|3.363|2.119/3.191/3.716|669:10.973/13.635/18.015|145.85|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.003|0.003/0.006/0.018|620:10.923/11.143/16.968|126.14|0/0/0/0|
|A4-pressureFlow|51|5.482|1.680/2.032/2.489|691:10.874/12.190/18.016|136.13|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.003|0.003/0.005/0.005|625:10.867/11.115/17.019|126.89|0/0/0/0|
|A4-pressureOpacity|51|4.032|1.705/2.141/2.413|688:10.904/12.432/17.555|124.96|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.020|0.019/0.024/0.025|622:10.895/11.174/18.081|126.09|0/0/0/0|
|A6-fixed-direction|0|0.826|0.631/0.694/0.729|81:11.002/16.994/17.825|16.93|0/0/0/0|
|A6-slow|0|0.631|0.571/0.686/0.783|78:10.616/17.003/18.000|16.49|0/0/0/0|
|A6-near-still|0|0.741|0.553/0.658/0.708|82:10.568/16.710/18.749|17.47|0/0/0/0|

#### presets-256 / run-2（预设256，trace记录26990，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.009|0.002/0.007/0.027|93:10.283/17.106/17.989|18.04|0/0/0/0|
|A1-same-color|0|0.786|0.613/0.855/1.049|620:10.992/11.514/18.008|126.51|0/0/0/0|
|A2-alternate-color|51|1.931|1.748/5.727/5.855|664:10.996/14.949/19.319|136.39|51/0/51/51|
|A3-radius-same|0|1.044|1.070/5.146/7.035|615:10.994/11.818/18.003|125.47|0/0/0/0|
|A3-radius-discrete|51|2.504|2.525/7.684/10.262|694:10.832/13.367/19.221|134.73|0/51/51/51|
|A3-radius-drag|51|1.926|1.800/4.134/5.369|111:10.208/12.958/18.741|112.52|0/53/53/1|
|A3-flow-same|0|4.524|0.439/6.765/8.101|607:10.986/13.813/17.994|126.75|0/0/0/0|
|A3-flow-discrete|51|1.879|1.748/5.849/6.059|704:10.818/12.011/18.025|147.05|0/51/51/51|
|A3-flow-drag|48|1.491|1.260/3.273/3.716|109:10.181/15.008/18.383|112.81|0/59/59/1|
|A3-opacity-same|0|0.451|0.424/4.579/4.582|616:10.885/11.437/17.998|122.24|0/0/0/0|
|A3-opacity-discrete|51|5.886|1.689/5.514/9.044|696:10.890/12.225/18.019|136.94|0/51/51/51|
|A3-opacity-drag|45|1.529|1.229/1.564/4.433|110:10.176/11.693/18.385|108.40|0/45/45/1|
|A4-pressureSize|51|3.485|2.158/2.469/3.487|693:10.899/12.686/18.003|135.95|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.003|0.003/0.004/0.004|629:10.953/11.156/17.829|126.54|0/0/0/0|
|A4-pressureFlow|51|3.268|1.765/2.299/4.763|698:10.718/12.106/17.427|135.26|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.003|0.003/0.005/0.015|615:10.992/11.225/17.944|126.06|0/0/0/0|
|A4-pressureOpacity|51|3.367|1.770/2.211/4.217|681:10.996/12.987/17.018|136.01|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.019|0.018/0.042/0.101|616:10.995/11.132/17.989|126.07|0/0/0/0|
|A6-fixed-direction|0|0.892|0.629/0.835/0.974|77:11.522/16.835/17.424|16.69|0/0/0/0|
|A6-slow|0|0.578|0.594/0.964/1.175|82:10.771/17.476/17.997|21.69|0/0/0/0|
|A6-near-still|0|0.716|0.590/0.939/3.969|83:9.754/16.902/18.043|21.98|0/0/0/0|

#### presets-256 / run-3（预设256，trace记录25623，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.007|0.002/0.004/0.006|92:10.540/16.998/18.020|18.03|0/0/0/0|
|A1-same-color|0|0.760|0.613/0.800/0.898|635:10.944/11.287/18.596|126.20|0/0/0/0|
|A2-alternate-color|51|1.833|1.694/2.384/4.474|664:10.969/14.003/19.408|135.16|51/0/51/51|
|A3-radius-same|0|1.056|1.064/5.256/6.767|625:10.983/11.636/17.469|125.15|0/0/0/0|
|A3-radius-discrete|51|6.680|2.491/6.770/7.465|685:10.912/13.001/18.745|137.53|0/51/51/51|
|A3-radius-drag|51|2.195|1.814/2.409/5.223|115:10.196/11.360/18.256|121.94|0/51/51/1|
|A3-flow-same|0|0.419|0.421/0.591/0.930|633:10.862/11.044/15.991|125.98|0/0/0/0|
|A3-flow-discrete|51|1.683|1.668/2.038/4.305|704:10.849/11.985/18.921|134.67|0/51/51/51|
|A3-flow-drag|45|1.572|1.369/1.766/3.804|114:10.397/11.216/18.195|122.39|0/45/45/1|
|A3-opacity-same|0|0.396|0.418/0.464/0.551|633:10.879/11.168/18.367|126.07|0/0/0/0|
|A3-opacity-discrete|51|1.594|1.635/2.296/4.376|699:10.902/12.049/19.035|124.17|0/51/51/51|
|A3-opacity-drag|45|1.839|1.284/1.686/3.864|111:10.630/14.028/17.995|111.25|0/45/45/1|
|A4-pressureSize|51|3.766|2.063/2.434/5.547|692:10.787/12.642/18.122|135.80|0/51/51/51|
|A4-pressureSize-same-setter-control|0|0.002|0.003/0.004/0.005|640:10.765/11.051/17.862|125.39|0/0/0/0|
|A4-pressureFlow|51|3.660|1.685/2.177/2.500|702:10.743/12.233/17.905|136.51|0/51/51/51|
|A4-pressureFlow-same-setter-control|0|0.003|0.003/0.005/0.007|639:10.848/11.226/17.137|125.37|0/0/0/0|
|A4-pressureOpacity|51|3.105|1.716/2.110/5.021|712:10.726/12.053/17.058|135.37|0/51/51/51|
|A4-pressureOpacity-same-setter-control|0|0.020|0.017/0.023/0.033|630:10.959/11.068/18.224|126.50|0/0/0/0|
|A6-fixed-direction|0|0.878|0.632/0.789/0.946|81:11.203/17.007/18.073|21.50|0/0/0/0|
|A6-slow|0|0.622|0.573/0.747/0.878|83:10.547/16.704/17.184|17.10|0/0/0/0|
|A6-near-still|0|0.720|0.550/0.708/0.749|80:10.645/16.723/17.630|17.49|0/0/0/0|

#### perturbation-off / run-1（预设256，trace记录0，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.008|0.001/0.002/0.005|91:10.309/17.065/18.105|17.26|0/0/0/0|
|A1-same-color|0|0.832|0.613/0.792/0.800|620:10.934/11.338/18.561|126.93|0/0/0/0|
|A2-alternate-color|51|1.672|1.752/2.240/4.926|677:10.934/14.080/19.003|136.18|51/0/51/51|

#### perturbation-off / run-2（预设256，trace记录0，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.006|0.001/0.002/0.031|92:10.075/16.924/18.008|17.26|0/0/0/0|
|A1-same-color|0|0.765|0.613/0.795/0.799|625:10.929/11.413/18.024|126.45|0/0/0/0|
|A2-alternate-color|51|1.611|1.719/2.158/4.300|685:10.788/13.836/17.002|135.93|51/0/51/51|

#### perturbation-off / run-3（预设256，trace记录0，溢出0）

|场景|变更|首|同步 p50/p95/max|心跳 N:p50/p95/max|尾|通知 C/S/B/P|
|---|---:|---:|---|---|---:|---|
|A0-idle|0|0.010|0.001/0.002/0.037|94:10.206/16.563/17.985|17.53|0/0/0/0|
|A1-same-color|0|0.761|0.612/0.822/0.915|627:10.971/11.308/17.927|126.11|0/0/0/0|
|A2-alternate-color|51|1.591|1.713/2.107/4.140|683:10.865/14.046/19.336|145.58|51/0/51/51|

### 调用链与耗时证据

静态入口与本次动态span一致：

- 异色：CanvasItem::updatePicking → setBrushColor → setActiveColors → activeColorsChanged → brushChanged → refreshBrushCursor/QML；同色setBrushColor早退。然后原35ms persistence到期 → snapshot → snapshotObject/encodeSnapshotObject → persistBrushPreferences → synchronizeBrushCatalog → queued worker保存。颜色路径也会使快照与目录对象失效；没有证据表明本次A2发生新的Rust目录准备。
- 参数：真实QML moved/toggled → BrushLibrary update/changed → settingsChanged → PaintCoreClient刷新当前参数/基础姿态并发送brushChanged；后续同样通过35ms持久化、快照与目录准备。settingsChanged会清除hover pose，且brushCursorPose在persistencePending时返回基础姿态。这是代码行为，不等于已经证明其导致实体轮廓抽搐。
- 表中snapshot重建只选有snapshotObject子span的调用，避免把缓存快速返回与真实重建的中位数混合。snapshotObject包含构造模型对象等工作；encode是其后编码路径，递归inclusive不能逐项相加。后台耗时不可加到输入同步耗时。

下表每格为 **N:p50/p95/max ms**，包含首次span，不是warm-only。

|库/次|场景|snapshot重建|snapshotObject|目录同步GUI|Qt保存队列|worker保存调用|目录完成观察（票据匹配）|未匹配票据|
|---|---|---|---|---|---|---|---|---:|

|default/run-1|A2-alternate-color|51:0.214/0.227/0.262|51:0.136/0.147/0.172|51:0.051/0.058/0.068|51:0.215/0.483/0.580|51:3.137/3.458/3.609|未发生/未归属|0|
|default/run-1|A3-radius-discrete|51:0.236/0.270/0.286|51:0.138/0.168/0.183|51:0.082/0.100/0.112|51:0.110/0.373/0.531|51:3.193/3.492/3.774|51:0.533/0.724/0.901|0|
|default/run-1|A3-radius-drag|1:0.171/0.171/0.171|1:0.111/0.111/0.111|1:0.001/0.001/0.001|1:0.049/0.049/0.049|1:3.199/3.199/3.199|未发生/未归属|0|
|default/run-1|A4-pressureOpacity|51:0.250/0.279/0.296|51:0.154/0.170/0.176|51:0.127/0.154/0.162|51:0.088/0.415/0.552|51:3.306/3.650/3.709|51:0.549/0.834/1.068|0|
|default/run-2|A2-alternate-color|51:0.212/0.231/0.262|51:0.136/0.154/0.164|51:0.051/0.057/0.066|51:0.136/0.592/0.626|51:3.189/3.500/3.619|未发生/未归属|0|
|default/run-2|A3-radius-discrete|51:0.245/0.280/0.299|51:0.144/0.176/0.179|51:0.083/0.104/0.110|51:0.092/0.300/0.397|51:3.162/3.453/3.498|51:0.557/0.779/0.997|0|
|default/run-2|A3-radius-drag|1:0.215/0.215/0.215|1:0.135/0.135/0.135|1:0.001/0.001/0.001|1:0.060/0.060/0.060|1:3.198/3.198/3.198|未发生/未归属|0|
|default/run-2|A4-pressureOpacity|51:0.251/0.292/0.317|51:0.153/0.188/0.202|51:0.125/0.157/0.200|51:0.092/0.533/0.946|51:3.187/3.462/3.480|51:0.581/0.842/1.057|0|
|default/run-3|A2-alternate-color|51:0.215/0.260/0.280|51:0.138/0.171/0.197|51:0.050/0.057/0.067|51:0.222/0.429/0.560|51:3.122/3.379/3.408|未发生/未归属|0|
|default/run-3|A3-radius-discrete|51:0.242/0.293/0.327|51:0.143/0.179/0.198|51:0.085/0.111/0.150|51:0.094/0.430/0.477|51:3.135/3.452/3.553|51:0.582/0.903/1.083|0|
|default/run-3|A3-radius-drag|1:0.213/0.213/0.213|1:0.140/0.140/0.140|1:0.001/0.001/0.001|1:0.051/0.051/0.051|1:2.980/2.980/2.980|未发生/未归属|0|
|default/run-3|A4-pressureOpacity|51:0.250/0.284/0.743|51:0.149/0.183/0.571|51:0.130/0.165/0.378|51:0.089/0.437/0.933|51:3.151/3.476/3.777|51:0.555/0.903/5.957|0|
|presets-256/run-1|A2-alternate-color|51:3.770/3.942/4.598|51:3.524/3.664/4.333|51:1.660/1.831/1.960|51:0.086/0.282/0.415|51:7.753/8.348/9.686|未发生/未归属|0|
|presets-256/run-1|A3-radius-discrete|51:4.504/4.962/6.084|51:3.543/4.001/4.956|51:2.966/3.981/4.173|51:0.092/0.558/0.763|51:0.527/0.697/0.724|51:14.940/21.373/21.542|0|
|presets-256/run-1|A3-radius-drag|1:3.608/3.608/3.608|1:3.369/3.369/3.369|1:0.006/0.006/0.006|1:0.078/0.078/0.078|1:8.037/8.037/8.037|未发生/未归属|0|
|presets-256/run-1|A4-pressureOpacity|51:4.514/4.795/5.570|51:3.555/3.796/4.567|51:4.877/5.217/5.616|51:0.143/0.571/0.807|51:0.500/0.662/0.670|51:14.061/24.014/24.506|0|
|presets-256/run-2|A2-alternate-color|51:3.740/4.111/4.945|51:3.478/3.848/4.504|51:1.675/1.853/3.144|51:0.087/0.274/0.391|51:7.750/8.169/9.789|未发生/未归属|0|
|presets-256/run-2|A3-radius-discrete|51:4.481/5.172/6.413|51:3.554/4.168/4.813|51:3.018/4.031/4.114|51:0.099/0.664/1.462|51:0.620/0.890/1.281|51:14.799/22.692/26.434|0|
|presets-256/run-2|A3-radius-drag|1:4.026/4.026/4.026|1:3.797/3.797/3.797|1:0.006/0.006/0.006|1:0.049/0.049/0.049|1:7.697/7.697/7.697|未发生/未归属|0|
|presets-256/run-2|A4-pressureOpacity|51:4.681/5.204/6.848|51:3.641/3.876/5.806|51:5.089/5.673/8.643|51:0.279/0.690/0.770|51:0.580/0.740/0.817|51:13.781/21.614/22.289|0|
|presets-256/run-3|A2-alternate-color|51:3.749/3.947/4.026|51:3.509/3.662/3.760|51:1.640/1.905/3.240|51:0.092/0.372/0.579|51:7.541/8.219/8.497|未发生/未归属|0|
|presets-256/run-3|A3-radius-discrete|51:4.462/4.863/5.212|51:3.545/3.891/4.288|51:2.883/4.065/4.244|51:0.090/0.588/1.538|51:0.586/1.031/2.265|51:13.508/21.363/29.294|0|
|presets-256/run-3|A3-radius-drag|1:3.665/3.665/3.665|1:3.426/3.426/3.426|1:0.006/0.006/0.006|1:0.051/0.051/0.051|1:7.832/7.832/7.832|未发生/未归属|0|
|presets-256/run-3|A4-pressureOpacity|51:4.447/4.731/4.888|51:3.537/3.744/3.892|51:4.742/5.089/5.259|51:0.112/0.829/1.151|51:0.476/0.668/0.682|51:13.324/20.935/21.994|0|

连续拖动每行有51次事件，但通常只观察到末尾一次persist；当前轨道终点.7与此前离散行最后值一致，因此部分连续行没有新的目录票据。这是本次操作序列的实测边界，不能推断所有拖动都不需要目录准备。Release单独同步耗时保留于raw.json；这些少量末尾span不做稳定p95结论。未将定时器间隔加大，也未人为减少通知。

#### 诊断扰动对照

同一测量代码与256库、同样的A0/A1预热，再执行A2。开启诊断的3次来自完整矩阵的A2，关闭的3次在A2后结束；A2之前条件相同，但运行顺序未随机化，系统负载、热状态和尾部调度不能严格控制。

- presets-256：同步p50范围 1.674–1.748 ms；p95 1.912–5.727 ms；心跳p95 14.003–14.949 ms。
- perturbation-off：同步p50范围 1.713–1.752 ms；p95 2.107–2.240 ms；心跳p95 13.836–14.080 ms。

典型中位数接近，开启组第2次尾部较高；不足以从顺序运行中分离纯埋点开销，**不声称零开销**。默认产品没有调用InteractionTrace::start，所有记录保持关闭；关闭组raw trace为空。信号计数和测试工具本身仍有共同观察开销。

### ⑥有限方向观察

每行51次合成移动，首次重新定位与后续50次分别保留。下表就绪/基础回退是refresh时观察次数，不要求每输入恰好一次；角度为主轮廓角度（度）。

|库/次|轨迹|首次角度|后50次角度min/max|ready/基础回退观察次数|
|---|---|---:|---|---|

|default/run-1|fixed-direction|0.000000|26.565052/26.565052|158/0|
|default/run-1|slow|-153.434952|26.565052/26.565052|157/0|
|default/run-1|near-still|-153.434952|26.565052/26.565052|158/0|
|default/run-2|fixed-direction|0.000000|26.565052/26.565052|158/0|
|default/run-2|slow|-153.434952|26.565052/26.565052|157/0|
|default/run-2|near-still|-153.434952|26.565052/26.565052|158/0|
|default/run-3|fixed-direction|0.000000|26.565052/26.565052|158/0|
|default/run-3|slow|-153.434952|26.565052/26.565052|157/0|
|default/run-3|near-still|-153.434952|26.565052/26.565052|158/0|
|presets-256/run-1|fixed-direction|133.947433|26.565052/26.565052|158/0|
|presets-256/run-1|slow|-153.434952|26.565052/26.565052|158/0|
|presets-256/run-1|near-still|-153.434952|26.565052/26.565052|157/0|
|presets-256/run-2|fixed-direction|0.000000|26.565052/26.565052|158/0|
|presets-256/run-2|slow|-153.434952|26.565052/26.565052|159/0|
|presets-256/run-2|near-still|-153.434952|26.565052/26.565052|159/0|
|presets-256/run-3|fixed-direction|93.179832|26.565052/26.565052|158/0|
|presets-256/run-3|slow|-153.434952|26.565052/26.565052|158/0|
|presets-256/run-3|near-still|-153.434952|26.565052/26.565052|157/0|

后续稳定方向没有观察到持续角度抖动或基础姿态回退。首次从上一轨迹末端重新定位可能约为-153.435°，不是持续同向轨迹中的抖动。基础角度保持0，raw trace另存pose.base.angle。其他场景ready=false可能发生在光标已离开画布或处于吸色模式，不能直接解释为可见笔尖回退。没有实体手绘板、真实倾斜/旋转/压感流或驱动验证，不修改方向算法/阈值/滤波。

### 最小回归与异常

- **加诊断前**：原生Release无诊断绘画基准完成600样本、389 frame updates、无error；已有 `continuousStrokesKeepPublishingFramesAndAllowLaterEdits` 通过（3 passed，包括init/cleanup）。
- 工具预检先用3样本：默认4与合成256均通过。较早256试跑在生成第二块颜色的准备阶段读到旧白色快照；证据保留于 `pilot-256/run-1/test.txt`。工具修正为在计时外等待历史与显示快照像素后，重新预检通过；**不把测试夹具准备竞态当作项目代码修复，也不混入正式统计**。最初试跑可能生成Qt默认应用缓存；正式运行已明确关闭图形磁盘缓存并隔离QML缓存，未修改用户DrawVerse配置。
- 正式6个完整矩阵、3个无诊断对照：全部51/51，超时/失败0，trace溢出0；设置最终值、颜色、绘制/undo/redo均校验。没有依赖新像素帧作为参数操作的完成条件。
- 最终核验：原绘画入口 samples=600、frame_updates=339、presentations=355、error为空；专项回归3 passed/0 failed/0 skipped（包含init/cleanup）。绘画程序DPR=1.1，只用于契约冒烟，不与DPR=1的主测矩阵合并比较。
- 最终提交工具代码的诊断关闭模式再次重建 `drawverse_runtime` / `qt_transform_tests`，运行专项回归和原600样本入口；结果见下列最终核验数字。
- 未运行全量tools/check.py、未修复无关UI测试、未新增CI、未升级依赖或MSRV，也未处理Issue②/③。

### 分层结论与下一步

**已确认行为**：同色吸色/同值控件没有颜色或设置变更通知；异色、离散参数及压感布尔切换均产生真实变更。离散阶段每次变更都有后续持久化；连续阶段观察到防抖后的末尾工作。首次与正常重复分开保存，窗口实际使用硬件D3D11。

**有测量支持的热点**：256项下，异色后的GUI snapshotObject构造显著多于默认4项；该工作发生在后续持久化，不应归入setBrushColor同步时间。目录同步也随规模增长；A2没有新目录准备票据，所以不能归咎于Rust目录编译。后台保存调用的耗时随规模增加，但它与GUI并行，本次Qt job排队很短。没有证据支持把所有开销归为快照“字节编码”、某一个signal或Rust。

**尚未验证的假设**：真实图像笔尖/纹理与复杂预设是否将这些后续工作放大到明显卡顿；多文档偏好广播的影响；QML布局/其他通知在个别同步尾部中的占比；实体输入中参数变化、persistencePending与姿态回退是否会共同造成⑥抽搐。当前只有调用链与规模相关证据，未做逐项消融，不证明报告者卡顿的因果链，也不根据模型归因。

下一阶段最多两个修复候选（需独立任务验证，不在本阶段实施）：

1. **颜色专属持久化与执行目录失效的职责边界**：A2改变颜色而不改变可执行预设，却触发随256项增长的快照对象构造/目录同步；优先用真实库确认是否应只处理颜色相关状态。此为可定位候选，不是已经证实的Issue④根因。
2. **参数提交后的完整模型快照/目录准备成本**：离散参数和压力开关暴露连续拖动可能掩盖的末尾工作；先在真实预设下进一步拆分对象构造、编码和准备，再评估方案。不要以延长防抖、减通知或增加缓存替代原因验证。

未覆盖真实学生笔刷、图像资源/纹理、实体手绘板、跨机器分布、端到端输入/呈现延迟。上述合成结果不可外推成真实使用环境结论。本阶段完成基线即停止，不进入优化。

### 原始证据位置

`artifacts/issue-2a/`：`baseline/`（原提交无诊断冒烟）、`default/`（3次）、`presets-256/`（3次）、`perturbation-off/`（3次）、`final-regression/`、`environment.json`、`analysis.json`。各组有summary.json/summary.csv；各run含raw.json、Qt初始化test.txt、qt.log及计时外window.png。目录由.gitignore忽略，未提交构建产物、配置、资源或报告原始数据。上表已保留独立审阅所需摘要，不依赖本机日志才能理解结论。

### 审查收尾（2026-10-23）

收尾工具提交：`9f1173763f88cca9c4770c5188923e742c6a7b66`。产品仍基于 `7f5bd4c3acd507fc24069350a7a66a276b992976`，没有颜色路径优化、参数同步架构、防抖或通知行为修改。以下专项在该提交的相同工具源码树上运行；二进制编译时 revision 为收尾前 HEAD `dd22fa2`，冒烟 invocation 同时保留实际未提交差异摘要和二进制 SHA256。文档提交仅补证据，不代表重测历史矩阵。

| 收尾项 | 验证和结果 |
|---|---|
| 输出目录保护/参数 | 先校验 repeats 正整数、count≥2，再排他创建输出根目录；已存在则在任何写入前拒绝。Python 两项测试通过（含6组非法参数），递归比较旧文件字节、目录及文件 mtime_ns。旧版 repeats=0/-1 返回成功、重复调用覆盖 invocation 的失败证据保留。 |
| 独立拖动终值 | 可见原生 Release/D3D11，AMD 1002:1638，DPR=1；真实 QML 控件、合成16次移动/Release、目标8ms间隔。半径：此前保存3.5→起始13.5→目标308.5；流量和不透明度各为 .20→.38→.83。独立映射/量化 oracle、模型、控件、实际 INI 保存值三方一致，3字段均通过。以保存目标值和 pending=false 为完成证据，未用固定等待声称完成。没有发现终值回退。 |
| 记录器关闭 | 测试屏障分别暂停 Scope/point 于接纳前和接纳后：旧实现4个并发用例失败，出现提前导出和跨轮混入；修复后4个用例通过（Qt totals 6 passed含初始化/清理）。停止关闭 epoch 接纳，等待已接纳记录，冻结导出；新轮拒绝旧 epoch 候选；Scope/point 同一生命周期。关闭路径单次原子读取，无逐次锁/分配。 |
| 小型诊断开/关冒烟 | 各1进程，A0/A1/A2各3次，共18次尝试；各9/9完成、失败/超时/溢出均0，关闭时 trace 为空，绘画/撤销/重做/退出成功。实际 D3D11 初始化日志保留。这些小样本只证明功能，不据其 p95 估计性能或声称零扰动。 |
| 既有画布发布专项 | `continuousStrokesKeepPublishingFramesAndAllowLaterEdits` 原生 Windows 模式3 passed（含初始化/清理）。首次误用 offscreen 启动在测试日志生成前退出（0xC0000409），当前部署 platforms 仅 qwindows.dll；改用本任务原生模式通过，未修改产品或部署插件。 |

可复制入口（先按前文激活既有 MSVC/Qt 进程环境）：

```powershell
python tools/test_measure_brush_interaction.py
cmake --build build --target qt_interaction_trace_tests qt_brush_interaction_baseline qt_transform_tests -j 2
build/bin/Release/qt_interaction_trace_tests.exe
# 为每次终值专项准备全新的隔离目录；TEMP/TMP、QML_DISK_CACHE_PATH 也指入该目录
$env:QT_QPA_PLATFORM='windows'; $env:QSG_RHI_BACKEND='d3d11'; $env:QSG_RHI_DISABLE_DISK_CACHE='1'
$env:DRAWVERSE_INTERACTION_FINAL_REPORT="$PWD/artifacts/issue-2a/closure/final-values-new/final-values.json"
build/bin/Release/qt_brush_interaction_baseline.exe dragFinalValues
Remove-Item Env:DRAWVERSE_INTERACTION_FINAL_REPORT
python tools/measure_brush_interaction.py build/bin/Release/qt_brush_interaction_baseline.exe artifacts/issue-2a/closure/smoke-new --a2-only --trace --count 3 --repeats 1
build/bin/Release/qt_transform_tests.exe continuousStrokesKeepPublishingFramesAndAllowLaterEdits
```

滑块坐标依据 [Qt 6.8.3 Slider 实现](https://github.com/qt/qtdeclarative/blob/v6.8.3/src/quicktemplates/qquickslider.cpp)，半径 log1p/expm1 和直径步长依据仓库 MappedSlider，流量/不透明度按现有 .01 步长独立计算。专项没有改写原 A3 或已有表格。

新证据均在忽略目录 `artifacts/issue-2a/closure/`：runner-before/after.txt、trace-before/after.txt、final-values-1/final-values.json、smoke-on/off、frame-regression-native/test.txt、构建日志。原9进程/6,885场景样本没有重跑、覆盖或重新标注测量 SHA。旧表格继续描述旧工具下的采样；记录器原尾部边界现已证明不严格，不能保证旧轮次最后的并发尾部绝对完整，但没有证据表明原正式数据实际丢失，也不据此宣告整组失效。新关闭测试只建立新生命周期保证，不补造旧事件。原绘画基准入口与输出代码未修改，未运行无关全量检查。


## <a id="brush-library-switch-latency-validation"></a>大目录切换与起笔延迟验收

2026-10-21 选择缓存更新：同机相同448项真实窗口两轮各8次，软件基线总时长338/361ms、最长起笔16.024/14.988ms、最长GUI间隔38/31ms；修改后294/284ms、15.022/8.522ms、29/28ms。最长选择2.009/4.416ms到1.501/4.724ms仍有波动，不宣称选择本身稳定提速或用户原包卡顿已完全复现。

新增512项×三档工具隔离，验证20次选择不发预设/目录改变，完整偏好与执行目录仅selected及对应reset/profile选择改变，重开与真实参数编辑失效正确。该用例、两项隔离/跨文档回归、448项起笔、512项参数突发和真实笔刷行/预览/即时起笔共六项软件通过。D3D11的448项与即时起笔两项通过。完整Release、生成头检查通过，输出 `build/qt/bin/Release`；ABI1.74/state44不变，无新增GPU计算。缓存保留有界偏好对象，参数/资源/组织/上下文/restore均失效；后续多文档全量偏好广播及原包持续手感仍可优化。

2026-10-19，Windows Release。设计见[大目录切换与起笔延迟](../../brush/performance/brush-library-switch-latency-design.md)。

Qt 使用公开许可的148项ABR样本导入三次，含默认项共448项，真实Main窗口、后台执行和心跳计时；不是用户约32MB/400项的原包。

| 两轮各8次 | 修改前 | 修改后 |
| --- | --- | --- |
| 总时长 | 406/412ms | 330/331ms |
| 最长同步起笔调用 | 24.404/24.430ms | 14.267/13.403ms |
| 最长选择调用 | 1.530/4.323ms | 1.530/4.769ms |
| 最长GUI心跳间隔 | 35/38ms | 27/32ms |

切换本身没有稳定改善；本样本未复现严重卡顿。起笔减少重复JSON构造/解析；后台仅选择变更复用成功目录预设，资源量较大的原包收益仍待实机复核。

最小验证：Qt上述448项切换/真实起笔、3x148导入/滚动、整笔描边实际像素与新目录交换、闲置资源重新选择、512项参数连续修改、多文档创建/退出保存、重开重置与在途捕获，共7项通过。原生新增1项确认预设Arc相同、参数编辑重编译、无效选择与重复JSON字段拒绝、失败后恢复；原生既有66项含图片/来源回收及冷重建均通过。Release Qt构建和自动生成ABI头检查通过。

未跑全量check、实体设备、跨平台或GPU；用户原包的短时强卡顿尚不能宣称完全解决。
## 2026-10-21：本机 489 预设回传重建修复

从本机配置和资源复制到隔离目录，再由用例复制到临时目录运行 Main 窗口；没有修改原始 INI 或资源，数据未提交仓库。偏好原始 JSON 为 2039050 字节，489 个预设，资源目录约 78MB。每轮 16 次选择、间隔 180ms，GUI 心跳 2ms。

计时定位：select 本体约 5–8ms；修改前 `nativeBrushCatalog` GUI 回调约 350–410ms。三个预设的显式恒等 pressureDynamics 被 Qt 省略，每次准备回传均误触发完整 restore。修复后后台先比较相同票据的不可变输入，语义等价时不向 GUI 发起恢复；直接 applyNativeCatalog 也使用同一规则。

| 同机重复切换第二轮 | 修改前 | 最终修改后 |
| --- | --- | --- |
| D3D11 最长 GUI 心跳间隔 | 389ms；带诊断复测 413ms | 60ms |
| 软件最终复测最长 GUI 心跳间隔 | 未测原版软件对应值 | 62ms |
| D3D11 最长 select 调用 | 6.675ms | 7.413ms |
| 每轮整库变化信号 | 每次原生回传触发 restore | 0（断言通过） |

该结果解决已复现的数百毫秒回传重建，不代表所有切换都已达到单帧。最终两轮第一轮仍观察到约 836–843ms 的心跳间隔，包含启动后冷路径；未定位并修复这一剩余停顿，不用第二轮结果替代它。

确定性 `nativeIdentityPressureDoesNotRebuildBrushRows`：schema5/6/44 的默认曲线及关闭的不透明度控制不改变快照、不发设置/目录/预览变化；低版本非法曲线拒绝，真实 minimum 修改仍恢复，未知字段失败保持原快照。软件与 D3D11 各通过。

软件与 D3D11 各新增2项（含手动实机数据探针）及共享4项通过：三档隔离缓存、原生同步与非法状态、跨文档隔离工具、目录多选保持。完整 Windows Release/生成头检查通过，`build/qt/bin/Release/drawverse.exe` 已更新；ABI1.74/state44/行为与文件格式保持，无新增 GPU 计算。四 ABI 已在本轮资源预算修复中顺序通过，未为纯 Qt 修改重复执行。

手动探针：设置 `DRAWVERSE_BRUSH_REPRO_SETTINGS` 为 INI 路径，同级提供 `brush-resources`，运行 `qt_workflow_tests liveBrushSelectionWithLargePreferences`；没有环境变量时跳过。原生状态与 Qt 比较只读且在后台使用不可变副本；实际差异、失败和陈旧票据保护保持。

尚待：首次加载/冷资源、其他复杂预览、多文档全量偏好广播及实体连续切换；历史热缓存改造、全量和跨平台未完成。

### 2026-10-21 多文档选择增量恢复

- 新用例 sharedSelectionRestoreKeepsValidatedRowsAndToolProfiles：512 预设、三档隔离各六次接收；零目录重建/持久化反馈，完整快照一致，多选保留。非法 selected 和尾部非法参数均原子拒绝，真实半径修改完整恢复，其他工具参数保持。
- 软件与 D3D11 均运行新用例及四个既有选择/隔离/原生默认压力回归，均通过。
- 手工响应探针复制用户 489 预设/资源，真实 Main 窗口中新增第二文档并通过 DocumentManager 广播；接收目录重建为零。D3D11 单文档热轮最长 GUI 间隔 54ms，两文档轮 189ms，首次轮 776ms。该数据仍显示停顿，不可称全部切换流畅；软件后端对应为 58ms/154ms/784ms。两后端新项、四共享回归及真实窗口探针各六项通过。没有同场景旧版双文档时延基线。
- Release 主程序和 qt_workflow_tests 构建成功，生成头检查通过。无 ABI/state/VBR 改动。历史热恢复、首次冷路径、不同工具上下文广播和完整 8K/16K 处理验收仍待。


### 2026-10-21 预设数组编码复用

诊断（临时插桩已移除）：489 项约 2MB 偏好每次 GUI snapshot 编码约 36–53ms，接收端选择恢复约 86–96ms，包含一次无用的旧快照序列化。新增内部数组编码缓存、分离对象刷新；保持相同 JSON 字节格式。

| 同机窗口探针最长 GUI 心跳间隔 | 前次提交 | 本次 |
| --- | --- | --- |
| D3D11 单文档热轮 | 54ms | 17ms |
| D3D11 双文档轮 | 189ms | 58ms；单独进程复测 57ms |
| 软件单文档热轮 | 58ms | 17ms |
| 软件双文档轮 | 154ms | 66ms |

该指标是 2ms 心跳记录的最长事件循环间隔，不是端到端点击响应或实体输入延迟。首次轮含初始化：软件 540ms，D3D11 独立复测 541ms；整组回归中首次 D3D11 曾记录 2989ms，尚未定位该尖峰，不能称冷路径解决或保证持续时延。

512 预设三档隔离的 20 次选择加快照/执行目录总时间：前次 D3D11 120.999/214.212/218.739ms，本次 6.368/14.889/11.229ms。六次共享恢复总时间 62.144/137.801/142.834ms 到 14.655/44.259/38.894ms。为单机样本，不能外推所有资源包。

增强三档快照用例，要求输出与 QJsonDocument Compact 字节完全相同，真实参数编辑后编码更新且重开正确。该项、共享选择、恒等压力回传、隔离工具原生同步与非法输入原子性、跨文档工具保持、多选目录回传和真实 489 项窗口探针共七项，在软件/D3D11 各通过（含初始化清理各报告 9 passed）；D3D11 真实窗口另一次独立复测通过。接收目录重建仍为零。

完整 Release 主程序和测试构建、生成头检查、git diff --check 通过；输出 build/qt/bin/Release/drawverse.exe。纯 Qt 改动，无 ABI/state/VBR 或 GPU 计算变化；未重复四 ABI、全量 check、跨平台或实体输入验收。首次冷加载、跨工具全量恢复和其他长任务预算迁移仍待。


### 2026-10-21 已验证来源与跨工具选择同步

新增 sharedSelectionAcrossToolContextsKeepsProfilesAndPreviews：512 项、三档隔离、三个接收工具，每组发送方轮换三种工具并进行六次选择；与字节完整恢复再切本地工具的参考结果逐次精确比较。接收目录重建/保存反馈为零、已有预览保持，参数或颜色变化不能走快路径且失败不改接收状态。原生客户端回归增加来源与广播字节不符的非法输入，确认仍原子拒绝；真实参数编辑保持完整恢复。

手动 489 项 Main 窗口探针新增不同工具的两档隔离；通过 DocumentManager 实际广播，保持接收文档橡皮工具和隔离语义、零目录重建。配置和资源仅使用隔离副本，没有提交私人数据。

| 最长 GUI 心跳间隔 | 上轮 | 本轮软件 | 本轮 D3D11 |
| --- | --- | --- | --- |
| 单文档热轮 | 17ms | 18ms | 20ms |
| 同工具双文档 | 软件66ms / D3D11 57–58ms | 16ms | 24ms（本轮先前复测17ms） |
| 不同工具，尺寸等三参数隔离 | 无同场景旧窗口基线 | 37ms | 37ms |
| 不同工具，完整隔离 | 无同场景旧窗口基线 | 19ms | 19ms |

以上是 2ms 心跳的事件循环最长间隔，不是实体点击端到端时延。软件首次轮 666ms，D3D11 最终628ms（先前766ms）；首次冷加载仍未完成。512 项隔离模式1/2的六次恢复累计：软件完整参考304–376ms，复用约7.4–8.9ms；包含不同工具轮换，不代表单次UI响应。


最终八项（新增跨工具对照、既有共享选择、三档快照、恒等压力、隔离原生/非法状态、跨文档工具、原生多选、真实窗口）在软件/D3D11 各通过，含初始化清理各10 passed，无跳过。D3D11 隔离模式1/2六次恢复累计参考311–383ms，复用约7.9–8.7ms，均为Qt方法累计时间，不是UI端到端时延。

完整 Windows Release 主程序和最终测试构建、生成头检查、git diff --check 通过，输出 build/qt/bin/Release/drawverse.exe。仅 Qt 广播与模型复用改动，ABI1.74/state44/VBR、GPU路径保持；本轮未重复四 ABI、Rust 测试、全量 check、跨平台或实体持续输入。首次冷加载、真实参数更改后的完整恢复及其他长任务迁移仍待。


2026-10-21 共享工具上下文缓存：新增 sharedToolContextUpdatesCachedPreferencesWithoutCatalogWork，在已有快照和执行目录的情况下切换1/2/0/2/1/0，逐次验证偏好context及重开工具正确、执行目录字节不变、零设置/目录/持久化通知。软件该项、原生隔离恢复、三档跨工具对照及真实489项窗口四项通过，完整Release/生成头检查通过。新增原始偏好完整恢复五次中位计时348705us，作为随后冷加载专项基线；该指标不含预览、显示与原生资源准备。真实窗口首次仍784ms；同时后台Clippy诊断，不将本轮心跳计时作为性能改善依据。纯Qt修复，无ABI/state/VBR改变。


### 2026-10-21 完整恢复的请求内解析复用

fullPreferenceRestoreReusesRowsWithoutSkippingRoleValidation 验证压力非默认、三个工具参数和混合保留、完整快照相等；六类失败分别覆盖相同行低schema、缓存ID重复、尾部非法半径、非法selected、非法双笔刷编辑元数据和非法reset基线，失败均不改快照/通知。合法不同编辑器元数据在行复用后独立应用。

新增项及共享上下文缓存、三工具对照、隔离原生恢复、共享选择、多档快照、跨文档本地工具、恒等压力和真实窗口共九项在软件/D3D11各通过，含初始化清理各11 passed。完整Release/生成头检查与git diff --check通过，输出 build/qt/bin/Release/drawverse.exe；无ABI1.74/state44/VBR/GPU变更。

同机489项约2MB原始偏好，五次新建BrushLibrary完整恢复中位：修改前348.705ms，修改后软件264.598ms、D3D11进程247.736ms；这是CPU模型恢复，不含原生资源准备/显示/文件冷IO。缓存只存活于本次恢复，不长期记住外部输入。

真实Main窗口首次轮软件604ms、D3D11 528ms；热轮均18ms，同工具双文档16/18ms，跨工具两隔离档软件40/22ms、D3D11 34/17ms，均为最长GUI心跳间隔、零目录重建。首次成本仍明显，不能称启动或全部冷路径已完成。未跑全量check、跨平台和实体持续输入。


### 2026-10-21 state45 等价目录回归

新复刻描边使原生状态可能为45，Qt applyNativeCatalog接受45，但 equivalentCatalogState仍拒绝>44，导致已规范化的相同回传也重建。真实489预设/2039050字节配置隔离副本复现：选择同步约3–7ms，之后可反复全目录恢复；双文档16次选择中接收方重建16次、GUI最大间隔868ms。另次调试热轮也出现8次目录广播。仅恢复合法45的原等价检查，不放宽字段校验、f32语义或未知未来版本。

确定性nativeIdentityPressureDoesNotRebuildBrushRows软件/D3D11通过：5/6/44/45合法恒等笔压不重建/不通知；46与非法低版本拒绝，非默认真实曲线仍更新。真实liveBrushSelectionWithLargePreferences两后端通过，单文档两轮、双文档及两种跨工具隔离共80次选择，接收方目录重建均0，工具隔离选择规则保持。

软件：单文档首轮最长间隔374ms、热轮16ms；双文档17ms，跨工具两档36/17ms。D3D11：首轮367ms、热轮23ms，双文档18ms，跨工具17/18ms。调用select本身软件最长5.1–7.1ms、硬件5.2–7.7ms。完整冷restore中位168/179ms。日志 artifacts/brush-state45-{software,d3d11}.txt；旧失败日志batch-brush-probe.txt、brush-restore-debug.txt。计时为本机单次观察，旧探针期间另有编译负载，不能把最大间隔直接当通用端到端提升倍数。

完整Release构建通过，标准build/qt/bin/Release/drawverse.exe更新。当前热路径回归修复；首次冷资源/配置准备仍有数百毫秒间隔，P1不标为全部完成。ABI/state/VBR与准备票据未改，未跑全量或跨平台。

### 启动配置后台准备验收

preparePreferences 在 BackendWorker 校验并预编码完整配置，GUI 仅应用不可变结果；共享偏好已更新时重新后台准备，关闭后丢弃。不合法候选不改变模型，旧同步restore路径保留。新增跨线程准备测试覆盖三工具配置/混合、颜色、光标参数、默认配置、非法晚尾profile与非法JSON失败不变；与完整恢复、重开隔离、真实489项80次切换、欢迎/关闭/拖动/state45共11行，两后端均通过。共享分类/笔刷窗口/80层异步首开各3项两后端通过，无QML或创建残留警告。

489项同机五次中位：完整同步恢复软件187.095ms、D3D11进程177.729ms；准备后GUI应用0.171/0.177ms。真实首轮最长心跳仍469/361ms、热轮19/17ms、双文档17/18ms且重建0；前者包含其他首次显示工作，不能称P1全完成或用数据应用耗时替代端到端延迟。临时事件探针定位首次QML实例化仍有独立阻塞，已移除探针。将全部笔刷面板改为异步的候选影响原即时控件访问且未充分验收，已撤回，没有放宽原断言。保留日志cold-event-probe、cold-prepared-probe、cold-panels-probe及cold-ui-software中的失败；最终证据artifacts/cold-revised-{software,d3d11}.txt与cold-revised-ui-{software,d3d11}.txt。

完整Windows Release/生成头与diff检查通过，标准drawverse.exe已更新；纯Qt配置准备，无ABI/state/VBR/GPU算子变化。未跑全量、跨平台或实体持续输入，首次QML/资源与持续手感仍待。

### 隔离工具内存切换与预览缓存（2026-10-21）

512预设、同机30次工具上下文切换：完整隔离旧207.502ms→软件13.463ms / D3D11进程13.192ms；仅大小/透明度/流量旧9.414ms→10.143/10.160ms，未声称该档计算更快。计时仅 `BrushLibrary::setToolContext` 内存操作，不含持久化序列化、核心回传、GUI到屏幕延迟。两档现在均不触发目录重建。

基线新测试真实失败：已有主体缓存在切换到其他形状再切回后丢失。首版修复仍失败，原因是相同形状的空当前图覆盖目标缓存；已改为优先非空有效图。最终两档通过并保留原参数隔离、目标未缓存时请求新图的语义。

新增 `isolatedToolSwitchRetainsPreviewJobsWithoutRebuildingCatalog` 软件4行/D3D11含输入批次9行；原参数隔离、完整恢复/失败原子性、真实客户端绘画/橡皮像素与设置重开、512项共享/跨工具同步五项在软件/D3D11各7行通过，无QML警告。日志 `artifacts/isolation-switch-final-*.txt`。完整Release/生成头通过 `artifacts/isolation-switch-final-build.txt`，产物 `build/bin/Release/drawverse.exe`；ABI1.78/state45不变。工具独立所选笔刷、首次资源、快照编码与实体持续手感未完成。

### 三工具独立选择与旧偏好迁移（2026-10-21）

- 新 `eachBrushToolRemembersSelectionInEveryIsolationMode` 三档，真实PaintCoreClient刷/擦/涂抹各选不同预设、反复工具切换、完整snapshot恢复、跨隔离级别保留、缺失ID拒绝且原状态不变、旧version1迁移、落盘关闭和重新打开后逐工具核对。
- 既有 mode1 用例按新需求改为橡皮保留自己的压力圆笔（radius30），不再继承画笔选择的细线圆笔；既有512项选择快照字节对照增加三项身份补丁，目录/参数数组保持精确对照。未删除像素、隔离、失败原子性或同步断言。
- 软件与D3D11本轮输入/编辑/隔离合并批次各12行通过；原七项共享/参数/真实客户端像素与持久化回归软件9行，原真实跨文档单独3行；D3D11合并八项10行通过，无QML警告。日志 `artifacts/tool-selection-{final-software,d3d11,shared-software,shared-d3d11,crossdoc-software}.txt`。
- 完整Release和生成头构建 `artifacts/tool-selection-release.txt` 通过，产物 `build/bin/Release/drawverse.exe`。无Rust/ABI/state/VBR修改；仅Qt toolIsolation子结构version2。新独立选择功能已完成，未据此宣称端到端切换延迟、实体压感、所有停刷原因、P1/H1/T2或选区Delete/Copy已完成。


### 隔离快照编码与真实跨文档切换（2026-10-22）

512项、30次切换连同每次偏好与执行目录编码，基线部分隔离711.802ms / 完整隔离738.441ms；最终软件49.261/29.250ms，D3D11进程47.906/27.867ms。输出总字节分别15589623/15587540，与基线一致。该指标是内存模型及序列化工作，不是端到端UI响应。新两档用例每次切换后强制完整重建并逐字节比较；同步selection订阅、重开参数与真实修改后再次切换也通过。三工具独立选择及预览复用合并两后端各9行，日志brush-snapshot-after-{software,d3d11}.txt。

真实489项配置副本新增18次刷/擦/涂抹切换：首版部分隔离跨文档出现1次整库恢复，最长GUI心跳227ms，测试失败而未删除断言。定位为闲置profile旧共享输入被当成修改；按有效参数修复后两个隔离档、两文档目录重建均0。软件部分/完整隔离最大调用11.094/7.220ms，最长GUI间隔24/29ms；D3D11最大调用9.951/7.070ms，GUI间隔20/19ms。真实探针两后端各3行通过，软件首轮55ms、硬件首轮478ms，首次资源问题仍存在；非实体笔输入或稳定帧时保证。日志brush-snapshot-live-{software,d3d11}.txt。

新增部分隔离旧共享输入回归与原六项共享、隔离、失败原子性、持久化两后端各9行通过，真实共享修改仍拒绝快路径。完整Release及生成头构建brush-snapshot-release.txt通过，四ABI消费者通过，diff检查通过，标准build/bin/Release/drawverse.exe更新。ABI1.79/state45/behavior37/VBR1.0保持；没有新增GPU计算。P1首次QML/资源、复杂T2、H1会话字段引用、实体手绘板冻结和压感仍未结项。


## <a id="brush-image-tip-performance-validation"></a>非完全覆盖图片笔尖性能验收

2026-10-18，Windows CPU。对应[设计](../../brush/performance/brush-image-tip-performance-design.md)。

- `cargo run --manifest-path core/Cargo.toml -p paint-core --example brush_image_tip_performance --release --locked` 三次摘要一致，RGBA摘要 `2366978002773`，中位数约3.34秒。
- 同机程序笔尖对照约2.37秒，说明剩余主要成本在软边图片覆盖采样，而非历史/调度。
- 同一输入下图片笔尖的真实像素、孔洞、选区/蒙版和历史回归沿用既有 `brush_texture`、`brush_dual` 与 `paint-io` 用例。
- Windows Release、ABI 和严格 Clippy 通过。

图片笔尖仍慢于程序笔尖；未做 Photoshop 逐像素对照、设备延迟、跨平台或 GPU 验收。


## <a id="brush-large-dense-performance-validation"></a>大笔刷密集笔触性能验收

2026-10-18，Windows，对应[设计](../../brush/performance/brush-large-dense-performance-design.md)。本阶段增加完全覆盖像素跳过，覆盖普通画笔、硬橡皮、纹理、图片笔尖和灰度双笔刷；无ABI/state/VBR变化。

基准命令：`cargo run --manifest-path core/Cargo.toml -p paint-core --example brush_large_dense_performance --release --locked`。2048×2048画布，硬圆半径128，1%直径间距，240个8px输入，普通混合/整笔opacity1，3次中位数，含真实起笔、绘画、End及单历史，不含Qt视口。优化前中位数约1,333,746µs，优化后约365,547µs（另一次优化后运行约335,477µs）；最终RGBA摘要均为`2501345514932`，三次运行一致。该结果只代表此CPU固定输入，不宣称所有笔刷或实体设备达到同等倍率。

2026-10-18 Windows用户实机复核：笔刷直径约130px、间距1%时，DrawVerse与Photoshop都出现卡顿；DrawVerse在纯CPU路径下比同场景Photoshop更流畅。用户据此确认普通大笔刷/小间隔性能通过。此结论只覆盖普通绘画路径，不代表湿混、软边或非完全覆盖图片笔尖、实体输入专项优化已经完成。

- `paint-core --test brush_opaque_repeat` 3项通过：同位置重复不透明画笔、橡皮和全不透明纹理印章均与单个印章像素/历史一致。
- `brush_texture` 7项、`brush_opacity` 7项、`document` 28项、`paging` 3项、`brush_dual` 9项及速度/切向/距离动态测试通过，覆盖纹理孔洞、图片、低不透明度、压力、蒙版、选区、分页、失败回滚和复杂笔刷路径。
- `cargo fmt --all -- --check`和严格Clippy通过；没有运行全量`tools/check.py`。
- 未改变随机、湿混、彩色双笔刷、涂抹、混合模式、起收笔、设备输入或GPU；纹理/图片和灰度双笔刷只跳过已达到完全覆盖的像素；实体数位板/Qt呈现延迟仍由用户验收。

证据：`artifacts/brush-large-dense-after.log`；优化前输出见本阶段命令记录。工作区不新增ABI/格式版本，跨平台未验收。
