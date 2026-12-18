# 画笔库与分组验收汇总

本文合并自原 `docs/validations/brush/library/` 下的 21 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [原生笔刷库 ABI 验收](#brush-catalog-abi-validation)
- [Qt / 原生修订桥验收](#brush-catalog-bridge-validation)
- [Rust 笔刷库模型验收](#brush-catalog-validation)
- [分组状态原生准备验收](#brush-groups-abi-validation)
- [画笔组拖放排序验收](#brush-groups-drag-validation)
- [画笔库完整范围导出验收](#brush-groups-export-validation)
- [画笔分组包副本树导入验收](#brush-groups-import-validation)
- [笔刷分组Rust目录验收](#brush-groups-kernel-validation)
- [分组目录合并验收](#brush-groups-merge-validation)
- [分组包原生交接验收](#brush-groups-package-validation)
- [分组导入资源发布验收](#brush-groups-persist-validation)
- [Qt 分组状态验收](#brush-groups-qt-state-validation)
- [分组state20保存验收](#brush-groups-state-validation)
- [VBR分组清单与副本映射验收](#brush-groups-vbr-validation)
- [画笔导入导出保留分组验收](#brush-import-export-groups-validation)
- [原生共享图片资源 ABI 验收](#brush-resource-abi-validation)
- [图片笔尖身份/状态验收](#brush-resource-state-validation)
- [图片笔尖持久资源层验收](#brush-resource-validation)
- [原生来源准备桥验收](#brush-source-bridge-validation)
- [原生预设来源与v4状态验收](#brush-source-state-validation)
- [笔刷来源资源验收](#brush-source-validation)


## <a id="brush-catalog-abi-validation"></a>原生笔刷库 ABI 验收

2026-10-13：ABI 1.27 已接独立 PaintBrushLibrary 句柄、准确 revision 元数据/文字、参数编辑、选择、改名、副本与删除，以及捕获库预设的真实异步笔触入口。目录接口与文档无生命周期绑定。

相关验证：

- paint-ffi 全测试通过：24单元、32异步（新增开始笔触后编辑/删除/销毁库仍保留真实椭圆像素及撤销重做）、2目录 ABI（DTO布局、文本缓冲、过期读取、失败原子性、内置保护、句柄与core独立）、1文件、1回调。
- paint-core/paint-ffi 全目标 Clippy -D warnings 通过。
- cbindgen生成头字节检查和Release Qt/C/C++构建通过。C11/C++20静态/动态4项 ABI smoke 全通过，新增目录 DTO大小/偏移、创建、读取、参数编辑、过期读取、内置保护、副本与销毁真实调用。

日志 `artifacts/brush-catalog-abi-*`。没有把内核ABI验证冒充 Qt 镜像已迁移：当前 UI 仍使用既有参数桥，独立库的 UI 生命周期/持久化与资源接口为后续接入。图片包/ABR/动态/湿混仍未完成。本轮未运行完整 tools/check.py。


## <a id="brush-catalog-bridge-validation"></a>Qt / 原生修订桥验收

2026-10-13：ABI 1.28、旧参数状态 v1/v2 原子迁移、独立元数据编译池、准确不可变准备记录、Rust Begin等待、Qt共享库连接已接通。Qt参数是草稿，Rust拥有验证/编译后的定义；真实画布通过 prepared-preset入口执行。后台预览使用隔离原生库；后台保存采用Rust规范化有效参数，错误不覆盖文件。UI预设上限与内核统一1024，状态上限2MiB。

相关验证：

- paint-ffi/paint-io全测试通过。新增状态迁移/可执行像素/非法和未来字段拒绝/图片不被丢弃；准备任务 panic 变成明确错误、记录裁剪后旧Arc继续有效；异步起笔引用准确修订，在新提交和库销毁后仍保持椭圆像素。旧接口/目录/文件测试继续通过。
- paint-core/paint-ffi/paint-io全目标 Clippy -D warnings通过。
- Release Qt构建、生成头字节检查通过。8项相关原生 Qt测试通过（含初始化/清理10 pass），新增即时设置后起笔、笔内编辑不改当前笔、下一笔新方向、坏UUID迁移保留原INI并显示错误/恢复合法库；VBR/共享文档/关闭写入者/光标/旧预设/实际预览测试继续通过，无QML警告。
- C11/C++20静态/动态4项 ABI smoke通过，新增canonical-state/prepare/prepared-state真实调用。

日志 `artifacts/brush-bridge-*`。未运行完整 tools/check.py，不能据此声明全仓库全项验收。该桥当前迁移程序预设；图片持久资源、VBR图片、ABR、动态/平滑/湿混仍是完整目标的未完成部分。


## <a id="brush-catalog-validation"></a>Rust 笔刷库模型验收

2026-10-13：已实施 BrushSettings/BrushPreset/BrushCatalog。预设创建和修改先验证编译，再发布不可变修订；默认4笔刷与原参数保持一致；选择、编辑、改名、副本、删除、批量导入和1024容量检查在 Rust 执行。图片资源按共享 Arc 去重预算（默认128MiB），失败不改库。VBR 程序参数通过同一 BrushSettings 生成执行定义。

验证：4项目录模型测试通过，覆盖旧参数兼容、编辑及旧快照、身份/名称/批次失败原子性、删除/副本/选择、容量、资源存活、共享预算与编辑/导入拒绝；VBR 4项回归继续通过；paint-core 全目标 Clippy -D warnings 通过。日志 `artifacts/brush-catalog-*`。

边界：尚未提供原生库 ABI，Qt 库仍是现有镜像/存储实现，不能宣称迁移完成。图片资源交换、全应用资源预算、ABR、动态曲线/平滑/湿混仍待实现。本模块没有改动 Qt/ABI，没有创建未存在层的虚假测试。


## <a id="brush-groups-abi-validation"></a>分组状态原生准备验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-abi-design.md)。ABI1.54新增PAINT_FEATURE_BRUSH_GROUP_STATE（bit49）和paint_brush_library_prepare_state_groups，允许完整state20及旧参数。共用Recipe/准确票据/来源凭据/冷重建/current与mutate采用；旧四类准备仍拒绝有组状态，四旧包读写保护不解除。state20/VBR1.24不变。

实际结果：

- 新公开API 2项通过：嵌套/空组/相同名称与完整关闭湿混双色/起收笔参数，prepared_state准确字节；切换当前目录到另一平状态后持有分组票据，实际两笔普通/湿混双色像素、双载色中心/修订、单历史与undo/redo与Rust参考一致。版本54/bit49真实查询，空JSON指针和非法句柄清零sequence且有效旧票据保持。
- 新原生准备1项通过（启用/关闭两组）：实际ABR6/2导入的图片/来源，主/副/纹理共享图片与关闭参数；准确state20字节和来源凭据，mutate先采用准备状态再改组名，旧快照组名保持。未知模型、降级version19和坏JSON失败保持当前；清退图片票据缓存后，按原Groups支持级别冷重建仍恢复完整树/资源/源ID，原ABR字节保持。
- 旧保护5项通过：四种旧准备拒绝有组/旧策略，旧包入口拒绝分组且不装资源，旧湿混/起收笔/双色策略保护保持；原有湿混双色公开API 3项通过。
- paint-ffi全目标Clippy（警告视为错误）通过，生成头由paint-api-gen生成且Release检查一致；Windows Release构建成功。C/C++ static/shared 4项ABI通过，共用smoke直接链接并调用新符号验证参数拒绝/sequence清零，C检查54与新能力位。不是仅用旧符号测试新导出。
- 旧Qt 2项包/图片实际绘画重开回归通过（init/cleanup计为4 passed），不冒充分组Qt验收。跨平台与整体数位板手感后置。

首轮新公开用例误把点字段放到PaintCommand顶层导致编译失败，改用已有PaintPoint DTO后两项通过；未修改生产输入语义或缩减像素/历史验收。

本机日志artifacts/brush-groups-abi-{public,native,legacy,old-public,header,clippy,release,release-final,qt-console,abi}.log及brush-groups-abi-qt.txt，不入库。后续仍须专用VBR分组包交接、原生组织操作及Qt完整镜像/管理/重置基准，能力名只声明GROUP_STATE。

同步前确认DrawVerse未运行，开发目录exe/DLL已同步为验证构建并核对哈希。


## <a id="brush-groups-drag-validation"></a>画笔组拖放排序验收

2026-10-18，Windows，对应[设计](../../brush/library/brush-groups-drag-design.md)。本阶段只验证 Qt 组织排序和界面加载，不改 state/VBR/ABI。

2026-10-18 拖动修复：画笔库按图层列表的模式处理位置调整——拖到组中部显示整行边框并进入组，拖到条目上半/下半显示上方/下方插入线；列表 delegate 的鼠标区域启用 `preventStealing`，拖动开始后暂停 ListView 滚动，避免竖直手势被列表滚动吞掉；拖动靠近列表上下边缘自动滚动，空区/底部区域可移回根目录，释放/取消都会复位拖动状态。QML 实际加载与组树搜索回归通过；真实鼠标跨行拖放仍未自动化。

- `qt_ui_tests.exe brushGroupsQtOperationsAreAtomicAndPreserveOrder` 通过：指定位置移动预设与组、同父索引修正、组移动回原组、环移动拒绝以及原有删除/重命名原子行为。
- `qt_ui_tests.exe brushGroupsAppearInLibraryTreeAndSearchKeepsParent` 通过：真实加载 `Main.qml`/画笔库面板无 QML 警告，搜索仍保留父组。
- Windows Release 构建和既有 C/C++ ABI 烟测通过；组织文件仍为 state20/VBR1.24，未新增字段。

边界：Qt 测试覆盖拖放调用的 C++ 排序 API 和 QML 加载，未用真实鼠标自动化模拟整段跨行拖放；实际拖放命中区域与窄列视觉由用户验收。没有运行全量 `tools/check.py` 或跨平台验收。


## <a id="brush-groups-export-validation"></a>画笔库完整范围导出验收

2026-10-18，Windows，对应[设计](../../brush/library/brush-groups-export-design.md)。本阶段只新增完整范围导出，不改 ABI/state/VBR。

- Qt `brushAllPackageExportPreservesTreeAndStableIds` 通过：ordered-package-v1、全部预设数量、内置 ID 不含 `round-*`、UUID 唯一、组数量与组织树一致；真实 `PaintCoreClient::exportAllBrushes` 经 ABI1.55 写入 `.vbr` 成功。
- 既有画笔组增删/排序、双色、喷枪和画笔库面板加载回归通过；Windows Release 构建及 C/C++ ABI 烟测通过。

边界：完整范围导出已由后续[分组包导入验收](library.md#brush-groups-import-validation)完成闭环；没有运行全量 `tools/check.py` 或跨平台验收。


## <a id="brush-groups-import-validation"></a>画笔分组包副本树导入验收

2026-10-18，Windows，对应[设计](../../brush/library/brush-groups-import-design.md)。本阶段完成 Qt 分组包副本树合并，不改变 state/VBR/ABI。

- `brushAllPackageExportPreservesTreeAndStableIds` 通过：完整导出后导入到已有同名组的另一库，预设数、组数和导入的 `Export copy` 保持；导入组有内容，同名旧组不被覆盖；连续导入两次仍生成两组副本树。
- `vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval` 与 `wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels` 通过：平包经分组读入口返回显式平根后仍能导入图片/湿混双色资源并执行真实像素。
- `brushGroupsQtOperationsAreAtomicAndPreserveOrder` 和画笔库面板加载测试通过；完整导出/导入测试连续运行六次稳定。Windows Release 构建与 C/C++ ABI 烟测通过。

边界：未自动化真实鼠标点击导入按钮或跨进程文件监视；文件选择/错误提示沿用既有导入路径。没有运行全量 `tools/check.py` 或跨平台验收。


## <a id="brush-groups-kernel-validation"></a>笔刷分组Rust目录验收

2026-10-17，Windows。对应[设计](../../brush/library/brush-groups-design.md)。本阶段完成不可变组织模型和真实BrushCatalog操作，未接有组状态的保存交换、原生操作和Qt文件夹界面，不宣称分组已可跨重启或VBR往返。

BrushOrganization持有有序根/组子项及深度优先预设投影，BrushCatalog.ids与其同步。组UUID/名称、唯一成员和可达性/层级/数量限制均在发布前验证；编辑组织不重建BrushPreset、程序或资源。已有平目录默认与恢复顺序保持。组内复制/批量导入、成员移位、解组和级联删除通过候选状态原子采用，成功仅推进一次revision，无变化保持原Arc与revision；内置预设子树保护和选中删除回退沿用既有语义。

实际结果：

- 新组织集成6项通过：混合根/子组的DFS顺序、组移动与成员提升后的实际ids、快照保留、同名组/重命名无变化；环/自身/后代移动、多父/重复/孤立/未知引用、身份冲突、非法位置/名称/UUID及不完整成员集合均拒绝且原状态/Arc保持。
- 准确边界：8层组可含预设，第9层拒绝；256组加1024预设/1280条目可用，再增组或预设拒绝；非法原始组织超条目及81字符组名拒绝，80个Unicode字符接受。树遍历使用有界迭代栈。
- 复制追加选中预设所属组并保留来源/共享不可变资源；普通导入仍追加根、显式导入追加组，重复/组ID冲突/未知目标和资源预算失败均不半导入。删除单成员保留空组，解组原位提升子项/保留顺序，级联含内置成员整项拒绝。真实图像笔尖在途捕获在用户子树被删除后仍完成，完整像素/单历史及undo/redo与参考保持。
- 新修订边界单元1项通过：revision耗尽时复制、移动、删除成员和整个子树在候选修改后仍不发布；真正无变化的组织替换和组名规范化可成功而不推进修订。
- 原目录集成5项通过，覆盖参数/来源/捕获、原子导入/复制/删除、1024容量和共享资源预算；默认平目录行为保持。
- 旧状态IO共5项通过（新保护1/旧4）：有组（包括空组）编码明确Unsupported，旧未知groups字段拒绝；解组后原始平目录字节完全相同，平根重排可准确保存/恢复且不升级格式。唯一接收BrushCatalog的旧序列化入口已保护；既有显式包JSON解析边界保持。本阶段没有新增任何可读的分组JSON字段或包能力。
- 既有公开原生目录2项通过；paint-core/paint-io/paint-ffi全目标Clippy `-D warnings`通过。最终Windows Release/生成头字节检查及4项C/C++ static/shared ABI通过，无ABI/state/VBR版本变化。
- 既有Qt程序预设/真实预览/光标/像素持久化及图片导入/在途捕获2项通过（含init/cleanup为4 passed）；它们仍使用平目录，不是分组界面验收。未跑无关全仓、跨平台或整体硬件手感；后者由用户自行进行。

本轮必要验证没有出现编译或运行失败；Release后仅补强外部组织测试的非平凡重排断言并重跑6项/全目标Clippy，生产源码未再改变。本机日志：`artifacts/brush-groups-{core,revision,old-catalog,io,ffi,clippy,release,abi}.log`及`brush-groups-qt.txt`/控制台日志，不入库。

下一阶段定义并接通有界组织状态/包清单、旧字节与降级保护、整树副本映射和资源/来源/重置基准往返；原生准确入口和Qt分组随后接。当前仍不从[剩余清单](../../planning/brush-system-remaining.md)移除VBR分组。


## <a id="brush-groups-merge-validation"></a>分组目录合并验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-merge-design.md)。完整有序子树可插入现有目录根或指定组位置，组/预设跨角色冲突、投影不一致、合并后容量/深度和资源预算均在候选采用前拒绝。一次成功只推进一次revision；首个新预设选中，纯空文件夹保留原选择，完整空输入是校验目标位置后的无变化操作。旧平批量导入/同组复制复用同一事务。

实际结果：

- 新核心4项、既有分组6项和目录5项通过。新用例覆盖根/组内连续插入与DFS、同名/空文件夹、旧组织及预设Arc保持、在途笔触/像素及历史、空输入无变化、未知目标/位置、重复预设/组和双向跨角色冲突、输入预设顺序不符、合并深度超过8、组数超过256、预设超过1024、资源预算失败。失败检查revision/选择/树Arc与所有已有预设Arc保持。
- 修订耗尽单元1项通过：新增纯空文件夹合并在u64::MAX拒绝，完整空输入仍可无变化成功；已有修改失败保护保持。
- IO三目标21项通过：state 5、湿混双色交换7、VBR图片9（含新增真实包合并1）。实际程序/图片分组包经encode/decode后合并，保留主图片Arc及已有预设Arc；重复导入、取消、位置错误保持目标身份。既有三图片/真实ABR来源用例增加实际合并，验证源ID、分组和完整执行设置，真实两笔像素、全部双载色格点与历史与包定义一致；平包分支同样经过合并，不只验证新分组路径。
- paint-core/paint-io/paint-ffi全目标Clippy（警告视为错误）通过。Windows Release/ABI及旧Qt结果在最终记录补充。无ABI/state/VBR版本变化，旧原生保护继续保留。

首轮新像素用例误用了不存在的composite_rgba8方法，改用实际逐像素和历史API；修订边界用例变量遮蔽导致编译失败，改名后单项及全目标Clippy通过。未隐藏这些编译失败；生产逻辑没有因失败缩减验收要求。

这是Core与VBR的内存导入事务，不是完整用户文件导入。资源/来源耐久文件的暂存与失败清理、完整原生交接/Qt分组管理和重置基准全链仍待后续；跨平台及整体数位板手感由用户后续验收。

本机日志artifacts/brush-groups-merge-{core,revision,io,clippy,release,qt-console,abi}.log及brush-groups-merge-qt.txt，不入库。

最终Windows Release及生成头一致性检查成功，4项C/C++ static/shared ABI通过。两项既有Qt回归vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval、wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels通过（含init/cleanup为4 passed）。它们验证既有用户路径保持，不作为分组Qt支持的证据。


## <a id="brush-groups-package-validation"></a>分组包原生交接验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-package-design.md)。ABI1.55新增BRUSH_GROUP_PACKAGE（bit50）及显式package_read_groups/package_write_groups。交接为ordered-package-v1封装，包含完整package和必需organization；整体2MiB上限、严格模型/字段/参数及DFS投影检查。VBR1.24和state20不变；旧四类读写仍拒绝分组，不向旧Qt返回丢组的平JSON。

实际结果：

- IO三目标33项通过：vbr_image 12（含新交接1）、vbr_source 14、湿混双色交换7。新交接用例覆盖平/组/程序包、组织与参数规范字节、旧平Package隔离、null/未知字段/非字符串和未知模型/缺少组织/错误投影与2MiB预算拒绝。交接类型不开放未验证Deserialize构造，公开JSON入口和明确构造均校验。
- 新原生整链1项通过，包含平包与嵌套/同名/空文件夹两种分支。实际ABR6/2来源加主图片/纹理和源基线图片资源，经新目录容量探测、短输出哨兵不变/资源零安装、正式读入完整封装且当前库保持、资源来源安装、原子写回、包重开与实际绘画/undo/redo像素比较。原ABR与全部来源记录字节保持；错误平JSON写新接口拒绝且原目标keep字节保持。继而专用state20准备保留完整状态/源ID，证明交接与准备可串联。
- 旧原生保护5项及既有湿混双色公开API 3项通过。新入口没有解除四旧入口的版本/策略保护，也没有自动把包替换为当前库。
- [交接Schema](../../../contracts/brush/library/brush-package-handoff.schema.json)复用VBR1.24预设与组织定义，经Draft202012Validator/显式本地引用注册验证；[合法例](../../../contracts/brush/library/examples/brush-package-handoff-valid.json)与真实writer结构一致，[非法null例](../../../contracts/brush/library/examples/brush-package-handoff-invalid.json)同时经Schema和Rust拒绝。Schema描述结构/数量，预算、投影和全局树语义仍由Rust校验。
- paint-io/paint-ffi全目标Clippy（警告视为错误）通过，生成头由paint-api-gen生成。Windows Release/4 ABI/旧Qt结果见最终记录；不扩展为跨平台或硬件验收。

容量足够后的资源安装仍使用共享内容寻址缓存，磁盘失败可能留下合法未引用文件；当前库不半采用，文件保存使用原子目标替换。该特性是包交接，不是完整Qt导入事务：整树副本ID映射、目标目录合并/准备采用以及Qt完整镜像/重置基准和分组管理仍需用户入口整合。

本机日志artifacts/brush-groups-package-{io,native,legacy,old-public,schema,header,clippy,release,qt-console,abi}.log及brush-groups-package-qt.txt，不入库。

最终Windows Release及生成头一致性检查成功。C/C++ static/shared 4项ABI通过，两种语言共同直接调用新读写符号并验证错误输出，C检查ABI55和新能力位；旧Qt的VBR图片导入/真实绘画移除原件、湿混双色VBR新库重开2项通过（含init/cleanup为4 passed），不当作Qt分组用户验收。


## <a id="brush-groups-persist-validation"></a>分组导入资源发布验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-persist-design.md)。ImageBundle::import_into_catalog_persisted先在私有候选中完整合并，再保存所有PNG及来源，最后检查取消并一次采用目录。当前目录在任一错误时保持原样；共享内容寻址文件沿用已有临时文件/sync_all/不覆盖发布和内容哈希检查。无ABI/state/VBR变化，旧原生有组拒绝继续保留。

实际验证：

- 最终IO五目标40项通过：brush_resource 9、brush_source 8、brush_state 5、brush_wet_dual_exchange 7、vbr_image 11。新增VBR资源发布2项覆盖实际程序/图片分组包、新目录持久化及全新ResourceStore重开，state字节/组织/图片覆盖保持；位置错误、预先取消、目标目录资源预算不足在写文件前拒绝；既有同名哈希PNG损坏不覆盖、不改变选择/revision/组织及全部旧预设Arc；修复后成功导入，重复导入失败且合法资源保持。
- 既有实际ABR6/2与三图片用途/湿混双色用例改为调用真实持久化入口，包含平包与分组映射包两种分支。完整导入目录state从全新ResourceStore和来源上下文恢复，组织与state字节一致，真实两笔像素/全部双载色格点/undo与redo历史一致，原ABR字节保持。此用例已计入7项，不额外计数。
- 同一用例的有组分支增加两个实际磁盘故障：sources路径被普通文件占用（PNG已发布）、已有来源记录内容损坏（原ABR已发布）。两次均拒绝目录采用，选择/组织Arc/revision保持，阻塞文件/损坏记录不被覆盖，合法PNG/原ABR保持准确字节，没有遗留临时文件。移除测试阻塞后重试成功，实际绘画保持。已发布未引用的合法缓存保留是设计行为，不声称多文件整体回滚或安全GC已经实现。
- paint-io/paint-ffi全目标Clippy（警告视为错误）通过。Windows Release/生成头、ABI及旧Qt结果见最终记录。未扩大到无关全仓或硬件验收。

此入口保证“资源先落盘，目录后采用”，不自行保存Qt偏好或state文件，也不提供新的原生交接/Qt分组功能；后续需串联准备票据/准确来源捕获和完整重置基准。来源/资源公共缓存不能按本次失败清单直接删除，否则可能破坏另一成功导入，独立GC仍待有所有权证据后设计。

本机日志artifacts/brush-groups-persist-{io,clippy,release,qt-console,abi}.log及brush-groups-persist-qt.txt，不入库。

最终Windows Release及生成头一致性检查成功，4项C/C++ static/shared ABI通过。旧Qt两项vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval、wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels通过（含init/cleanup为4 passed）；它们不是分组用户界面验收。同步前检测到DrawVerse正在运行，因此未替换build/qt/bin/Release下的exe/DLL、未终止用户进程；本次新构建在build/verify-ui/bin/Release。


## <a id="brush-groups-qt-state-validation"></a>Qt 分组状态验收

日期：2026-10-17。本文先记录 ABI1.54 state20 在 Qt `BrushLibrary`、`PaintCoreClient`、设置持久化和画笔库树显示的镜像；后续补充同一入口的上下文菜单分组管理。分组包专用操作不在本文范围内。

### 已验证

- `BrushLibrary` 对 ordered-tree-v1 组织树进行严格校验：稳定 ID、DFS 顺序、嵌套深度、重复成员、环、孤立成员、容量和空组均受限；非法输入保持原状态。
- 非空组织使用 state20，并完整镜像到 `snapshot`、`catalogSnapshot`、`resetState` 和 `applyNativeCatalog`；显式平组织可规范化为空组织，未分组状态继续保持旧字段行为。
- 复制预设追加到源预设所在的直接组，删除预设只移除叶子并保留空组；重置只恢复参数基准，不移动组织位置。平包和 ABR 导入保留现有组织并将新预设追加到根。
- `PaintCoreClient` 的准备、后台 canonical state 回写和重启恢复均保留 organization 字段，并使用 `paint_brush_library_prepare_state_groups`。
- 画笔库面板消费 `organization` 的 ordered-tree-v1 投影：组行显示在子预设之前，嵌套预设按深度缩进；搜索只保留匹配预设及其必要的父组，平铺旧状态仍按原顺序显示。
- 组和预设的右键菜单支持新建根组/子组、改名、移动到其他组或根目录、解散组及级联删除；底栏按钮可以新建根组。
- Qt `BrushLibrary` 操作先构造候选树，再统一规范化和校验后采用；非法移动、内置画笔级联删除和空白/超长组名均保持快照不变。解散组会把子项插回原位置，级联删除会同步清除自定义预设及其重置基准。
- 空组在未搜索时保留在库树中；搜索时仍只展示匹配画笔及必要父组。移动和创建通过菜单完成，目前没有拖放排序交互。

### Windows 最小结果

Release 构建通过。QtTest：

- `brushGroupsState20MirrorBaselinesCopyDeleteAndFlatImports`
- `brushGroupsInvalidTreesAreAtomicAndExplicitFlatNormalizes`
- `brushGroupsClientPreparationPixelsHistoryAndRestart`
- `brushGroupsAppearInLibraryTreeAndSearchKeepsParent`
- `brushGroupsQtOperationsAreAtomicAndPreserveOrder`

结果：6 passed，0 failed，0 skipped（含 init/cleanup）。

### 未完成

拖放排序、Qt 分组包整树副本合并及完整范围导出仍未接入。ABR 纹理资源可以导入并保留来源，但 ABR 内部纹理参数到执行引擎的完整映射仍未支持；兼容报告或来源保留不等于已执行。跨平台验收按当前计划后置。


## <a id="brush-groups-state-validation"></a>分组state20保存验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-state-design.md)。本阶段完成Rust组织DTO和状态保存恢复：state20/organization/ordered-tree-v1，显式根和组子项、空组/同名组及稳定ID。VBR仍最高1.23，分组包清单、整树副本映射、明确原生入口及Qt文件夹/重启保存尚待接，不能将此结果外推为完整分组用户功能。

DTO与运行内核共用树验证；根/子项最多1280、组记录256，核心限制总条目/8层及唯一成员、可达性和身份。反序列化拒绝未知字段/类型/null和非字符串模型，DFS预设投影必须与presets行序一致，非法组织在读图片或来源前失败。模型不含启用标记，空组仍属于有组数据并保留。state20没有组织或显式无组组织可按实际平参数规范化；有organization不能夹带到旧版本。

有组编码选择20，平目录仍选参数所需最低旧版本，解组及原平状态字节保持；组织字段缺失不引入null或改变旧字段顺序。其他已实现参数及关闭配置、图片三用途与来源读写均复用原算子。四类旧原生准备（Legacy/Wet/Taper/WetDual）在采用前明确拒绝任何有组目录，保留当前状态，尚未给旧Qt开放新数据。

实际结果：

- 新组织状态4项通过：嵌套/空组/同名/完整关闭湿混、平滑和起收笔参数的规范字节往返；版本降级/未来版本、null/未知字段/错误kind/model类型、重复或失联/环和非法名称/ID、行序歧义拒绝；序列化列表1280/256、深度9拒绝；显式无组20规范回旧字节；合法和非法契约示例同时经Rust验证。
- 新真实资源来源1项通过（启用/关闭湿混两组）：实际ABR6/2 fixture导入，主/第二/纹理共用实际PNG、源档案及两组目录/同名/空组/同组副本写成state20；资源和完整来源写入新目录，删除原PNG后decode_captured恢复组织及全部状态字节，来源原始ABR字节保持；两笔真实像素、全部双载色格点及undo/redo历史与原定义一致。此处是状态+资源目录交换，不是VBR分组包。
- 最终IO四目标共20项通过：新组织4、基础状态5（含更新的分组状态用例）、来源状态4、湿混双色交换7（含上述新用例/既有6）。旧1–19参数/来源与VBR1.23边界继续通过，不将交叉提及的用例重复计数。
- 新原生保护1项通过，包含空组/有成员组×四类旧准备，最终任务结果Unsupported且当前目录编码保持；没有假成功采用后再丢组。
- Organization JSON Schema和合法/非法结构例通过Draft202012Validator；Schema描述结构和列表上限，环/成员全局唯一/总条目/深度和实际预设集合仍由Core验证。见[Schema](../../../contracts/brush/library/brush-organization.schema.json)、[合法例](../../../contracts/brush/library/examples/brush-organization-valid.json)、[非法例](../../../contracts/brush/library/examples/brush-organization-invalid.json)。
- paint-io/paint-ffi全目标Clippy `-D warnings`、最终Windows Release/生成头检查与4项C/C++ static/shared ABI通过。旧Qt程序预设/持久化/实际预览与图片导入/在途捕获2项通过（含init/cleanup为4 passed）；未跑无关全仓、跨平台或整体硬件验收，硬件手感由用户自行进行。无ABI或VBR版本变化。

复核发现首稿使用Serde单值枚举会接受`{"ordered-tree-v1":null}`对象模型，补充用例明确复现失败，改为严格字符串+值检查，随后重新运行全部相关IO/保护/Clippy/Release/Qt/ABI。Schema工具首轮缺少运行时模块，复用现有ignored `.tools/schema-check`后校验通过，未新增依赖或隐藏失败。

本机日志：`artifacts/brush-groups-state-{basic,tests,source,native,legacy,final-tests,model-type,schema,clippy,release-final,qt-console,abi}.log`和`brush-groups-state-qt.txt`，不入库。下一步将此组织DTO接VBR清单、预设集合/顺序严格校验、UUID副本树映射和资源/来源往返，之后接原生/Qt完整用户入口。


## <a id="brush-groups-vbr-validation"></a>VBR分组清单与副本映射验收

2026-10-17，Windows，对应[设计](../../brush/library/brush-groups-vbr-design.md)。VBR1.24可保存ordered-tree-v1组织树，包括嵌套、空文件夹、同名组、稳定身份和顺序。旧groups槽仍必须为空；目录元数据不改变笔刷behaviorVersion或能力声明。ABI仍1.53，state仍20。分组的完整原生交接、目标库原子合并及Qt管理界面尚未接入，旧四类原生包读入口明确拒绝有组包，不宣称用户入口完成。

实际验证：

- 最终四个IO目标共33项通过：vbr 4、vbr_image 8（含新分组4）、vbr_source 14、brush_wet_dual_exchange 7。覆盖程序/图片笔尖、空组/嵌套/同名与顺序、规范化平组织旧字节保持、实际writer清单与契约合法例一致、旧minor/未来版本/null/错误模型/引用顺序和旧groups冲突拒绝。公开Package被改坏后保存失败且现有目标文件保持。
- 副本映射要求完整且新旧身份分离，包/预设/组之间不能撞ID；缺项、多项、非法UUID、重复、旧ID复用与取消均不改变原包编码。成功映射只改元数据，保留资源Arc和PNG字节、名称/顺序及完整参数，重开树保持。目标库冲突检查仍待后续导入事务，当前不是完整用户导入。
- 既有真实ABR6/2来源与三图片用途交换用例增加有组分支：写包/重开/整树映射后再重开，源ABR及来源记录字节保持；真实两笔像素、全部双载色格点与undo/redo历史匹配。资源/来源装入新目录后状态恢复仍匹配。此用例包含在上述7项中，不重复计数。
- 新原生保护1项通过：空文件夹和有成员组，两种容量分别调用四个旧包读入口，返回Unsupported/required=0且输出哨兵与资源目录保持；四个旧写入口拒绝新增organization根字段，原目标文件保持。写入保护测试使用organization:null验证严格字段拒绝，不冒充完整分组写入API。
- [VBR1.24 Schema](../../../core/crates/paint-io/tests/fixtures/schema-history/vbr/vbr-groups-v1.24.schema.json)经Draft202012Validator检查，[合法例](../../../contracts/brush/library/examples/vbr-groups-valid.json)通过、[降级非法例](../../../contracts/brush/library/examples/vbr-groups-invalid.json)拒绝。Schema描述结构和列表上限，树可达性/全局唯一/深度及预设投影仍由Core和IO检查。
- paint-io/paint-ffi全目标Clippy（警告视为错误）通过。Windows Release、4项C/C++ static/shared ABI及旧Qt两项包导入/真实绘画与重开回归结果见下方最终记录。未进行整体设备手感或跨平台验收。

首轮原生测试错误引用未依赖的serde_json，改为直接构造附加字段的JSON字节后编译/测试通过，未新增依赖。最终验收用例采用真实writer清单与独立契约文件对照；构造器补充完整验证后重新运行上述目标和Clippy。

本机日志：artifacts/brush-groups-vbr-{final-tests,native,clippy,schema,release,qt-console,abi}.log及brush-groups-vbr-qt.txt，不入库。

最终Windows Release构建成功，4项ABI全部通过。Qt的vbrImagePackageImportsIntoFreshStoreAndExecutesAfterOriginalRemoval和wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels通过（含init/cleanup为4 passed）；实际测试仍是旧平包入口，不作为分组Qt支持的证据。


## <a id="brush-import-export-groups-validation"></a>画笔导入导出保留分组验收

2026-10-18，Windows，对应[设计](../../brush/library/brush-import-export-groups-design.md)。验证范围为本阶段新增的 Qt 文件导入导出分组行为。

- `brushPackageImportWrapsFileNameAndKeepsInnerGroups` 通过：单笔刷位于 `Inner/Nested` 时导出，再以文件名 `Imported File` 导入，根目录出现外层组，外层组内保留 `Inner`，`Inner` 内保留 `Nested`，`Nested` 内保留导入画笔。
- `brushAllPackageExportPreservesTreeAndStableIds` 通过：导出全部画笔后以文件名 `all` 导入目标库，外层文件名组与原有 `Export group` 同时存在；重复导入继续保留原有组树，并增加独立外层组。
- 两条用例使用 Windows Release Qt 测试目标，临时目录置于 `artifacts/tmp-ui`；Release 构建成功。没有运行全量测试、实体数位板、跨平台或 GPU 验收。

ABR 导入使用同一外层组逻辑，但 ABR 文件不携带 DrawVerse 分组；带组织的 VBR 才可恢复内部组树。


## <a id="brush-resource-abi-validation"></a>原生共享图片资源 ABI 验收

2026-10-13：ABI 1.29，资源目录绑定/共享、PNG文件导入、准确v3准备已实现。重资源闲置记录保留配方并可重建；在途消费者和当前目录继续持有不可变资源。导入在caller后台线程执行，解码期间不持有全局句柄注册表锁。

针对性Rust验证：paint-ffi 27项单元、2项目录集成、1项资源接口集成通过。新增测试覆盖目录重复绑定/换目录拒绝且不创建目录、未绑定共享、错误解释/空输出不写资源、容量需求、资源ID文件、源库销毁后共享资源存活；旧修订释放/精确重建、原图删除后的孔洞绘画、被捕获票据存活。旧DTO保持原布局。

Release完整增量构建（含生成头检查）通过；C/C++静态/动态4项ABI烟测通过；paint-ffi/paint-io全目标Clippy -D warnings通过。日志：`artifacts/brush-resource-abi-build.log`、`artifacts/brush-resource-abi-tests.log`。本轮未运行完整仓库验证或Qt交互测试，因为未修改Qt行为。

Qt图片导入控件、图片光标、VBR资源归档与ABR尚未接入；本阶段不能视为图片笔刷用户流程完成。


## <a id="brush-resource-state-validation"></a>图片笔尖身份/状态验收

2026-10-13：内核覆盖资源可携带不可变PNG内容身份，资源Store验证并赋予ID；状态v3保存maskResource并在Rust加载资源后整批创建编译目录。旧v1/v2程序状态继续可读，无身份图片不允许伪装成可持久状态。

验证：图片内核5项/目录4项回归通过；资源6项和状态3项通过，新增图片ID/目录状态往返、删除原始导入PNG后仍实际绘出孔洞与旋转角点、错误版本/路径和目录预算拒绝、恢复后资源身份不变。paint-core/paint-io/paint-ffi全目标Clippy -D warnings通过。日志 `artifacts/brush-resource-state-*`。

此阶段接通Rust持久模型，尚未绑定原生库资源目录和Qt图片导入控件，不能宣称用户图片笔刷已完成。VBR资源包、ABR、真实图片轮廓及其他动态模块仍待接入。无ABI/Qt改动，未重复UI或完整仓库检查。


## <a id="brush-resource-validation"></a>图片笔尖持久资源层验收

2026-10-13：已实施 Rust 内容寻址 PNG 资源、完整字节 SHA-256、同目录不覆盖原子保存、Weak缓存/活跃mip预算/共享Arc、标准灰度×alpha与用户alpha/反向亮度转换、8/16位输入及量化标记。拒绝APNG、错误哈希、路径ID、符号链接、损坏现有文件；活跃覆盖不可变。

相关验证：6项资源测试通过，覆盖已知SHA向量、8/16位覆盖与alpha、规范化与同资源共享、预算拒绝/释放、取消不写入、坏资源保留、捕获像素不被文件修改影响、并发相同ID、4097边长拒绝及真实APNG识别后拒绝；VBR4项和旧状态2项回归通过。paint-io全目标Clippy -D warnings通过。日志 `artifacts/brush-resource-*`。

本阶段尚未把资源ID接入原生库/Qt，也未实施VBR图片包或ABR，因此没有用资源IO测试宣称用户图片工具已完成。无ABI/Qt改动，未运行UI或完整仓库检查。用户图片规范化的临时解码预算与活跃mip预算分别限制，不能将128MiB驻留预算解释为整个进程峰值内存上限。


## <a id="brush-source-bridge-validation"></a>原生来源准备桥验收

2026-10-13：ABI1.32/v4准备与后台source-info已完成。ResourceStore懒初始化共享SourceStore，已验证身份使用Weak索引，当前目录/准确ticket独立持有小凭据。闲置来源修订与图片一起释放并可重建；大ABR不常驻。显式decode_with_sources保持冷校验；来源查看每次验证同一批返回JSON字节和原始文件。

最小验证：IO来源6项、来源状态3项、原状态3项；原生准备4项（新增当前/重复准备同Arc/已捕获任务/退役/销毁/冷损坏失败）；FFI来源查询1项、原目录2项通过。IO/FFI全目标Clippy -D warnings通过。生成头已由paint-api-gen重建；Release构建通过，C/C++静态/共享ABI四项通过。构建日志：artifacts/brush-source-bridge-build.log。

检验了热身份外部损坏仍可使用已捕获修订、显式查看失败、重新开仓库失败、全部凭据释放后重新准备失败且不替换合法目录。没有声称磁盘实时监控，也没有跨重启信任凭据。缓存升级在单次解析内以强引用固定，避免两次Weak升级间释放后跳过验证。

本阶段没有修改Qt行为，没有运行全仓库或交互测试。Qt v4接收/报告界面、ABR用户入口、批量来源保存、VBR选择性来源导出、真实PS参数效果、动态湿混仍未完成。完整笔刷系统持续实施。


## <a id="brush-source-state-validation"></a>原生预设来源与v4状态验收

2026-10-13：BrushPreset来源ID与执行参数分离，身份校验、原子替换/清除、不可变修订、编辑/改名/副本保留已实现；状态v4/sourceResource往返与显式来源上下文已接Rust。批次验证去重记录/原始文件身份，逐文件释放大字节，不将原始ABR常驻每个预设。

相关验证：核心目录5项通过（新增来源修订/无效身份/未知预设/无变化revision、编辑与副本、旧Arc/源清除、来源前后逐像素一致）；IO原状态3项/来源存储5项/初版来源状态2项通过。补图片行位于来源行之后的版本回退回归后，来源状态3项与原状态3项再次通过。覆盖v4准确往返、恢复初始revision、旧v2不升级、无上下文/版本错误/缺失/损坏/取消拒绝、v4图片与来源共存。

核心/IO/FFI全目标Clippy -D warnings通过。日志 `artifacts/brush-source-state-tests.log`；未运行Qt/ABI/全仓库检查，无C ABI布局/声明变化。

原生准备桥尚未配置SourceStore，因此带来源的草稿仍明确Unsupported，不静默移除。Qt/VBR来源及ABR用户入口继续后续；接桥时须复用已捕获的有效来源身份，避免每次参数准备跨批次重新读取大原始文件。冷恢复批次去重并不证明高频编辑性能已完成。完整系统未完成。


## <a id="brush-source-validation"></a>笔刷来源资源验收

2026-10-13：Rust原始来源与来源记录分离、完整字节SHA256、不可变原始Arc、导入时参数/图片身份/报告、有限格式与预算、同目录不覆盖原子保存、完整恢复与跨仓库验证导入已实现。原始文件允许共享；来源记录的原始JSON字节可直接导出，非canonical空白不改变引用身份。保存不把来源数据当执行指令，捕获对象不随磁盘损坏变化。

5项相关测试通过：原始未知字节/报告/基线往返、共享原始文件与不同记录、坏hash/路径/原文件损坏不覆盖、已捕获数据不变、取消无文件、版本/头不对应/参数/报告上限在写入前拒绝、并发相同内容保存、非canonical记录完整字节身份保存。paint-io全目标Clippy -D warnings通过。日志 `artifacts/brush-source-tests.log`。

另显式外部诊断1项通过：既有上游ABR读取/关联/基础转换/alpha比对后捕获来源，完整原文件、名称与97项报告保存恢复一致。资产仅在ignored artifacts和测试临时目录，不提交；许可与来源详见 [关联验收](abr.md#abr-association-validation)。日志 `artifacts/brush-source-external.log`。

来源存储仅验证记录结构、内容身份与ABR头对应，不替代完整ABR解析；部分协议夹具用有界opaque字节验证存储，不作为有效ABR兼容样本。符号链接拒绝有实现但本轮未做原生特权相关动态测试。未运行Qt/ABI或全量仓库检查。

当前未将来源ID接入Rust笔刷预设/状态/ABI/Qt或VBR来源资产，用户尚不能通过界面保存/查看此信息。后续批量接入须避免为同一来源包每个预设重复读取/哈希大型原文件，并明确单预设导出来源范围。全系统动态、湿混、完整ABR与VBR仍需继续。
