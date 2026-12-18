# 文档验收汇总

本文合并自原 `docs/validations/document/` 下的 6 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [大笔触历史存储验收](#history-storage-validation)
- [真实历史标签验收（2026-10-10）](#history-labels-validation)
- [文档分页验收（2026-10-08，Windows）](#document-paging-validation)
- [多文档工作区与面板列验收（2026-10-09）](#document-workspace-validation)
- [文件 IO / 工作区 v2 验收](#io-validation)
- [暂存盘设置与残留清扫验收](#storage-settings-validation)


## <a id="history-storage-validation"></a>大笔触历史存储验收

### 2026-10-21：长任务共享结果历史扩展

变换、整图翻转、栅格化和油漆桶复用已完成液化的 PagePool 结果引用。LayerEdit 保留图层及置入源瓦片身份，选区按实际保留的遮罩、点和索引计账。未托管、跨池或元数据超预算保留编码后备，小命令仍 Inline。测试发现常量遮罩的压缩文本远小于真实内存，已改为不序列化的保守内存计账并补回归。

验证结果（Windows x64）：

- 核心 result_history 六项通过、两项手工基准默认忽略；历史存储五项、直接历史三项、进度一项、公开变换七项和原生 deferred_transform_packets 三项通过。覆盖热引用身份、低驻留预算实际冷读、选区保持、redo 分支丢弃、置入源恢复，以及损坏 backing 后 undo/redo 的像素/历史/修订不变。
- 显式运行新的 Release 基准：600块原始及结果瓦片，共75MiB逻辑像素，64MiB历史预算、4096驻留瓦片。编码准备271.691ms、结果引用准备0.111ms；五次热物化中位275.930ms与0.129ms，引用身份保持。只测核心历史物化，不包含文档应用、actor、GUI显示或冷磁盘读取。
- 软件和D3D11各九行真实Qt用例通过：4K选区变换五行、长任务进度一行、直接历史选择一行、整图翻转一行、油漆桶一行；没有QML警告。这些用例不等于75MiB历史界面响应基准。
- paint-core/paint-ffi全部目标严格Clippy、格式、生成头、四组C/C++静态/动态ABI检查及完整Windows Release通过。ABI1.75/state45/behavior37/VBR1.0保持，无新增GPU算子；标准 build/qt/bin/Release/drawverse.exe 更新于17:16。

本机证据：artifacts/shared-results-{core-final,unit,public,native,clippy,perf,release-build,abi}.txt，以及 shared-results-{qt,workflow,bucket}-{software,d3d11}.txt。未运行全量测试、跨平台或实体持续输入；液化会话字段历史、其他命令类型、冷读取时延及完整8K/16K负载仍待。暂存容量和IO失败保护继续生效。

### 2026-10-08：原始编码历史验收

2026-10-08，Windows 11 x64 / Rust 1.99.0 MSVC release / Qt 6.8.3。ABI 保持 1.2.0，生成头无漂移，常用 build/qt 启动目录已更新。

移除的是 dab 中按整笔 touched tiles 预测 64MiB 历史后直接回滚的门槛，不是隐藏错误。小命令保留 Arc 快照；大命令采用 RGBA32F 位模式无损编码（游程或原始瓦片），超内存限额时写独占临时文件。保留磁盘历史限额 4GiB、最多 100 命令；超过预算淘汰最旧记录。临时文件使用系统临时目录，正常淘汰/退出自动删除。

全画布 release 基准一笔覆盖 1536×1536 的 576 个瓦片，每个像素 alpha=1，触碰数量超过旧门槛。撤销清空全部瓦片，重做逐像素位模式与原快照一致。

| 实测项 | 结果 |
|---|---:|
| 576 瓦片涂画耗时 | 266.848 ms |
| 收笔编码/提交历史 | 4.340 ms |
| 当前历史计账内存 | 517033 字节，约 505KiB |
| 此规则颜色场景的磁盘历史 | 0 字节（压缩已足够） |
| 整笔撤销 / 重做 | 15.789 / 15.460 ms |

这是 release 内核同步基准，使用 spacing=1 的固定圆笔网格，不代表真实数位板所有负载的耗时。Qt Test 另外通过 PaintCoreClient/C ABI 连续绘制同样的全画布网格（UI 原有 spacing=.15），验证不报错误、主线程提交不等待整笔编码、撤销/重做与最终帧正确。

复杂随机颜色场景测试使用小内存预算强制实际写入临时磁盘文件，验证大笔触、删除层、取消、undo/redo、丢弃 redo 分支和命令淘汰；存储往返保持每个 float 通道 bit 相同。错误注入验证写失败保留旧历史并回滚当前事务；截断/损坏 backing 后 undo 和 redo 均不改变画面、修订或历史栈。磁盘配额淘汰只删除最旧命令文件，释放历史自动清理文件。

完整 python tools/check.py 通过：96 个 Rust 测试；Qt Test 11 个功能项（连同初始化/清理共 13 项）；两倍 DPI、C11/C++20 static/shared 四组 ABI，fmt、clippy -D warnings、文档测试与生成头检查通过。新增 history_bench 示例另经 clippy 全目标检查和实际运行。build/qt 再构建并通过同样六组 CTest。

绘画性能复测维持上一轮改善：同一原生 QML 窗口、DPR 1.5、1529×1019 物理帧、600 点压感输入，累计进程 CPU 时间 390.625ms，画面更新间隔 p95=17ms，收笔追赶=16ms，错误为空。上一轮修复后为 CPU 406.25ms / p95 17ms，未出现可见回退。1800×1200 内核 120 帧基准平均 4.947ms / p95 5.265ms。基准没有与编译或其他测试并行运行，不承诺所有设备/复杂画布的帧率。

```sh
# 已激活平台编译器、Rust、Qt/CMake 的项目根目录
python tools/check.py
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
cargo run --manifest-path core/Cargo.toml -p paint-core --example history_bench --release --locked
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/history-painting-ui.json
./build/qt/bin/Release/drawverse.exe
```

本机记录：artifacts/history-check.log、history-native-tests.log、history-fill-bench.txt、history-painting-ui.json、history-painting-render.txt。这些文件为忽略的本机验证输出。

边界：live 文档仍默认 4096 个瓦片（约 256MiB 像素）且历史解码/进行中 before 会暂占额外 RAM，外部快照也需及时释放。256MiB live 容量对应单层完全填满约 4096×4096，多图层共享预算；并非百万尺寸文档能无限填满。更大真实文档下一步需要瓦片分页/加载调度和可配置暂存盘。磁盘满/权限失败仍会返回明确 IO 错误，内核先保护完整旧状态；异常终止后的临时文件清扫尚待完善。当前历史为会话内易失数据，不提供崩溃恢复。

### 2026-10-21 翻转名称及共享冷页历史恢复

图像菜单及自由变换纯水平/垂直反射分别记录kind39/40和中文名称，局部历史按相邻确认几何、永久历史按初末几何判断；复合变化保持自由变换。ABI1.76添加常量，DTO及state45/VBR不变，Qt最低1.76。

共享Inline/Paged历史先按Tile身份去重，冷页仅校验原编码checksum，不解码、不触碰LRU；恢复只换不可变引用，显示时再按需读取。保持两侧错误校验与失败原子性。新测试验证同一冷页在before/after只验证一次、验证不加载/淘汰像素、后续实际读取和损坏拒绝。既有桶历史失败测试仍注入不再使用的独立编码写入，改为1块驻留时注入真实PagePool写失败，像素/修订/历史回滚及恢复undo/redo保持。

固定1024密集图、256瓦片、驻留16、5次中位数，六次历史往返核心368.722→214.985ms。磁盘后备处于OS热缓存，仍有完整校验IO，不含GUI/显示或冷盘时间，不承诺任意大图瞬时切换。日志artifacts/flip-history-{before,after}.txt。

Release核心单元192通过、4手工项忽略、1项耗时mix测试过滤；公开paging3/history_storage3/transform7/liquify11通过（液化1既有手工项忽略），原生整图翻转及变换各1，严格Clippy/fmt/生成头通过。实际Qt图像/自由变换×水平/垂直四行，均反复直接历史恢复精确像素；4K选区变换五行及结束工具快捷键一行，软件/D3D11各10行通过。四ABI及完整标准Release通过，build/bin/Release/drawverse.exe更新。

首次Debug宽范围单元运行发现上述旧桶断言及新冷页测试在把受损页读热后的测试顺序错误；均修正并在Release回归通过。Debug耗时mix用例主动停止，未称全量通过。最终日志artifacts/flip-history-core-release.txt、flip-history-public.txt、flip-history-native.txt、flip-history-transform-native.txt、flip-history-final-{software,d3d11}.txt、flip-history-abi.txt及final-build/clippy/header-check。未跑跨平台、实体连续时延及16K整图。


### 2026-10-22 单次跳转复用冷页校验

新增4项覆盖：两个独立结果命令共享冷页只读取一次且不改变驻留数，下次请求重新读取并拒绝损坏；临时身份表满时仍校验/拒绝损坏；真实512px密集层四次局部清除形成分页结果，六次直接往返与逐步undo/redo逐瓦片相同且保留redo；成功往返后损坏冷页，下次跳转失败完整回滚引用/选区/修订/dirty/历史。

Release同机样本，驻留1瓦片、64块密集源、四条共享结果、六次跳转：独立逐步校验1554次读/141.698ms，单请求共享402次读/37.146ms。这里只是核心恢复和OS热后备文件，非真实UI/物理冷盘，不代表8K/16K时延。`artifacts/history-transaction-release-core.txt`。Debug同样读取数，计时不用于产品结论。

Release history定向65通过/4手工忽略（过滤已知mix性能项），公开history_storage3/paging3、原生历史元数据1、严格Clippy/fmt通过。首次Debug宽匹配误包含已知耗时mix用例，核对本人进程路径/PID/参数后停止，仅以上最终定向结果为验收，未声称全量通过。日志 `history-transaction-{core,travel,shared-final,public,native,clippy}.txt`。软件/D3D11直接历史三作用域及翻转四行、选区复制清除、鼠标/笔编辑结束回归通过，完整Release/四ABI/生成头通过；后端与构建日志 `history-transaction-{software,d3d11,workflow-software,workflow-d3d11,release,abi}.txt`。标准产物build/bin/Release/drawverse.exe；ABI1.79/state45不变。会话字段引用、Encoded恢复与真实冷盘/首次显示继续H1待办。


### 2026-10-30：统一共享结果存储入口

本地 PhotoCraft ops/history_select_cmds 只读参考，未复制代码。实现范围和架构取舍见
`docs/document/history-storage-design.md` 同日节。结构命令仍走既有编码；本轮不是全快照迁移。

- `cargo test --manifest-path core/Cargo.toml -p paint-core --release --locked --lib history`：88通过、5原忽略、163过滤，日志 `build/history-shared-core-validation.log`。
- 新增 shared_stroke_history_tests 两项：100次小笔触在最低历史预算保留、跳转与分支正确；画笔/橡皮拒绝历史编码写入时仍成功，重做复用 Arc 身份。
- history_storage/paging/storage 集成：3+3+2通过；公开 async_session/history_select_api：1通过。
- paint-core all-targets 严格 Clippy、fmt、diff whitespace、生成头及四ABI检查通过。
- 原编码故障注入测试改为显式选择编码后备，保留写失败/损坏回滚断言；原驻留/冷页损坏测试跟随新的 Paged 路径继续检验。

已有 history_bench，Release同工作树改动前：1536²/576瓦片，commit 6.615ms、undo 18.316ms、redo 14.258ms，历史内存18577字节。
最终复测：commit 6.205ms、undo 0.240ms、redo 0.123ms，历史元数据308864字节；首轮实现另测undo/redo 0.171/0.087ms。
基线单进程，最终构建存在并发负载；仅核心调用、OS缓存条件，不是屏幕延迟、PhotoCraft配对或冷物理磁盘结论。
引用表高于该易压缩例的旧历史体积；像素驻留和冷备份归PagePool预算，不是全进程内存上限。

初始回归因旧“必须Encoded/Inline”的后端断言及故障测试未显式选编码而失败；调整测试前提后原像素/回滚断言通过。
首次Release UI构建缺MSVC include环境而C1083 type_traits失败，已改用VsDevCmd环境重建。
未跑总check，未新增实体输入性能结论。

标准 `build/bin/Release/drawverse.exe` 已重新链接并部署，独立profile的实际D3D11 `--preview` 三笔绘画流程退出0，生成 `build/history-review-smoke.png`；此流程不是历史响应性能量测。

重建 qt_ui_tests 后，`textFieldsKeepSpaceAndHistorySelectsDirectly` 在 offscreen/software 和实际D3D11各通过1功能（各含初始化/清理共3通过），日志 `build/history-ui-software.log` / `build/history-ui-d3d11.log`；验证四笔历史点击回到0、直接恢复4、每次revision仅+1、无中间深度发布及redo保留。软件行有既有字体FT_New_Face调试输出，功能通过。


### 2026-10-30：实际原图历史与显示成本分离

用户4096×2160PNG的核心完整像素往返校验、驻留4096/8192对照，以及真实D3D11历史节点采用、
近期源传输/GPU缓存复用和旋转尺寸交接，统一见
`docs/validations/platform.md#general-gpu-composition-validation` 的“实际4K历史往返缓存与尺寸交接”。
核心冷页校验与显示瓦片重新上传是不同开销；本轮未提高默认驻留预算或跳过损坏校验。


## <a id="history-labels-validation"></a>真实历史标签验收（2026-10-10）

设计见 [history-labels-design.md](../document/history-labels-design.md)。ABI 1.10 提供 16 字节 PaintHistoryEntry 及 exact-publication 查询；历史列表共用 PanelContent，显示真实操作名称和工具图标。20ms 逐条跳转保持。

Rust 的 StoredCommand 在 Inline/Encoded 命令旁保存小型 HistoryAction 元数据，不改变磁盘像素命令格式。画笔和橡皮在笔触提交时记录；全选、矩形/椭圆选区、取消/反选与图层外观/结构记录按已提交操作分类。无变化、失败与取消不生成假记录。撤销和重做移动同一记录；新分支移除被替代的重做。历史数量/内存/磁盘上限裁剪最旧项时标记原始边界不可达。

深度 0 在原始边界可达时显示“初始状态”，裁剪后为 TRUNCATED，QML 不显示该边界。其余条目使用真实深度，点击后按原有逐条方式前进/回退。后台从同一 publication 枚举历史元数据，GUI 不读取 Rust 模型或磁盘像素。

验证结果：

- Rust 150 笔、3 条保留上限和真实编码历史，检查裁剪标记、画笔/橡皮标签、撤销重做与新分支；磁盘配额裁剪测试保留正确的擦除元数据。
- FFI 检查 16 字节布局、depth 偏移 8、画笔/全选/橡皮序列、旧发布 BUSY、越界 NOT_FOUND 和失败清零；C11/C++20 的 static/shared 实际调用新增查询。
- Qt 绘制 150 笔后，保留条目中不再存在初始状态，名称/图标正确；全选、擦除、撤销、重做和点击历史记录对应真实深度，无 QML 警告。
- 完整 python tools/check.py 通过：Rust fmt/clippy/tests、生成头严格字节检查、真实 Git 检出构建、4 项 C ABI、66 项普通 Qt 与 37 项两倍 DPI；6 个 CTest 全通过，64.36s。日志 artifacts/history-labels-final-check.log。
- Windows 原生专项 4 个槽加初始化/清理共 6 项通过，11.403s；覆盖真实历史列表、悬停混合预览、颜色交换与数位板事件轮廓。日志 artifacts/history-labels-native.txt。另检查原生工作区截图 artifacts/refined-ui.main.png，标签间距/背景、详情栏、HSB 箭头与共享深色控件正确。

验证环境 Qt 6.8.3 / MSVC 2022 / Windows 11。独立文档重开使用新历史；既有逐条回放、画布像素、文件格式与撤销语义保持。

### 2026-10-21 翻转名称及共享冷页历史恢复

图像菜单及自由变换纯水平/垂直反射分别记录kind39/40和中文名称，局部历史按相邻确认几何、永久历史按初末几何判断；复合变化保持自由变换。ABI1.76添加常量，DTO及state45/VBR不变，Qt最低1.76。

共享Inline/Paged历史先按Tile身份去重，冷页仅校验原编码checksum，不解码、不触碰LRU；恢复只换不可变引用，显示时再按需读取。保持两侧错误校验与失败原子性。新测试验证同一冷页在before/after只验证一次、验证不加载/淘汰像素、后续实际读取和损坏拒绝。既有桶历史失败测试仍注入不再使用的独立编码写入，改为1块驻留时注入真实PagePool写失败，像素/修订/历史回滚及恢复undo/redo保持。

固定1024密集图、256瓦片、驻留16、5次中位数，六次历史往返核心368.722→214.985ms。磁盘后备处于OS热缓存，仍有完整校验IO，不含GUI/显示或冷盘时间，不承诺任意大图瞬时切换。日志artifacts/flip-history-{before,after}.txt。

Release核心单元192通过、4手工项忽略、1项耗时mix测试过滤；公开paging3/history_storage3/transform7/liquify11通过（液化1既有手工项忽略），原生整图翻转及变换各1，严格Clippy/fmt/生成头通过。实际Qt图像/自由变换×水平/垂直四行，均反复直接历史恢复精确像素；4K选区变换五行及结束工具快捷键一行，软件/D3D11各10行通过。四ABI及完整标准Release通过，build/bin/Release/drawverse.exe更新。

首次Debug宽范围单元运行发现上述旧桶断言及新冷页测试在把受损页读热后的测试顺序错误；均修正并在Release回归通过。Debug耗时mix用例主动停止，未称全量通过。最终日志artifacts/flip-history-core-release.txt、flip-history-public.txt、flip-history-native.txt、flip-history-transform-native.txt、flip-history-final-{software,d3d11}.txt、flip-history-abi.txt及final-build/clippy/header-check。未跑跨平台、实体连续时延及16K整图。


## <a id="document-paging-validation"></a>文档分页验收（2026-10-08，Windows）

默认 4096 瓦片不再是文档写入上限，而是共享像素驻留缓存预算。冷页无损存入系统临时目录；笔触、快照、渲染、历史和文件导出均使用可失败读取。C ABI 仍为 1.2.0，头文件无漂移，Qt 仅使用 PaintCoreClient。

验收覆盖：默认预算下 4096×4160 整幅绘画，4160 瓦片全不透明，保持一个撤销命令；低驻留预算多图层画面/快照/取消/整笔撤销重做逐位相等；压缩与原始页、校验损坏、写失败、重复失败不累积驻留缓存、原子导出保护原文件、区段复用/正常删除、并发读与淘汰计账、私有缓冲复用且旧 Weak 缓存失效、共享快照强制复制、并发 Weak 读者保留原版本、跨文档 owned clone 脱离源暂存文件。分页渲染在不同 LOD 下与原 CPU 金图相等；缓存命中不读磁盘。PNG/JPEG/WebP/ORA 分页保存/重开通过。

Qt 实际流程验证 4096×4160 PNG 打开、绘画、显示正确颜色、撤销/重做、后台保存，以及既有停靠/浮动、自定义面板、压感、取消、退役笔记迁移和两倍 DPI。12 个功能项（含初始化/清理共 14 项）。完整 check 含 110 个 Rust 测试、clippy -D warnings、fmt、release、cbindgen，以及 C11/C++20 static/shared 和 Qt/DPI 六组 CTest。

8K release 基准绘制单笔黑色全幅 8192×8192，验证全部像素不透明、1024×1024 概览正确、完整撤销重做逐位相等。16384 live 瓦片的逻辑像素为 1GiB，驻留为 4096 瓦片 / 256MiB。绘画结束后后备区段分配 8MiB、历史编码约 512KiB；撤销/重做时基准故意保留旧快照，因此后备还会增长以保存两个版本（本负载重复像素多，复杂纹理不会得到同样压缩率）。测量数据记录在 artifacts/document-paging-8k.log。

小画布回归使用既有 960×640 文档、600 压感点、8ms 输入定时器、DPR 1.5、1529×1019 物理输出；进程累计 CPU 时间包括启动/退出和所有线程，不能当成任务管理器瞬时百分比。原生结果 artifacts/document-paging-ui-final.json，内核 1800×1200 / 120 帧结果 document-paging-render.txt。初版额外复制导致的 CPU 回退已通过独立 Box 像素数组和私有笔触缓冲复用修复；早期未优化报告不作为最终结果。

本机最终构建测量（单次计时随系统负载波动，记录完整报告）：

| 负载 | 结果 |
|---|---:|
| 8K 单笔全幅绘画 / 提交历史 | 3863.724 / 292.801 ms |
| 8K 冷页概览 / 热缓存概览 | 470.161 / 12.711 ms |
| 8K 整笔撤销 / 重做 | 307.293 / 296.748 ms |
| 保留旧快照并重做后，驻留 / 后备区段 | 256MiB / 16MiB |
| 1800×1200 内核 120 帧平均 / p95 | 6.255 / 8.185 ms |
| 原生 600 点，累计进程 CPU 时间 | 375 ms |
| 原生帧更新间隔 p50 / p95 | 16 / 17 ms |
| 原生输入结束至最终画面追上 | 24 ms |

历史模块上一版同一原生负载为 390.625ms CPU / 17ms 帧间隔 p95；最终没有重现最初 750ms 的 CPU 回退。开发过程私有缓冲优化后另一次为 187.5ms，单次计时波动较大，不用最低值作为最终承诺。1800×1200 微基准每次分配/释放帧，与原生窗口负载不同；这两项和大画布首次读取均不能证明所有场景达到 <8ms / 120fps。

预算范围：默认最多 1,000,000 个逻辑 live 瓦片，8GiB 暂存区段（含可重用空闲块），4GiB 磁盘历史 / 100 条命令。像素缓存包含快照和 inline 历史持有的旧版本；工作 pin 允许短暂超额。256MiB 不包含元数据、渲染缓存、输出、Qt 纹理、编码/解码工作区。格式最大边 16384、128M 像素，输入 256MiB，解码器分配限额 1GiB，ORA 解压总量仍限 512MiB；独立限制可能使较大/复杂文件被明确拒绝，不宣称完全流式 IO。历史无损，不代表 8 位 sRGB 文件格式无损保存浮点文档。暂存容量/磁盘失败仍可报错并保护原状态。

默认使用系统临时目录，正常释放清理；暂存盘路径设置、空闲空间策略和异常退出清扫留到下一模块。仍为 Rust CPU 绘画/合成，Qt 场景图显示；GPU 内核、ICC/HDR、PSD、真实数位板矩阵、macOS/Linux/MSRV CI 尚未验收。插件最后实施。

```sh
# 已激活平台编译器、Rust、CMake 与 Qt SDK
python tools/check.py
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure

# 基准依次运行，避免与构建/测试并发干扰计时
cargo run --manifest-path core/Cargo.toml -p paint-render --example paging_bench --release --locked
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/document-paging-ui-final.json

# 直接运行已更新的 Qt 程序
./build/qt/bin/Release/drawverse.exe
```

本机工具链为 Rust 1.99.0、MSVC x64 / Windows SDK、Qt 6.8.3；完整日志 document-paging-check.log，常用运行目录构建/测试日志 document-paging-native-build.log / document-paging-native-tests.log。暂存文件不是可恢复原生工程格式，不提供断电恢复保证。


## <a id="document-workspace-validation"></a>多文档工作区与面板列验收（2026-10-09）

对应 document-workspace-design.md。Windows 11、MSVC x64、Qt 6.8.3；实现限于 C++ / QML UI，Rust 与正式 ABI 1.8.0 未修改。

### 可见结果与交互

面板之间显示 1px Theme.line，分隔条有额外的透明鼠标命中范围。垂直工具列只有第一组显示移动与图标折叠栏，内部为分隔线；小栏不再有关闭面板组按钮。各组全部折叠为标签时按最小高度连续排列，浮窗缩短且记住展开尺寸；整列可折叠为图标，点击恢复。关闭按钮默认透明，悬停红色，按下深红色；主窗右上圆角和菜单栏原生背景模糊保留。顶部选项栏右侧的性能设置和创建面板按钮移除；导航菜单已有“编辑 → 性能与暂存盘…”与“工作区 → 自定义面板…”入口，回归从对应菜单动作打开真实对话框。移除图层面板的“蒙版 / 黑 / 白”快捷行，保留蒙版密度、正常蒙版操作与颜色绘画。

工具浮窗与文档浮窗直接移动实际 QWindow，持续更新位置和当前停靠预览；自身不作为目标，Escape 恢复原树与几何。工具条可停在工作区边缘和任意工具面板左右侧。工具不能停到画布上，画布不能加入工具树。画布标签可组成独立文档浮窗，仅主文档区顶部 28px 接受归位；文档全部浮动或关闭时保持 #17191C 空白区域，工具侧栏不会填满它。

新建、打开添加独立 PaintCoreClient / session，每个画布保留自己的绘画、历史、文件任务、图层和视口。共享工具随活动文档切换，画布实例绑定固定客户端。保存或关闭确认阻止活动文档切换；退出依次处理未保存文档，等待所有客户端后台线程停止。打开失败移除失败文档；后续保存失败不会复用打开失败处理或关闭已有文档。最后一个文档关闭后可以重新新建。

### 可执行验证

Windows 原生实窗运行以下 Qt Test，用真实浮窗位置、鼠标抓取、桌面采样与原生窗口区域验证；四个测试槽及初始化/清理均通过：

- floatingCanvasAndToolsDockAcrossNativeWindows：独立绘画/撤销、ORA 保存和重开、保存/打开失败保护、切换视口、浮窗文档标签组合、压感、实际拖动/取消/顶部归位、关闭及全部线程停止。
- panelColumnsUseOneHeaderAndDragTheActualWindow：唯一顶部栏、连续折叠高度、图标列与尺寸恢复、原生浮窗跟随鼠标、即时几何与候选、排除自己、取消与放入主窗。
- menusReopenWithoutGhostsAndFloatBesidePanels：重复开关画面相同、浮窗侧面菜单、点击面板或主画布空白关闭、最大化与还原后重新激活菜单。
- nativeMenuBarBlursLiveBackdropWithoutMenuSnapshots：原生上方圆角、最大化工作区铺满、关闭按钮真实悬停红色；测试条纹背景的模糊后最大相邻颜色差小于关闭模糊时的一半。

实窗日志：artifacts/document-workspace-native.txt；画布标签截图：artifacts/document-workspace-native.png；实际菜单栏桌面截图：artifacts/document-workspace-menu.png.title.png；完整主窗截图：artifacts/document-workspace-menu.png.render.png。这些是本机构建产物，不提交。跨窗口模拟拖动的 Qt Test 坐标警告表示指针离开源窗口；QML 警告列表为空。

最终源码执行 `python tools/check.py` 完整通过：Python 真实 Git 检出/工具测试、Rust fmt/clippy/全部工作区与文档测试、Release 构建、cbindgen 严格字节检查、C11/C++20 静态/动态 ABI 及 Qt 普通/两倍 DPI 六项 CTest 全通过。Qt 普通 38 个测试槽（含初始化/清理共 40），两倍 DPI 16 个测试槽（含初始化/清理共 18）；CTest 总计 40.48 秒。日志 artifacts/document-workspace-final-check.log、build/verify-ui/qt-ui-tests.txt、build/verify-ui/qt-ui-highdpi.txt。

多文档退出任务与保存失败后恢复交互的补充实窗回归通过，日志 artifacts/document-workspace-native-close.txt。最终删除顶部按钮后，storageSettingsDialogShowsAppliedAndPendingValues 与原生背景模糊测试再次在 Windows 实窗通过（含生命周期共四项），日志 artifacts/document-workspace-native-final.txt；上述完整主窗和标题截图已重新生成并检查，顶部重复按钮消失。

`cmake --build build/qt --config Release` 构建及 Qt 部署通过，日志 artifacts/document-workspace-launch-build.log；可直接运行 build/qt/bin/Release/drawverse.exe。`git diff --check` 通过，新增与修改文本均为 LF；构建输出、运行日志与截图不提交。

### 持久化与验证边界

布局 v6 保存工具分割树、几何与图标组。回归覆盖四边停靠、1px 几何、无效树/比例/窗口/图标 ID 原子拒绝，以及旧 v1–v5 迁移；v5 原有主窗布局保持，原工具/画布混合浮窗中的工具留在浮窗，画布回到主文档区。布局只恢复工具布局，不自动重新打开文档像素或保存未保存的文档。

本次 Windows 普通 DPI、两倍 DPI 和原生桌面均验证；macOS/Linux 原生窗口、真实数位板硬件与跨平台 CI 仍待对应平台验收。没有增加 Python 插件或宣称已完成后续 GPU/色彩/PSD 工作。


## <a id="io-validation"></a>文件 IO / 工作区 v2 验收

2026-10-08，Windows 11 x64；Rust/Cargo 1.99.0 MSVC、MSVC 19.51、CMake 4.3.1/Ninja、Qt 6.8.3 MSVC2022。先写 io-design.md，再实现 paint-io、C ABI 1.2 文件任务及 QML 文件菜单。macOS/Linux、MSRV 和真实数位板硬件尚未在本轮验证。

### 已验证

`python tools/check.py` 完整通过 fmt、clippy（-D warnings）、80 项 Rust 单元/集成测试、doc tests、release workspace、cbindgen 头漂移检查，以及 CTest 四组 C11/C++20 static/shared ABI 和 Qt Test / 两倍 DPI。Qt 主测试包含 9 个功能场景，另有 init/cleanup；高 DPI 单独重复 QML 绘画与浮窗场景。

- 核心导入构建：名称/属性/边缘像素/坐标/预算校验，历史为空、活动层与后续 ID 正确。
- PNG/JPEG/WebP：实际写入再读取，线性预乘与文件直通 sRGB alpha 转换、JPEG 白色背景、PNG 16 位精度；JPEG EXIF 90 度方向正确改变尺寸。损坏/截断、ICC、非 sRGB PNG gamma 及动画 PNG 明确失败，标准 sRGB gamma PNG 可读取。
- OpenRaster：第一项未压缩 mimetype、stack.xml、图层 PNG、mergedimage.png、thumbnail；名称 UTF-8/特殊字符/换行、图层顺序/位置、可见性/不透明度/活动层回环。非法路径、DOCTYPE、组、未支持混合、越界非透明像素、NaN、巨大尺寸、不完整 XML、重复归档名称、伪造超限解压大小被拒绝。
- 原子保存：取消/参数失败/编码中途遇到不可表示的 XML 控制字符时保留旧文件并清理临时文件；成功替换旧目标。输入文件大小在解码前校验。
- 文件任务：一个 session 一个作业、排队取消/BUSY/ID 递增、持久错误、路径 NUL/代际校验；保存期间发生新修订不会清除 modified，过期加载不能覆盖新文档。四组原生 C/C++ 程序调用新接口保存/重开真实 ORA，并校验两个 64 字节 DTO。
- Qt：四格式后台文件流程、保存后重开、失败保留原文档、按内容识别伪装扩展名，避免误把导入图片的路径作为可编辑文档覆盖；取消和带文件任务的异步关闭；已接受但尚未发布的编辑也即时保护未保存状态，防止立即新建/关闭误丢绘画。既有压感/撤销/图层/百万画布/导航/过载回滚/QML 拖放/浮窗/高 DPI 全部通过。
- 笔记：删除创建入口、编辑方法和 QML 内容组件；v1/v2 旧配置校验后只清理 notes 定义与实例，空组删除，活动标签修正；其他色板、面板组、浮窗几何仍可重开。本机应用 QSettings 已实际迁移到 v2，并确认无 notes 项。

历史构建中有尚未重编译的零依赖旧 C++ 对象；本轮清理并重建 `build/qt` / `build/verify-ui`，正确的 MSVC 本地化 include 前缀继续生成头依赖。Qt DLL、文件对话框 QML 模块、windows/offscreen 平台插件均部署在启动目录。

### 构建、运行和测试

在已激活 MSVC/Rust/CMake/Ninja 的终端，从项目根目录运行：

```powershell
python tools/check.py
cmake -S . -B build/qt -DCMAKE_BUILD_TYPE=Release -DDRAWVERSE_BUILD_UI=ON "-DCMAKE_PREFIX_PATH=.tools/qt/6.8.3/msvc2022_64"
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
./build/qt/bin/Release/drawverse.exe
cargo test --manifest-path core/Cargo.toml -p paint-io --locked
```

默认完整测试日志：`artifacts/io-check.log`，Qt 详细报告：`build/verify-ui/qt-ui-tests.txt` / `qt-ui-highdpi.txt`。本机通过同一输入/渲染路径的原生预览另存 `artifacts/io-workspace.png`。

### 当前范围

PNG 导入支持 8/16 位；PNG/JPEG/WebP 输出为 8 位合成图，WebP 第一版为无损编码。ORA 支持当前平面 normal 图层，保存为 8 位 sRGB，不是 RGBA32F 无损原生格式，不保存历史。ICC、自定义非 sRGB PNG 元数据、动画、组、其他混合、DPI 元数据、PSD/自有格式待后续模块。

输入 ≤256 MiB；合成图及 ORA 图层栅格累计分别 ≤16,777,216 像素、单幅边长 ≤16,384；ORA ≤256 层/1024 ZIP 项、XML ≤1 MiB、ZIP32 单磁盘、累计声明解压大小 ≤512 MiB；模型 ≤4096 瓦片。超限明确报错，无隐式降采样。取消为协作检查，单次 codec 调用不能强杀；原子替换不等于跨平台断电耐久性保证。性能目标仍需后续测量，Python 插件仍最后实施。


## <a id="storage-settings-validation"></a>暂存盘设置与残留清扫验收

2026-10-08，Windows 11 / MSVC x64 / Rust 1.99.0 / Qt 6.8.3。方案见 [设计](../document/storage-settings-design.md)，ABI 1.3 兼容新增接口见 [契约](../../contracts/ffi/abi.md)。本轮未验证 macOS、Linux 或最低 Rust 版本，Python 插件仍最后实施。

编辑 → 性能与暂存盘：选择现有目录或留空使用系统临时目录，设置像素驻留缓存 64/128/256/512/1024 MiB、单文档瓦片暂存 1–64 GiB、保留空闲 0–16384 MiB。默认 256MiB / 8GiB / 512MiB。显示本次运行与下次启动的配置；后台检查成功并保存后重启生效，不迁移当前文档或清空历史。磁盘历史仍独立限 4GiB / 100 条，瓦片预算不是整个进程 RAM 或所有文档磁盘总额。

paint-storage 统一管理分页和历史后备，增长检查按 1MiB / 1 秒刷新。正常退出自动释放数据文件与空 run，保留小型命名空间标记。启动/检查候选设置只清扫验证过的失活 run：持有独占维护锁，验证租约标记、随机文件名、普通文件类型与规范路径；活动租约、未知内容、子目录、链接和未标记目录均跳过。最多扫描 256 个命名空间项、每 run 最多验证 2049 个项，不宣称一次清完任意多残留。旧版本 Temp 散落文件不会凭前缀删除。暂存清扫不是自动保存/崩溃恢复，也不是抵御同用户恶意进程的安全沙箱。

验证结果：

- 完整 `python tools/check.py`：121 项 Rust 测试，fmt、clippy -D warnings、文档测试、release 构建、生成头一致性全部通过。日志 `artifacts/storage-full-check.log`。
- 新增存储回归验证 Unicode 目录、真实子进程持锁/强制终止后的清扫、陌生文件/错误租约不删除、无标记非空命名空间与空标记不被接管、Windows junction 跳过、保留空间/稀疏增长失败先于数据写入、正常退出与后备文件持有管理器的寿命。
- 内核回归验证同一选定目录包含冷页和磁盘历史，低驻留缓存下撤销/重做逐像素相等，旧快照在文档释放后仍可读取；空间检查失败的笔触保留原像素及旧历史。四种格式导入均继承所选目录/像素预算，不落回默认配置。
- C11 / C++20 各 static/shared 四组通过；包含旧接口、新建 configured core / inspect / 错误配置与新 DTO 大小/偏移断言。ABI 次版本 1.3，旧结构布局不变。
- Qt Test 15 个功能项（加初始化/清理共 17）通过；完整 CTest 六组（含两倍 DPI）通过。验证 QML 控件默认值与保存按钮、持久化、保存失败保留旧配置、当前文档/历史不变、重启应用配置，以及坏启动目录时可打开设置修正。
- 常用运行目录 `build/qt/bin/Release/drawverse.exe` 已重新构建；原生目录 CTest 同样六组通过，日志 `storage-native-build.log` / `storage-native-tests.log`。设置窗口原生截图 `artifacts/storage-preferences.png`，已检查布局及文字对比度。

性能基准与构建/测试分开运行。相同原生 960×640 / 600 点压感输入，DPR 1.5、1529×1019 物理输出，累计进程 CPU 时间 234.375ms（上一模块单次 375ms），帧更新间隔 p50/p95 为 16/17ms，最终画面追上输入 24ms，报告 `artifacts/storage-ui-performance.json`。CPU 时间包括启动、退出和所有线程，单次波动不能视作通用性能提升比例。

8K 全画布基准绘画 3520.335ms、历史提交 251.337ms、冷/热概览 394.198/11.236ms、整笔撤销/重做 293.540/272.400ms；16384 live 瓦片逻辑像素 1GiB，驻留 256MiB，初次后备区段 8MiB，保留旧快照并重做后后备区段 16MiB。基准验证全画布不透明、概览正确、撤销重做逐位相等，日志 `artifacts/storage-8k-performance.log`。此负载重复像素多，复杂纹理不保证相同压缩率，冷页读取也不满足每帧 <8ms。

可用空间检查不是独占预留，其他进程仍可消耗磁盘；真实 IO 失败由原有事务返回错误并保护状态。磁盘路径/预算不会取消资源限制。未实现 GPU 内核、ICC/HDR、PSD、自动恢复、自有工程格式，真实数位板与其他平台仍待验收。

```sh
# 已激活编译器、Rust、CMake 和 Qt SDK
python tools/check.py
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
./build/qt/bin/Release/drawverse.exe

# 基准依次运行，不与构建/测试并发
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/storage-ui-performance.json
cargo run --manifest-path core/Cargo.toml -p paint-render --example paging_bench --release --locked
```

后续模块深化文档模型：图层组、蒙版等。Python SDK/插件宿主保持最后实施。
