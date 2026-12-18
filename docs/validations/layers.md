# 图层验收汇总

本文合并自原 `docs/validations/layers/` 下的 10 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [图层操作验收](#layer-actions-validation)
- [图层行驻留验收](#layer-row-residency-validation)
- [并排蒙版、剪贴与预览修复验收（2026-10-09）](#clipping-validation)
- [空图层栈验收](#empty-layer-stack-validation)
- [组穿透验收（2026-10-12）](#group-pass-through-validation)
- [图层组与透明背景验收](#groups-validation)
- [搜索与快捷键最小验证](#layer-search-tools-validation)
- [图层控制模块验收](#layers-validation)
- [蒙版、拖放和默认背景验收（2026-10-08）](#masks-validation)
- [菜单分类与图层批量修复验收（2026-10-11）](#menu-layer-batch-validation)


## <a id="layer-actions-validation"></a>图层操作验收

### Ctrl+X门禁冻结（2026-10-28）

89e20f6续接，原三份在途文档保留。新增真实快捷键剪切普通层/组及选区内容，验证跨文档粘贴、组蒙版/父子去重、选区外像素不变、一次历史/精确撤销重做；锁/无选区/显式蒙版拒绝不修改文档和旧剪贴板，文本焦点继续原生剪切。核心/公开ABI及真实QML两后端定向、四ABI消费者/生成头/相关Clippy/Release为门禁；产物存artifacts/layer-cut，性能与全套未测，不改变文档格式。

- Rust：组与蒙版复制、跨文档粘贴、ID 独立、编辑不串像素、原子 undo/redo（含磁盘历史）；单层向下、多选子树、组合并；锁与损坏剪贴板拒绝且状态保持。
- Rust/Qt：拖到组/图层下边缘，组内目标继承父组，自己边缘无变化、真实循环拒绝。
- Qt：右键分支、主菜单、缩略图/蒙版焦点、快捷键及文本输入不被拦截；只运行对应最小回归和构建。

执行结果（2026-10-12）：

- `cargo test --manifest-path core/Cargo.toml -p paint-core --test layer_actions --locked`：3/3 通过；复制包含组/蒙版、跨文档、独立编辑、损坏数据与父锁拒绝、磁盘历史 undo/redo，单层/组/多选合并，下边缘归组与自身边缘无变化。
- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session layer_actions_copy --locked`：1/1 通过；FIFO、输入立即复制、跨 session、独立历史与无效字段拒绝。
- Release 构建通过，生成头严格检查及 C/C++ 静态/动态 ABI 链接构建通过。
- Qt `layerContextClipboardFocusShortcutsAndLowerEdgeDrop`：Windows 原生窗口、100%/200% 缩放各通过，无 QML 警告。真实右键分支、Ctrl+C/V/J/E、Delete 蒙版与所有者区分、白色预览框/无行外框、文本输入保护、真实下边缘拖放及目标组继承、主菜单复制组与撤销。
- 依用户要求仅执行最小针对性测试，未运行全量 `tools/check.py`。


### Ctrl+X执行结果（2026-10-28）

产物根目录 `artifacts/layer-cut/`；准确起点 HEAD `89e20f6bf6284dd06ece29d2da1ef6ab31a88300`，分支 `General-purpose-GPU-synthesis`。`native-1/invocation.json`、`working-tree.patch` 保存实际源码差异和四个运行二进制摘要，原三份无关在途文档保留。

- `core-final.log`：新增核心3项通过，覆盖组/蒙版和父子去重、选区外像素与选区保留、单历史和精确撤销重做、锁/无选区/无效ID/显式蒙版失败原子性。`public-2.log`公开ABI1项通过，覆盖命令序号/旧剪贴板、跨session粘贴、失败不覆盖和单历史；`selection-public.log`原选区公开1项通过。
- `native-1/results.json`：软件和D3D11真实Main.qml窗口各8项通过（含init/cleanup）：整层/组/选区实际Ctrl+X、跨文档实际像素粘贴、一次撤销/重做、文本焦点原生剪切、锁定与当前蒙版保护、原选区Delete/Copy。快捷键列表各3项通过（含init/cleanup），原绘制像素/警告断言保持。D3D11实际RTX4060适配器日志保留；不是实体数位板或性能量测。
- `consumers.log`：四个C/C++静态/动态消费者全部通过，实际执行action6/7常量检查、剪切最后图层到空文档、有界读取剪贴板、粘贴回空文档与历史深度检查。`header-final.log`生成头检查、`fmt-final.log`、`clippy.log`相关paint-core/ffi all-targets严格Clippy通过。
- `build-2.log`构建/部署Release应用和相关Qt/四ABI目标通过；标准`build/bin/Release/drawverse.exe`更新。`release-smoke-1/result.json`及`qt.log`记录该标准程序在D3D11/RTX4060上启动、绘画生成及退出0，GPU开关显式开启的冒烟不替代Canvas合成证据。EXE SHA256 `1b24b9284af32be0fd03eb3b42f5d8f7608e02a4eb93f115aea6cb87a4f29cd9`；DLL `7e4bbfc3088327dfd4685b7f0e8e9861fd78c563146c9d4f753eabff06cecbef`。

保留失败：`public-1.log`初版新增测试误把sticky last_error当作每条命令清空；按原session契约改为保留失败sequence、核对成功命令sequence/剪贴板/历史，`public-2`通过。扩大相关回归的`actions-regression.log`中layer_actions3项通过，layer_batch12通过/1失败：`subtree_delete_normalizes_overlaps_and_failures_are_atomic`第278行仍期待拒绝删除全部图层。对未修改HEAD的Git archive源码实际运行，`baseline-delete.log`同样失败；该旧断言及源码未修改，不报告相关回归全绿。基线编译仅作归因，不部署替换当前标准运行时。

ABI1.84仅新增layer_action种类6/7；CPU文档/事务/历史权威与文档格式、state45、composition version1及现有GPU支持范围保持。未运行完整`python tools/check.py`，未新增性能、实体输入、真实设备故障或G5验收。G4组/祖先蒙版及剪贴闭包仍按通用GPU合成验收继续推进；本节的“剪切”不是GPU剪贴组支持。


## <a id="layer-row-residency-validation"></a>图层行驻留验收

2026-10-21，Windows Release，Qt 6.8.3。

- 扩展 `qt_workflow_tests::maskLinkButtonMovesIndependentlyAndPersistsWithUndo`：真实点击链接、移动、undo/redo 期间持续断言链条与图层行指针未销毁，链条透明度为 1；原有独立/链接蒙版坐标、组蒙版与 ORA 重开断言保留。
- 软件 Qt 与 D3D11 各通过一次，无 QML 警告。完整 Release 程序与工作流测试构建通过，输出 `build/qt/bin/Release`。
- 未做实体连续手感或全量测试，不将保留 UI 对象等同于所有复杂组合已支持 GPU 移动。


## <a id="clipping-validation"></a>并排蒙版、剪贴与预览修复验收（2026-10-09）

本轮完成用户指定的并排像素蒙版、Alt/Option 层间剪贴，以及填满画布却露出棋盘格的缩略图问题。设计见 [clipping-design.md](../layers/clipping-design.md)。默认新建仍为不透明白色“背景”，后续新层按“图层一、图层二……”命名；插件最后完成。

### 使用

- 图层内容预览右侧显示链条和像素蒙版缩略图，不再为蒙版另占一行。点击不同缩略图切换内容/蒙版绘画目标，白色框标记当前目标。Shift 点击蒙版启用或停用；菜单可删除蒙版，原始内容不烘焙、不丢失。组保留名称行及其蒙版，子图层继续按深度缩进。
- 按住 Alt（macOS Option）点击两层之间，创建或释放上层的剪贴蒙版。分界线两侧各有有效点击区域。箭头缩进标出被剪贴层，基底名称带下划线。支持多张连续上层共用基底；可通过菜单或 Ctrl+Alt+G（macOS Command+Option+G）切换。
- 剪贴依据同级下层的不透明区域；基底自己的像素蒙版也参与范围计算。隐藏或完全透明基底关闭剪贴链。半透明边缘保持原基底 alpha，不因连续叠层变得更不透明。基底不透明度/填充在链完成后应用一次，上层保留其自身不透明度、填充和混合模式。
- 拖动后按当前同级相邻层重新解析基底，不跨组引用；移到没有下层基底的位置仍保留可释放的剪贴标志，此时不可见。直接创建缺少基底的剪贴会明确报错，不改变历史。
- 停靠和独立面板使用相同操作。蒙版工具改为紧凑单行，图层面板保留至少 360 逻辑像素高度；选中行自动滚入可视区，避免工具栏把列表挤到无法操作。

### 预览修复

确认了两处原因：棋盘格原先填满整个缩略图容器，包括 2px 留边和保持宽高比产生的留白；LOD 方块在右/下画布边缘把画布外零 alpha 计入平均。现在棋盘格仅在实际拟合图像矩形内显示，边框/留白使用面板底色；边缘平均使用有效文档像素面积。常规完整瓦片保持原有快速路径，画布外视口仍透明，图像内部真实透明区域仍显示棋盘格。

使用 641×479 奇数尺寸白色背景验证 64×48、5×4、1×1 等 LOD：每个输出像素均不透明，Qt 异步缩略图的全部像素也为纯白；随后擦除边缘，确认真实透明度仍保留。独立密集参考采样器同步修正边缘面积定义，缓存、冷页、裁剪视口、文档替换等原有测试全部保留并通过，没有去掉失败项或放宽原有逐位比较。

原生 Qt Quick/DPR 1.5 截图已目视检查：[完整白色画布及其缩略图](../../artifacts/clipping-native.png.opaque.png)、[并排蒙版与剪贴图层](../../artifacts/clipping-native.png.layers.png)、[剪贴画布](../../artifacts/clipping-native.png)。剪贴演示使用旧 ABI 的显式透明文档测试入口，因此基底名为 Layer 1；正常启动和默认新建为中文“背景”。

### 接口与保存

Rust 内核不依赖 Qt。ABI 1.7 添加能力位 2048、PaintLayerClipping（16 字节，基底 ID 偏移 8）及独立查询/编辑函数；所有旧 DTO 布局保留，头文件由 cbindgen 生成。查询绑定 publication，编辑提交 FIFO 后台任务并执行锁、层级和原子历史检查。结构和删除磁盘历史保存剪贴标志，内部临时格式为 DVH5。

ORA 扩展 v3 保存 dv:clipped，继续读取旧 v1/v2，保留可编辑像素、蒙版与剪贴链；标准栈提供合成预览，其他阅读器可看到最终效果。非法标志或把蒙版节点设为剪贴会拒绝。PNG/JPEG/WebP 导出合成效果，JPEG 使用白色衬底。ORA 仍为 8 位 sRGB，并非浮点无损工程格式。

### 验证

`python tools/check.py` 完整通过：165 项 Rust 测试、fmt、clippy -D warnings、文档测试、Release、生成头一致性；C11/C++20 × static/shared 四组 ABI 链接运行；22 项 Qt 功能测试（初始化/清理计入共 24 PASS），两倍 DPI 的 7 项功能（共 9 PASS）。随后在常用 build/qt 路径对新增边界两侧 Alt 点击运行全部六组 CTest，通过；最后原生 Windows 场景再次通过，没有跳过失败。Python SDK 未建立，不创建虚假 pytest。

新增覆盖半透明/多层剪贴、混合/不透明度、蒙版/组/位置/隐藏/完全锁、孤立链、撤销与磁盘删除历史，缓存与多 LOD、奇数尺寸预览边缘、ORA v2 兼容/v3 回读/非法元数据/三格式导出、ABI 复制/错误码/一致发布，以及真实 Qt 鼠标 Alt/Shift 操作、浮窗与缩略图目标切换。

### 性能与限制

相同默认白底原生 600 点输入，输出 1529×1019、DPR 1.5，两次独立样本都保留：

| 指标 | 第一轮 | 第二轮 |
| --- | ---: | ---: |
| 帧间隔 p50 / p95 (ms) | 16 / 19 | 16 / 17 |
| GUI tick p95 (ms) | 10 | 9 |
| 追赶 (ms) | 32 | 40 |
| 全进程 CPU (ms) | 546.875 | 218.750 |
| 全进程墙钟 (ms) | 6207.6 | 6260.8 |

CPU 包括启动和退出，样本存在波动，不能把第二轮较低数字当作稳定降幅保证。核心 120 帧、1800×1200 基准包含输入/快照/完整 CPU 出帧：普通透明场景 p95=5.459ms；白底、两层隔离组、正在绘制剪贴层 p95=8.234ms。复杂场景仍略高于 8ms，120Hz 尚未普遍达标。Rust 仍使用 CPU 渲染，Qt Quick 负责显示。

剪贴依据当前层序，重新排序或移组会改变基底；没有 Photoshop 全部高级混合开关。矢量蒙版、蒙版永久应用、多选分组、穿透组、ICC/HDR/PSD/Rust GPU 和插件仍为后续模块。极端缩小的有界中心采样预览沿用既有限制，不宣称所有缩放精度相同。Windows 已实测，macOS/Linux 构建和硬件 CI 仍待后续验收。

### 构建、启动、测试

先激活 Rust、MSVC/Windows SDK、CMake/Ninja 和 Qt SDK（其他平台使用对应原生编译器）：

```powershell
cmake -S . -B build/qt -G Ninja -DCMAKE_BUILD_TYPE=Release -DDRAWVERSE_BUILD_UI=ON -DCMAKE_PREFIX_PATH="<Qt SDK>"
cmake --build build/qt --config Release
& .\build\qt\bin\Release\drawverse.exe
python tools/check.py
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/clipping-ui-performance.json
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked -- --white --groups --clip
```

常用 **build/qt/bin/Release/drawverse.exe** 已更新和部署，DLL、QML 及平台插件随构建部署。

记录：[完整检查](../../artifacts/clipping-full-check.log)、[标准路径构建](../../artifacts/clipping-native-build.log)、[原生全部测试](../../artifacts/clipping-native-tests.log)、[原生截图测试](../../artifacts/clipping-native-preview.txt)、[UI 第一轮](../../artifacts/clipping-ui-performance-first.json)、[UI 第二轮](../../artifacts/clipping-ui-performance.json)、[普通核心基准](../../artifacts/clipping-flat-performance.log)、[剪贴核心基准](../../artifacts/clipping-chain-performance.log)。


## <a id="empty-layer-stack-validation"></a>空图层栈验收

2026-10-16，Windows。对应[设计](../layers/empty-layer-stack-design.md)。允许单层、整组及批量删除至零图层，active_layer=0，透明合成与既有棋盘格显示，无补建图层。组内最后像素层删除后可以仅保留空组；锁及事务历史原有校验保留。无目标起笔明确返回 LayerNotFound(0)，不再触发活动层断言；新建根图层及 target=0 的空栈粘贴接通，非空栈仍要求有效粘贴目标。

ORA 空 stack 可保存重开且不补层，活动索引避免下溢；普通空组也可往返，透明 PNG 导出保持。未增加 ABI 布局或文件格式版本；保留旧 LastLayer 错误枚举以避免无关接口删除，生成头仅同步文档注释。

最小相关验证通过：

- paint-core integration：document 28 项、groups 7 项、layer_actions 3 项，共 38 项通过。替换旧“最后图层禁止删除”断言，新增空栈无目标绘画/透明像素、undo/redo/new、组内最后子层、全根批量删除与复制组粘贴到空文档，原锁、分组、分页历史及合并回归保持。
- paint-io files 的 `empty_and_group_only_ora_stacks_roundtrip_without_inventing_layers` 通过：空栈和仅组的尺寸/活动层/透明像素/ORA 及 PNG 往返。
- 三相关 crate 全目标 Clippy（-D warnings）通过；生成头重建及 Release 一致性检查通过；四项 C/C++ static/shared ABI 通过。
- Qt6.8.3 windows / software Quick / 环境倍率1：`deletingFinalLayerShowsTransparencyAndAllowsUndoPasteAndNewLayer` 与 `selectedLayersDeleteDragAndGroupChoicesAreAtomic` 通过，含初始化清理共 4 passed、0 failed。真实 Delete 删除到零、选择清空、删除按钮禁用、32×32 完整帧 alpha 全零、undo/redo、Ctrl+V 空栈粘贴、真实点击按钮删空及新建图层均通过，无 QML 警告/任务错误。

日志 `artifacts/empty-layer-{core,io,clippy,header,release,abi}.log` 及 `artifacts/empty-layer-qt.txt` 为本机产物，不入库。未运行无关全量或跨平台验收。同步前发现 DrawVerse 已运行，因此没有覆盖运行中的开发版；新构建位于 build/verify-ui/bin/Release。


## <a id="group-pass-through-validation"></a>组穿透验收（2026-10-12）

按用户此前要求执行最小定向验证，没有运行 tools/check.py 全量检查。

- 核心：pass_through 集成测试 3/3，既有 standard_mix_reference_values_and_transparent_premultiplied_boundaries 1/1。覆盖颜色减淡对组外 backdrop、正常隔离对照、模式撤销/重做、组 opacity/fill 整体影响、逐行与单像素一致、嵌套隔离边界、组蒙版隐藏/撤销、组内剪贴链与未分组结果一致、穿透组作为剪贴基底及被剪贴、空组不改变背景，像素层/预览拒绝值 27。旧模式编号与数值边界保留，未知值从 28 起拒绝。
- IO：files 中 group 过滤的三项测试 3/3，加 hostile_or_unsupported 一项 1/1。穿透组透明度/fill 保存及加载保持自有 mode 27，XML isolation=auto，逐像素结果在 ORA 8-bit 精度容差内回环，外部 auto 正常组可导入；既有嵌套隔离、深度/未知 isolation/恶意 XML/非法像素层 mode 27 拒绝继续通过。
- 渲染：pass_through_switch_preview_and_mask_invalidate_cached_backdrop 1/1。缓存视口与直接 CPU 渲染在 128/16/1 尺寸一致；切换模式、撤销重做、蒙版修改更新真实像素，不复用过期隔离结果。
- FFI：pass_through_group_appearance_validation_publication_and_undo 1/1。ABI 1.19/能力位 65536、值 27 只允许组、实际 publication 查询及一次历史/撤销；像素层请求入队后明确 INVALID_ARGUMENT 且不增加历史。
- Qt：groupPassThroughIsGroupOnlyAndChangesBackdropWithUndo 一项在 Windows 原生窗口 100%/200% 缩放各通过（含初始化/清理各 3/3）。组菜单 28 项、像素层仍 27 项、组穿透真实帧与未分组颜色减淡结果一致、悬停预览不改变历史/修订、清除预览恢复隔离、提交/撤销/重做及像素层 UI 拒绝。无失败、跳过或 QML 警告，截图检查组 1 选中及穿透文字。

Rust fmt、core/ffi/io/render all-targets clippy -D warnings、Release 构建及生成头严格字节检查通过；ABI C/C++ smoke 编译链接，本轮未运行其测试。日志 artifacts/pass-build.log、pass-native-1.txt、pass-native-2.txt；截图 artifacts/pass-ui-1.png、pass-ui-2.png，生成物不纳入提交。

新建组默认穿透，不迁移旧文件；使用方式是选中组，将混合模式设为“穿透”。穿透与普通组共用属性历史/现有布局，不新增虚假的 fx 实现。ORA 自有扩展精确保留穿透 opacity/fill；只解释标准 stack 的外部应用会按其 isolation/opacity 规则显示，可能与自有扩展合成不同，mergedimage.png 使用本应用的真实结果。本轮未做全量性能基准和独立真实硬件验收。

后续默认值/顺序调整：按用户要求，新建单层组及多选组默认 mode 27；组菜单首项穿透，第二项正常，通过索引映射保留 ABI 编号。对照回归改为显式正常组。此次只构建更新程序，不运行测试；上述通过记录是调整前的功能验证。


## <a id="groups-validation"></a>图层组与透明背景验收

2026-10-08，Windows 11 x64 / MSVC / Rust 1.99.0 / Qt 6.8.3。设计：[图层组](../layers/groups-design.md)、[透明背景](../document/transparency-design.md)，接口：[ABI 1.5](../../contracts/ffi/abi.md)。插件最后，蒙版为下一独立模块。

### 实现

- 后序连续子树、稳定父 ID、最多 16 级组 / 4096 节点；组采用隔离合成，混合、opacity/fill 在子树合成后应用一次。分组、解组、移入组、移出到上一级、组内新增；重新归组保持像素位置。
- 组的完全/位置锁继承给后代；组无透明像素锁。移动组预检全部后代，一个事务修改像素层整数位置；任一锁、越界或历史失败均不部分提交。删除组删除完整子树，保留至少一个像素层。组节点不能直接绘画。
- 结构历史仅含元数据，不复制像素或瓦片引用；删除子树使用已有无损压缩/磁盘历史。DVH3 为内部易失历史编码，含节点类型与父 ID；不作为文件格式。写失败保留原文档、修订及历史，读失败不部分恢复。
- 普通图层保留原 Normal 合成快路径。组使用逐行隔离合成和有界缓存，依赖可见像素瓦片与组元数据；隐藏/零填充祖先不读取冷页。publication 用一次后序扫描生成层级元数据，避免每层线性搜索导致二次复杂度。
- ABI 1.5 新增 24-byte LayerHierarchy、40-byte GroupRequest、publication 查询与 FIFO 操作；旧 DTO/符号不变，cbindgen 自动生成。UI 只经 PaintCoreClient 提交小命令；组操作、渲染和 IO 均在 Rust 后台。
- QML 文件夹、缩进、展开/折叠、分组按钮和组操作菜单；折叠状态在同一文档的停靠/浮窗间共享，代际改变清除；移入菜单仅打开时创建条目。图层/组缩略图继续空闲后台渲染。
- ORA 标准嵌套 stack、显式 isolate、组与像素层属性、选中节点和 dv 扩展回环；重开重新分配 ID 并恢复父子映射。外部隔离组可导入，穿透/非零组位置/过深/未知属性明确拒绝。ORA 总节点仍限 256，像素仍为 8-bit sRGB，非标准混合依靠 dv 扩展。
- 插入需求完成：主画布和导航用同一 24×24 白灰纹理平铺，每格 12 逻辑像素。空白、全部隐藏和局部透明显示正方形格子，绘画纹理覆盖在上方；图案定位画布左上角，缩放后格子尺寸稳定。没有画布大小的背景位图、逐像素 CPU 合成或成千上万个方块委托；导出 alpha 不变。

### 验证结果

完整 `python tools/check.py` 通过：145 项 Rust 测试、fmt、clippy -D warnings、doc test、release 构建、生成头漂移；四组 C11/C++20 static/shared ABI、Qt Test 和高 DPI 共六个 CTest 组全部通过。日志 `artifacts/groups-transparency-full-check.log`。

新增核心回归覆盖隔离组只扣一次 opacity、层级/深度/循环拒绝、结构撤销、锁继承、移动全量预检、最后像素层保护、子树删除及无损冷页恢复。噪声子树强制磁盘历史，逐位比对撤销像素；大型结构命令注入写失败后文档/历史不变，正常提交能编码、撤销和重做。

渲染覆盖全部 27 种组混合、嵌套、LOD、组显隐/Fill、移动/重新归组/undo/解组后的缓存失效，和核心采样及无缓存输出比较。隐藏与零 Fill 祖先通过 page_reads 检查确认不加载冷页。文件测试覆盖嵌套 ORA、父子关系及选中组、原图层扩展、三种合成导出和外部组/恶意层级；旧“组不支持”案例更新为“穿透组不支持”。

FFI 合计 35 项回归（21 lib + 13 async + 1 storage）；新增 DTO 尺寸/偏移、名称同步复制、publication 失效、循环错误、重新归组/undo/解组与非法请求。C/C++ 四种真实链接程序也执行组操作并断言旧/新布局。

Qt Test 20 个功能项（加初始化/清理共 22）通过；两倍 DPI 5 个功能项（共 7）通过。新增用真实 QML 控件测试分组、组不能绘画、组内新层、折叠/浮窗保持、组 opacity/移动/锁、菜单移出、撤销/解组、保存重开。透明背景测试抓取实际窗口像素，检查四个方格白/灰交替、缩放正方形、笔触遮盖、两个图层全隐藏、导航一致及 PNG alpha=0。

常用 `build/qt` 构建和六组 CTest 也通过（`groups-native-build.log` / `groups-native-tests.log`）。原生 Windows 图形后端执行两项新功能测试、截图并检查布局；日志 `groups-native-preview.txt`，截图 `artifacts/transparency-canvas.png` / `artifacts/groups-panel.png`。截图显示组 raw 缩略图、50% 组 opacity 的笔触及透明背景；归回浮窗会创建独立面板组，较小面板中的子行可滚动。

### 性能与范围

性能在构建/测试全部完成后逐项运行。固定原生 600 点负载：DPR 1.5、1529×1019 输出，进程累计 CPU 359.375ms，画面间隔 p50/p95 16/17ms，追上最终修订 32ms，GUI 定时器 p95 9ms。上一轮 CPU 328.125ms、p95 同为 17ms；单次测量有波动，不承诺新增功能无成本。该数值含启动/退出和全部线程，不是任务管理器瞬时百分比。报告 `artifacts/groups-ui-performance.json`。

核心 120 帧、1800×1200：普通层平均 5.114ms / p95 5.499ms；相同笔触放入两级隔离组平均 5.729ms / p95 7.420ms。均为缓存渲染，13152 命中 / 369 未命中，10003024 字节 / 122 项；日志 `groups-flat-performance.log` / `groups-nested-performance.log`。复杂模式/大量组/冷页负载不能由此推导，Rust GPU 尚未实施。

8K 单笔普通层：绘画 3616.697ms、提交 252.372ms、冷/热概览 432.858/9.652ms、undo/redo 285.762/274.860ms；16384 live 瓦片逻辑 1GiB、驻留 256MiB。完整撤销/重做和像素位比对通过；日志 `groups-8k-performance.log`。

尚未实现穿透组、蒙版、选区、一般变换、ICC/GPU/PSD，真实数位板及 macOS/Linux 仍待对应阶段验证；不等同于 Photoshop 私有算法一致性。

```sh
# 激活平台编译器、Rust、CMake、Qt 后在项目根目录
python tools/check.py
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
./build/qt/bin/Release/drawverse.exe

# 性能测量逐项运行
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/groups-ui-performance.json
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked -- --groups
cargo run --manifest-path core/Cargo.toml -p paint-render --example paging_bench --release --locked
```


## <a id="layer-search-tools-validation"></a>搜索与快捷键最小验证

### 2026-10-13：面板保持打开时恢复搜索输入

问题在图标展开的独立 `PanelFlyout` 原生窗口复现：`WindowDoesNotAcceptFocus` 使 `requestActivate()` 被 Qt 拒绝，键盘仍送到主窗口；控件局部焦点不能替代原生窗口激活。修复只移除可编辑面板的此标志，保留原有无边框窗口和停留行为。

仅新增并执行 Qt 用例 `layerSearchRefocusAfterToolsAndCanvasBlank`，Windows 原生 windows 平台、software、缩放 1：停靠面板及图标展开面板分别连续 3 轮“搜索→工具→搜索→画布外部空白→搜索”，真实鼠标点击与键盘输入；展开面板的按键发送到操作系统当前焦点窗口，检查原生焦点归属、查询保留、B 留给文本、原工具不变、面板持续可见和搜索控件实例不重建。

修复前该用例复现原生焦点归属错误和 Qt 拒绝激活的警告；修复后 1 项功能测试通过（含 init/cleanup 共 3 passed），0 failed、0 warnings。Release 构建和 `git diff --check` 通过；本轮无 Rust/ABI 改动，没有执行无关测试或全量检查。报告：`artifacts/search-refocus-native-1.txt`。

2026-10-12，Release 构建成功，生成 ABI 头一致性检查通过；无核心或 ABI 行为修改。

Windows 原生 Qt、100% 缩放、software 后端，仅执行以下两个用例：

- `layerContextClipboardFocusShortcutsAndLowerEdgeDrop`：名称大小写与首尾空白过滤、无结果提示、折叠组祖先和组名匹配子树、清空恢复折叠状态；画笔名称过滤及搜索结束；搜索框 Delete/字母留给文本，Esc/Enter/点击工具恢复画布焦点；画布焦点下 Ctrl+C/V，面板 Ctrl+J/E/G、Delete；移除拷贝粘贴菜单与液化工具栏入口，保留复制操作及拖放回归。
- `liquifyCanvasTransactionOptionsAndDocumentLock`：滤镜进入、回车确认单条历史、Esc 取消、浮动画布详情栏及原有参数、鼠标/数位板和文档锁定回归。

两个用例通过，无 QML 警告。日志：`artifacts/search-tools-native-1.txt`。未运行全量 `tools/check.py` 或核心测试。

重现：配置 Qt 插件路径后，设置 `QT_QPA_PLATFORM=windows`、`QT_QUICK_BACKEND=software`、`QT_SCALE_FACTOR=1`，运行 `qt_ui_tests.exe layerContextClipboardFocusShortcutsAndLowerEdgeDrop liquifyCanvasTransactionOptionsAndDocumentLock`。


## <a id="layers-validation"></a>图层控制模块验收

2026-10-08，Windows 11 x64 / MSVC / Rust 1.99.0 / Qt 6.8.3。设计见 [layers-design.md](../layers/layers-design.md)，正式 ABI 见 [契约](../../contracts/ffi/abi.md)。用户已澄清：第一个锁为透明像素锁；“图层样式”仅指混合下拉，本轮不实施 fx。macOS / Linux、最低工具链及真实数位板仍待跨平台验收，Python 插件最后。

本轮实现：

- 三种锁：透明像素锁逐位保留 Alpha，不增加透明区域，不削减半透明边缘，橡皮擦不产生变化；位置锁只禁止移动；完全锁禁止绘画、移动、删除、opacity/fill/blend/seed 修改，仍可显隐、选择和解锁，撤销/重做不受锁限制。
- 27 种混合模式的实际线性预乘颜色合成，透明源/目标正确处理；溶解使用持久化种子和坐标噪声，保存重开不因层 ID 重新编号改变。fill 与 opacity 独立保存；当前作为内容透明度相乘，PS 特殊八种 Fill 曲线未实施，不承诺 PS 逐像素一致。
- 整数偏移保留画布外内容，移出再移回不丢像素，移动后可写入有符号局部瓦片。V 选择移动工具，拖动松手提交一个历史项，方向键 1px / Shift 10px，Esc 取消；拖动阶段暂不实时预览移动结果。
- QML 顶部混合、不透明度、三锁、填充；百分比支持 0..100 键入与弹出滑条，拖动松手只产生一个历史项。紧凑列表提供眼睛、真实缩略图、名称、锁状态、名称搜索、新建/删除；同一组件支持停靠/标签组合/独立浮窗。
- ListView 按可见行创建；仅可见委托请求 64px 原始内容缩略图，安静 200ms 后一个任务依次更新，绘画/新修订取消。只克隆目标层元数据，不在 publication 或每个笔触点复制全部瓦片；PNG 编码在 backend worker。纯透明、隐藏、fill=0 图层不触发无效合成，零填充层跳过冷页读取。
- ABI 1.4.0 兼容新增 LayerAppearance=32 字节、配置读取/提交、移动、背景预览接口，旧结构/符号保留。UI 仍只通过 PaintCoreClient/C ABI 访问文档，重算不进 UI 线程。
- OpenRaster 标准 15 种 Normal/颜色混合名称读写；DrawVerse 层扩展 v1 保存 fill、blend、locks、整数位置、原 opacity、local 坐标与 seed，保留画布外像素。未知版本、非法字段、冲突混合明确拒绝。层像素仍是 8-bit sRGB，特殊模式的标准 composite-op 为 src-over；外部应用忽略扩展后的逐层合成可能不同，mergedimage 为正确最终预览。保存仍受既有边长、像素/归档预算，包括移出画布后扩展的层位图边界；失败保护旧文件。

验证：

- 完整 `python tools/check.py`：133 项 Rust 测试，fmt、clippy -D warnings、doc test、release 构建、cbindgen 一致性全部通过；日志 artifacts/layers-full-check.log。
- 核心覆盖透明锁半透明跨瓦片/橡皮擦/透明区域不分配，位置/完全锁拒绝且无部分修改，解锁/显隐/撤销，独立 fill/opacity/no-op/非法参数，移动后负坐标绘画与取消，冷页及磁盘编码历史删除恢复完整配置。混合有独立数值期望与 alpha 边界，27 种模式保持有限预乘值。
- 渲染覆盖配置、位移、fill、溶解及全部混合改变后的缓存失效、LOD 0/1/3/7、与逐像素文档采样及无缓存输出比对，undo/redo；另外 pin 底层并监测 page_reads，验证 fill=0 的冷图层没有被加载。
- 文件覆盖标准外部 SVG 混合导入/再保存、扩展回环、隐藏/锁/位置/负瓦片与画布外内容、版本/flags/模式/坐标冲突拒绝，既有四格式、归档预算及原子保存回归保持通过。
- FFI 共 34 项回归；旧布局、32-byte 新 DTO/偏移、publication 过期、非法参数先于入队、输入同步复制、actor 锁错误、预览 raw-content 与槽/尺寸限制。真实 C11/C++20 各 static/shared 共四组通过。
- Qt Test 18 个功能项（加初始化/清理共 20）通过；完整 CTest 六组、两倍 DPI 均通过。实际 QML 百分比输入/滑条一次提交、混合/三锁/显隐、浮窗内解锁、鼠标移动/键盘步进/位置锁/取消，async 保存重开与后台缩略图回环通过。常用 build/qt 原生目录同样六组通过；日志 layers-native-build.log / layers-native-tests.log。
- 原生 Windows Qt Test 实际调用 C ABI 画笔后截图，检查了控件、百分比、图层缩略图、眼睛与锁符号的布局/对比度；artifacts/layers-panel.png，日志 layers-native-preview.txt。

性能在构建/测试之外依次运行。600 点原生压感负载：DPR 1.5、1529×1019 输出，累计进程 CPU 328.125ms，画面更新间隔 p50/p95 16/17ms，最终画面追上 31ms，GUI 定时器间隔 p95 9ms。上一模块单次 CPU 234.375ms、再之前 375ms；本轮首次测量 437.5ms，优化普通合成/临时分配后改善。CPU 包括启动/退出与所有线程，不能视为任务管理器瞬时百分比，也不保证所有场景零额外开销；画面 p95 与上一模块同为 17ms。报告 artifacts/layers-ui-performance.json。

核心 120 帧 / 1800×1200 热缓存基准：平均 5.877ms、p95 7.419ms，13152 次命中 / 369 次未命中，约 9.54MiB / 122 条缓存项；日志 artifacts/layers-core-performance.log。这是固定简单笔刷场景，包含笔触、快照、渲染及释放。

8K 全幅单笔：绘画 3910.373ms、提交 273.334ms、冷/热概览 469.071/12.414ms、整笔撤销/重做 322.257/298.535ms。通用混合路径的初次冷概览 905.864ms，普通层专用路径恢复后为上述结果。16384 live 瓦片逻辑像素 1GiB、驻留 256MiB、初始后备区段 8MiB；旧快照/redo 保留后 16MiB。验证全幅不透明、概览正确、撤销重做逐位相等。日志 artifacts/layers-8k-performance.log。非普通混合、移动图层、复杂纹理的冷页/合成更昂贵，<8ms/120fps 仍需按负载验收，Rust GPU 尚未实施。

```sh
# 激活 MSVC / Rust / CMake / Qt SDK 后在项目根目录
python tools/check.py
cmake --build build/qt --config Release
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
./build/qt/bin/Release/drawverse.exe

# 性能测量按顺序运行
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/layers-ui-performance.json
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked
cargo run --manifest-path core/Cargo.toml -p paint-render --example paging_bench --release --locked
```

后续模块继续图层组/蒙版、选区和一般变换，之后色彩/GPU/PSD。fx、特殊 Fill 曲线另行设计，插件最后。


## <a id="masks-validation"></a>蒙版、拖放和默认背景验收（2026-10-08）

本轮完成图层/组的可编辑像素蒙版、拖入/移出组与行间排序、组名称行和真实缩进，以及默认不透明白色“背景”和中文图层编号。Rust 不依赖 Qt；Qt 只经 PaintCoreClient / C ABI 1.6 提交异步操作；插件仍最后完成。

### 操作

- 选中图层或组，点“蒙版”创建白色蒙版；选择其下方的缩进行，黑色隐藏、白色恢复、灰色部分显示，压感调整半径和流量。色板 #808080 对应约 50% 覆盖率。橡皮擦恢复显示；眼睛按钮禁用蒙版；删除仅移除蒙版，原内容保留。
- 顶部不透明度/混合/填充/锁继续控制所属图层，蒙版密度独立控制。所有变化可撤销/重做。位置/完全锁继承，组移动和删除包含蒙版。像素图层缩略图保留原始内容，蒙版缩略图显示黑白灰。
- 拖到组中间归组；拖到行上下沿排序；拖到列表底部空白区域移出到根列表底部。插入线和组轮廓显示落点，悬停折叠组自动展开，靠近边缘自动滚动。整组拖动包含子树，停靠与独立窗口共用操作。
- 组行只显示名称、眼睛和展开箭头；子层缩进 16 逻辑像素/级，蒙版再深一级。新建默认白色“背景”，后续默认“图层一、图层二……”；组和蒙版不占编号，当前文档删除后不回退编号。新建对话框可显式选择透明背景。全部隐藏及透明区域仍显示白灰棋盘格。

### 数据与文件

蒙版缺页为完全显示，alpha 存隐藏量，复用稀疏瓦片、分页和逐位无损历史。背景为有界隐式白色矩形，只对改动分配瓦片；1000000×1000000 初始背景零文档瓦片。全透明擦除瓦片仍是有效白底覆盖记录，重开和撤销不会意外恢复白色。透明像素锁可绘制隐式白底，保持擦除孔洞。

ORA 扩展 v2 保留可编辑节点、蒙版、背景及位置：drawverse/stack.xml 与原始 data/*.png 保存树，标准 stack.xml 引用 mergedimage.png 供其他阅读器查看合成结果。清单缺失、重复 ID、循环和尺寸冲突明确失败。普通无蒙版/隐式背景的 ORA 继续输出层栈。PNG/JPEG/WebP 导出合成，JPEG 按白色衬底去除透明。ORA 仍为 8 位 sRGB 图层，并非 32F 无损工程格式。

### 验证结果

`python tools/check.py` 完整通过：157 项 Rust 单元/集成测试，fmt、clippy -D warnings、文档测试、Release 构建和生成头检查；C11/C++20 × static/shared 四组链接运行；21 项 Qt 功能测试（加初始化/清理共 23 PASS）；两倍 DPI 的 6 项界面功能测试（共 8 PASS）。随后最新原生构建和全部六组 CTest 通过；没有跳过失败项。Python 插件未建立，未生成虚假 pytest。

新增回归覆盖黑白灰/压感/橡皮擦/密度与禁用、组遮罩、父锁、背景擦除/透明锁、冷页/磁盘删除历史、蒙版缓存及多 LOD、超大背景、ORA 可编辑回读和损坏清单、扁平导出、ABI 新命令与 DTO、浮窗实际 Qt 拖放事件及过时代际拒绝。跨语言 DTO 原大小不变；PaintLayerDrop=24 字节，生成头由 cbindgen 更新。

Windows 原生 Qt Quick/DPR 1.5 截图已经检查：[画布](../../artifacts/masks-canvas.png)、[浮动图层面板](../../artifacts/masks-canvas.png.layers.png)。新功能正常显示，主程序仍用 Rust CPU 渲染、Qt Quick 显示，不能称为 Rust GPU 加速。

### 性能与边界

最新原生 600 个输入样本：输出 1529×1019，帧更新间隔 p50/p95=16/17ms，GUI tick p95=9ms，追赶 24ms；全进程 CPU 500.000ms / 总墙钟 6101.3ms（包含启动和关闭）。第一次测量 578.125ms。此前透明背景场景为 359.375ms；本轮默认白色背景不同，不能宣称 CPU 已降低或逐场景零回退。交互更新 p95 保持 17ms。

1800×1200、120 帧核心基准包含输入、快照及完整 CPU 出帧：普通透明场景 p95=7.552ms；白底 + 两层隔离组 + 正在绘制蒙版 p95=9.771ms。复杂场景仍需优化以增加 120Hz 余量，不能宣称所有场景达到 8ms。缓存继续使用 Weak 身份，不把冷页全部驻留。

视口超过一百万源瓦片的隐式背景使用有界中心采样预览，极端缩小可能漏掉细节；常规画布保持精确 LOD 平均。每个节点最多一个像素蒙版，最多 16 级深度；暂未实现剪贴/矢量蒙版、蒙版永久应用、多选组合分组、穿透组。带蒙版的组直接解组会明确拒绝，需先删除蒙版；不会静默丢失效果。HDR/ICC/PSD/一般变换与插件没有在本轮伪称完成。

### 构建、启动与测试

在配置好 Rust、MSVC / Windows SDK、CMake、Ninja 的终端运行（其他平台使用对应原生编译器和 Qt SDK）：

```powershell
cmake -S . -B build/qt -G Ninja -DCMAKE_BUILD_TYPE=Release -DDRAWVERSE_BUILD_UI=ON -DCMAKE_PREFIX_PATH="<Qt SDK>"
cmake --build build/qt --config Release
& .\build\qt\bin\Release\drawverse.exe
python tools/check.py
ctest --test-dir build/qt -C Release -R "^(abi_|qt_ui_)" --output-on-failure
python tools/measure_painting.py build/qt/bin/Release/drawverse.exe artifacts/masks-ui-performance.json
cargo run --manifest-path core/Cargo.toml -p paint-render --example painting_bench --release --locked -- --white --mask --groups
```

验收初期，旧窗口运行导致标准路径的程序无法覆盖，因此先在 build/qt-masks 独立构建，没有中断旧进程。旧窗口随后自然退出，标准路径也已成功更新。现在直接启动 **build/qt/bin/Release/drawverse.exe** 即为新版；build/qt-masks 也保留相同源码的验收构建。Qt DLL/QML/platform 插件已随构建部署，最终原生截图和性能测量均使用标准路径程序。

原始记录：[完整检查](../../artifacts/masks-full-check.log)、[最新原生构建](../../artifacts/masks-native-build.log)、[标准路径构建](../../artifacts/masks-standard-build.log)、[原生测试](../../artifacts/masks-native-tests.log)、[原生截图测试](../../artifacts/masks-native-preview.txt)、[UI 性能](../../artifacts/masks-ui-performance.json)、[普通核心性能](../../artifacts/masks-flat-performance.log)、[蒙版核心性能](../../artifacts/masks-mask-performance.log)。本机 Windows 实测；macOS/Linux CI 尚待原定后续模块验收。


## <a id="menu-layer-batch-validation"></a>菜单分类与图层批量修复验收（2026-10-11）

行为与边界见 [设计](../layers/menu-layer-batch-design.md)，正式接口见 [ABI 1.13 契约](../../contracts/ffi/abi.md)。

### 修复与验证范围

- 多选原来只用于高亮，删除/拖放仍传单 ID；现在经共享 PaintCoreClient 批量接口提交一条核心命令。选中新组/新层会同步选中集合，避免删错旧选择；拖动选中行不覆盖多选，拖动释放不再触发单击重选。
- 新核心回归验证非连续多选顺序、蒙版随所有者、祖先/后代去重、循环/锁定/最后像素层拒绝，以及组删除的两个模式。多选删除保存移除节点及前后结构；磁盘历史撤销恢复像素，模拟暂存写入失败保留文档与 redo。
- ABI 输入即时复制、1–4096 有界且去重，非法参数清零 sequence；不存在 ID 的异步失败不部分修改。既有单层拖放也使用同一剪贴继承规则。
- 图像调整/画布旋转及滤镜模糊使用共享侧向悬停菜单；明确开启 hoverEnabled，固定 6×8 逻辑像素的箭头。原生窗口置顶与 Qt 6.5 独立宿主回退都纳入测试；菜单链外部点击统一关闭。
- LayersPanel 原来由同步 Loader 创建；现改为异步孵化，图层行保持 ListView 虚拟化，缩略图仍在后台生成。80 个真实图层首开测试测量打开调用与事件循环延迟，并限制实例化行数；缩略图变化不重建模型。
- 已检查实际分类子菜单与组删除对话框截图：`artifacts/menu-layer-batch.menu.png`、`artifacts/menu-layer-batch.group.png`（均为本地诊断产物，不提交）。

### 最终验证

- `python tools/check.py` 完整通过：6 项真实 Git 检出/工具测试、Rust fmt / Clippy / workspace 全目标及文档测试、Release 构建、生成头严格字节检查，以及 4 项 C11 / C++20 静态/动态 ABI 检查。CTest 6/6，无失败或跳过。
- Qt 6.8.3 普通界面回归 80/80，两倍 DPI 50/50。异步图层控件的既有测试等待实际创建；旧移动取消测试等待前一笔历史提交，避免把尚未完成的笔触计为取消操作新增历史。原有行为断言保留。
- Windows 原生渲染专项 6/6；原生两倍 DPI 专项 5/5。包含窗口菜单与独立宿主回退、相邻分类悬停、整条菜单关闭、原生置顶、批量真实 DropEvent、组删除三按钮、首次打开图层面板。
- 80 个真实图层首次打开：普通离屏测试调用 2ms、5ms 心跳最长间隔 12ms，仅实例化 5 行；两倍 DPI 和原生专项也保持 5 行。Windows 原生渲染调用 2ms、最长间隔 15ms；原生两倍 DPI 调用 2ms、最长间隔 16ms。这是本机回归测量，并非所有硬件的延迟保证。
- Qt 6.5 回退使用 Qt 6.8.3 强制关闭 windowPopupsAvailable 验证；没有安装实际 Qt 6.5 SDK，因此不声称已运行该 SDK。回退路径修正父菜单遗留定位偏移，路由原生弹窗抓取后的父菜单鼠标移动，并在创建时捕获字体/调色板，避免关闭菜单链时空对象绑定警告。
- `cmake --build build/qt --config Release` 完成可运行程序与 ABI 1.13 DLL 部署；真实 `drawverse --preview` 启动、三笔绘制、截图及正常退出成功。检查最终主窗、菜单和组删除对话框截图，无溢出或重复界面。

本地诊断：`artifacts/menu-layer-batch-final-check.log`、`artifacts/batch-native-windows.txt`、`artifacts/batch-native-highdpi.txt`、`artifacts/menu-layer-batch-final.png`。构建输出及诊断产物不提交。
