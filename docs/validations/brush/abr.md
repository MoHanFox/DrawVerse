# ABR 导入验收汇总

本文合并自原 `docs/validations/brush/abr/` 下的 18 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [ABR样本关联验收](#abr-association-validation)
- [ABR颜色动态转换验收](#abr-color-conversion-validation)
- [ABR基础转换验收](#abr-conversion-validation)
- [ABR描述符读取验收](#abr-descriptor-validation)
- [ABR设备形状转换验收](#abr-device-conversion-validation)
- [ABR设备来源映射验收](#abr-device-source-validation)
- [ABR计算双笔刷验收](#abr-dual-brush-validation)
- [ABR用户入口验收](#abr-entry-validation)
- [ABR整包IO导入验收](#abr-import-validation)
- [ABR 整笔不透明度验收](#abr-opacity-validation)
- [ABR 笔压动态阶段验收](#abr-pressure-validation)
- [真实ABR对齐与语料验收](#abr-real-corpus-validation)
- [ABR 采样读取验收](#abr-sampled-validation)
- [ABR散布转换验收](#abr-scatter-conversion-validation)
- [ABR6/10采样分节验收](#abr-sections-validation)
- [ABR形状抖动转换验收](#abr-shape-conversion-validation)
- [ABR 纹理导入验收](#abr-texture-validation)
- [ABR 传递通道随机抖动验收](#abr-transfer-jitter-validation)


## <a id="abr-association-validation"></a>ABR样本关联验收

2026-10-13：现代Pascal样本身份/可变前缀、重复拒绝、sampledData严格关联、末尾NUL规范化、同名预设顺序与共享资源、computed不强加图片及完整未映射描述符保留已实现。没有用户导入入口/新ABI。

默认针对性9项测试通过：关联2、分节3、描述符桥1、旧采样3；含可变身份、重复身份、同名共享、computed、缺引用/未知形状/内嵌NUL/取消及既有raw/RLE/边界/孔洞回归。paint-io全目标Clippy -D warnings通过。日志 `artifacts/abr-association-tests.log`。

显式外部诊断1项通过（默认ignored，因为文件不分发；本轮实际以--ignored执行）：ag-psd上游sample-and-pattern，资源文件最后修改commit `c34c9ff731720e0b1083298d09b31838310a5ed4`，公开文件分别下载到ignored artifacts。ABR SHA256 `e0d1ac1a947bb62d4b4eb31fda08e2be10b2a35434e722434226c8a8b158abeb`；参考PNG SHA256 `b44e17959fa648d549d6c110f9e4816508f9943fdf938106abae9b66a2a09a23`。

诊断确认6.2、一个112×105样本、身份a8f34db0-4814-634e-807c-c61aecde18fd、名称Bobbys Brush 743与sampledBrush正确关联，并逐像素对照上游参考PNG alpha完全一致。文件来源：[测试目录](https://github.com/Agamnentzar/ag-psd/tree/master/test/abr-read/sample-and-pattern)；[许可](https://raw.githubusercontent.com/Agamnentzar/ag-psd/master/LICENSE)明确图片/笔刷资产不属于MIT许可，因此未把它们提交或作为可分发授权语料。该结果不证明完整PS渲染等效或资产再分发许可。日志 `artifacts/abr-association-external.log`。

未运行Qt/ABI或全量仓库检查；仍需参数/动态转换与具体支持报告、来源持久化、用户导入、授权可分发真实语料及PS像素参考。角度/取样位置/混合等执行等价性不能由描述符解析或参考alpha推定。


## <a id="abr-color-conversion-validation"></a>ABR颜色动态转换验收

2026-10-15，Windows优先，跨平台后置。converter5 / 来源record1 / ABR交接JSON4 / VBR1.19。复用既有ColorDynamics、state10/behavior7、Qt颜色动态页面与完整重置基准，无C ABI变化。

useColorDynamics、clVr.jitter、H   /Strt/Brgh和colorDynamicsPerTip接入原生前景背景混色、HSV幅度和逐笔/逐实际印章频率。百分比0..100在转f32前严格检查，完整关闭非默认配置保留，完整关闭默认和不完整关闭配置保持v4报告和版本。前景/背景来自起笔工具颜色而非ABR内固定颜色。开启且频率缺省采用逐笔并标近似。非零随机/颜色变化明确近似，不声称PS颜色空间、随机序列或整笔视觉完全一致；纯度/设备及渐隐颜色控制仍逐字段报告未执行。

v5来源要求colorDynamics，pressure与scatter为独立可选对象；纯颜色不强加scatter，压力序列化剥离颜色。旧四代转换入口、来源基准、原字节和报告保留。VBR按最高来源需求选择19，18以下夹带v5拒绝。Qt仅在交接JSON4接收颜色，旧交接夹带拒绝且库不变；现有重置、偏好保存和资源交接完整保留颜色配置。

最小相关验证：

- paint-io共46项通过：abr_conversion20、abr_import5、abr_real_corpus1、brush_source8、vbr_source12（artifacts/abr-color-core.log）。新增关闭/逐笔/逐印章及程序/图片、压力散布组合真实两笔、工具两色、历史；范围/单位/类型与设备控制报告、缺省频率、关闭默认报告、来源Schema样例、五代来源混合/降级/原记录字节和像素。
- 公开FFI读取/准备/来源6项通过（artifacts/abr-color-ffi.log），包含独立颜色与压力/散布组合、开启/关闭以及真实148预设整包。当前状态与原生准确准备结果一致，原ABR删除后来源仍可读。
- paint-io / paint-ffi all-targets Clippy -D warnings通过（artifacts/abr-color-clippy.log）。
- Draft202012Validator新Schema和旧/新来源、独立压力散布省略、非法未来版本/降级/缺失颜色/越界检查通过（artifacts/abr-color-schema.log）；旧Schema和旧fixture未改写。
- Release及生成头字节检查通过（artifacts/abr-color-build.log）；C/C++ static/shared四项通过（artifacts/abr-color-abi.log）。
- Windows Qt6.8.3 windows平台/software Quick后端三项功能用例通过，含初始化/清理5 passed、0 failed（artifacts/abr-color-qt.txt）。新颜色用例覆盖关闭/逐笔/逐印章三种配置、真实工具两色/低压力整笔alpha上限与undo/redo、编辑重置、旧JSON拒绝、带来源VBR新目录逐像素一致及偏好重开；旧散布及真实148预设整包保持通过。
- 显式外部ABR基础笔尖/压力/散布诊断1项通过（artifacts/abr-color-external.log）。外部样本不是新增颜色视觉参考，不将其基础PNG当作PS颜色动态一致性证明。

未运行无关全量或其他操作系统验收。当前Windows阶段已通过；完整ABR/16位/设备控制/纯度、湿混双色与橡皮、收尖/非分隔和VBR分组等仍待后续，完整笔刷目标保持进行中。


## <a id="abr-conversion-validation"></a>ABR基础转换验收

2026-10-13：采样/程序笔尖基础参数映射、严格单位/原生范围、真实BrushProgram编译、共享覆盖、明确100%工具缺省近似与逐叶字段报告已实现。完整原预设描述符保留引用。未知动态/纹理/工具字段未执行；非零角度方向待PS对照，true翻转/spacing-off未执行。非100%PS整笔opacity不会映射为印章opacity。

默认6项相关测试通过（转换4+身份关联2），补最终报告边界后转换4项再次通过：图片孔洞/程序实际像素与不凭空压感、共享Arc、间距单位、非100%接近100的双精度opacity仍标记未执行、具体动态子路径/部分状态/完整来源、错单位/缺字段/非有限/超范围/晚失败整包拒绝/取消，以及报告超限拒绝不隐藏字段。paint-io全目标Clippy -D warnings通过。日志 `artifacts/abr-conversion-tests.log`、`artifacts/abr-conversion-final-tests.log`。

明确执行的外部诊断1项通过，沿用 [关联阶段来源与hash](abr.md#abr-association-validation)，资产不提交。样本尺寸112、spacing0.02、roundness1与上游结果核对，使用转换后的真实原生定义，112×105无动态基线alpha逐像素符合参考（浮点容差3e-6）；得到97项具体报告并判定部分转换，textureDepth/szVr.bVTy等未执行。日志 `artifacts/abr-conversion-external.log`。这仅验证基础覆盖，不证明PS动态、颜色/混合或整条笔触等价。

本阶段无新ABI/Qt入口，未运行全仓库检查。仍需来源/报告持久化、旧1/2转换桥、原生/Qt整包导入、动态及湿混实现、角度/翻转与PS像素核验、授权可分发真实语料。完整笔刷系统和完整ABR兼容仍未完成。


## <a id="abr-descriptor-validation"></a>ABR描述符读取验收

2026-10-13：有界version16描述符typed tree已实现并接入SectionedAbr.desc显式读取。保留class/key字节、项顺序、单位原码、Objc/GlbO区别、列表、文本、双精度/单位双精度/单位float、32/64整数、bool、enum、class/global class、alias/raw/path原始有界数据、7类引用；不读取路径文件或执行未知参数。

3项描述符、1项ABR桥与2项分节回归通过：18项异构类型（含二进制键/中文/嵌套/引用顺序）、逐处截断、非有限浮点/非法bool/Unicode、重复key/未知tag/尾随/版本/取消、递归/容器/累计节点/文本上限、采样像素与desc独立关联。paint-io全目标Clippy -D warnings通过；日志 `artifacts/abr-descriptor-tests.log`。

协议样本由测试独立生成，不是Photoshop真实文件。path/alias是原始块，未据此宣称其内部OS路径结构已解释。对象数组ObAr及未知类型仍明确Unsupported，原始desc在ABR来源分节中保持。此阶段没有Qt/ABI入口修改，未运行完整仓库检查。

仍需真实授权ABR语料、样本身份/预设关联、具体PS参数/程序笔尖/动态映射与报告、来源持久化及用户导入；不能将通用描述符读取成功视为完整ABR或动态支持。


## <a id="abr-device-conversion-validation"></a>ABR设备形状转换验收

2026-10-16，Windows优先，跨平台后置。对应[设计](../../brush/abr/abr-device-conversion-design.md)。converter7 / 来源record1 / 交接JSON6 / VBR1.21；使用现有TipDynamics、state7/behavior4与Qt形状动态页面，无C ABI变化。

角度方向、笔旋转、倾斜角度和倾斜圆度已从ABR映射，独立叠加既有压力、随机、颜色与散布。设备缺失使用基础几何回退；未知/初始方向、圆度笔压、渐隐和笔姿/工具覆盖继续保存并报告未执行。原生角度与余弦圆度不是PS设备公式等效证明，映射及最低圆度换算/裁剪明确近似。通道Mnm/fStp只保留，不声称已解释设备最小值或渐隐。

关闭设备配置没有被转换成活动控制：TipDynamics无关闭位，关闭设备字段在原始来源和未执行报告保留，既有完整关闭随机配置仍保持。旧六代入口、基准、报告与原记录字节不重算。v7来源必须含tipDynamics，其他四类动态独立可选，压力DTO剥离设备字段，纯设备不强加形状或压力对象。VBR按所有来源最高版本需求21导出，20及以下夹带新来源拒绝。Qt使用既有设备参数、完整重置基准与持久化路径。

最小相关验证：

- paint-io相关56项通过：abr_conversion28、abr_import5、abr_real_corpus1、brush_source8、vbr_source14（artifacts/abr-device-io.log及追加边界后的abr-device-conversion-final.log）。程序与非方形孔洞图片、三种角度设备及缺失能力、压力/随机/散布/颜色组合真实两笔、固定几何差异、逐像素原生对照和undo/redo；独立不支持通道不抹除已支持通道，最低圆度缺省/0/25/100%及真实几何下限。关闭/未知/笔姿/工具覆盖保持v6行为和报告，非法类型/单位/舍入前范围拒绝；七代混合来源原记录字节及最高minor/降级/真实设备笔触像素一致。
- 公开FFI ABR读取/准备/来源8项通过（artifacts/abr-device-ffi.log），新增方向/旋转/倾斜的纯设备及组合配置准确准备，纯设备无多余DTO；既有真实148预设整包继续通过。
- paint-io / paint-ffi all-targets Clippy -D warnings通过（artifacts/abr-device-clippy.log）；最后追加的边界用例单独检查见abr-device-clippy-final.log。
- Draft202012Validator通过新Schema及七代合法来源、可选四模块分别和全部省略、未来版本/降级/缺失设备/非法圆度和控制类型（artifacts/abr-device-schema.log）。旧Schema和样例未改写。
- Release、生成头字节检查通过（artifacts/abr-device-release.log），C/C++ static/shared四项通过（artifacts/abr-device-abi.log）。
- Windows Qt6.8.3 / windows平台 / software Quick后端，3项功能含初始化清理5 passed、0 failed（artifacts/abr-device-qt.txt）。新设备用例关闭及三个角度模式，完整参数/编辑重置、低压力两色真实绘画与alpha上限/undo/redo、旧交接原子拒绝、删除ABR后新目录VBR逐像素一致和偏好重开；既有形状与颜色导入回归通过。

未运行无关全量测试、外部可选诊断或其他操作系统验收；受控设备输入不代表实体Windows Ink硬件认证。完整ABR/16位、其他设备与高级动态/PS视觉核对、湿混双色与橡皮、收尖/非分隔、VBR分组等仍待后续，完整目标保持进行中。


## <a id="abr-device-source-validation"></a>ABR设备来源映射验收

2026-10-18，Windows，对应 [设计](../../brush/abr/abr-device-source-design.md)。只运行相关最小回归，未执行全量 `tools/check.py` 或跨平台验收。

- `paint-io --test abr_conversion` 30项通过；新增两项验证 `bVTy=3/8/6` 分别映射尺寸/流量/不透明度来源、清除笔压标记并写入 converter v9，以及倾斜尺寸来源在真实 64×64 文档中改变笔刷半径。
- `paint-core` 的 `brush_speed`、`brush_tangent`、`brush_distance`、`brush_tilt`、`brush_rotation`、`brush_direction` 共21项及 `brush_source_matrix` 1项通过；单来源恒等曲线使用归一化输入，默认 `All` 和既有压力行为保持。
- `paint-io` 内部 `converter_nine_source_baseline_keeps_device_matrix` 通过：converter 9 源基线保留 tilt/sourceMatrix，converter 8 携带同一基线明确拒绝。
- Windows Release `cmake --build build/qt --config Release --target qt_ui_tests` 通过；`abrDeviceSourceHandoffImportsTiltRotationDirectionAndMatrix` 通过合成 handoff v8 导入、state32、三种动态和矩阵恢复，并验证 v7 拒绝。
- 严格 Clippy、`cargo fmt --all -- --check`、全目标 `cargo check` 通过。

证据为当前 Windows 构建和上述测试退出码。未验证 ABR 未知控制、渐隐/抖动、真实 Photoshop 设备语义、完整像素等价、16 位笔尖或多平台。


## <a id="abr-dual-brush-validation"></a>ABR计算双笔刷验收

2026-10-18，Windows，对应 [设计](../../brush/abr/abr-dual-brush-design.md)。只运行相关最小回归，未执行全量 `tools/check.py`。

- `paint-io --test abr_conversion` 通过：计算双笔刷直径、硬度、混合模式、`Brsh.Spcn` 独立间距、散布/数量、随机 Flip 和形状 flipX/flipY 映射；sampled 双笔刷样例绑定第二图片 mask。
- 核心 `dual_flip_is_seeded_per_stamp` 和 `dual_parameters_preserve_random_flip` 通过：翻转位逐印章变化并随 DualParameters 持久化。
- Qt `dualFlipQmlToggle` 通过：随机 Flip 和固定 X/Y 镜像复选框都能写入双笔刷配置。
- `brush_source` converter11双笔刷基线测试通过：source version3保留 `dualBrush`，converter10携带该字段明确拒绝。
- 扩展覆盖模式阶段新增 `Ovrl` ABR 导入、state36/VBR1.43 往返和 VBR1.42 拒绝，见[双笔刷覆盖模式验收](dual.md#brush-dual-coverage-modes-validation)。
- `paint-io --test abr_import` 10项通过；新增真实ABR `samp`双记录、sampled dual handoff JSON和持久化mask身份用例。
- Windows Release Qt `abrComputedDualHandoffImportsIntoState12` 通过：handoff10导入、state版本至少12、双笔刷启用及直径恢复，handoff9拒绝双笔刷字段。
- 既有的渐隐、设备来源、纹理溶解和矩阵Qt用例继续通过；严格Clippy、格式检查及Release构建通过。

第二笔尖散布设备控制已在后续阶段接入，见[散布设备控制验收](dynamics.md#brush-scatter-device-validation)；`Ovrl` 等扩展覆盖模式已在后续阶段接入，见[双笔刷覆盖模式验收](dual.md#brush-dual-coverage-modes-validation)。仍未验证真实Photoshop像素等价或跨平台。


## <a id="abr-entry-validation"></a>ABR用户入口验收

2026-10-14：ABI1.33已接后台整包read与ABR-only JSON；序列化/容量/指针检查后才持久图片与完整来源，当前目录不直接改变。交接资源及身份凭据有界持有，查询发布和同步修改发布统一采用后释放。Qt导入按钮同时提供VBR和ABR过滤器，ABR按整包添加独立UUID、选中首项，保留现有编辑与工具/光标偏好；重复导入是独立副本。用户可查看部分转换数量及来源报告，预览/画笔执行均走现有Rust准备引擎。源名只按纯文本显示。

最小验证：FFI新增1项通过（精确JSON、size/null buffer不写资源、当前目录保持、v4准备/来源查询、坏包失败保持目录/required）；原生准备5项通过，新增交接经mutate采用/当前持有/销毁释放。IO整包3项通过，IO/FFI全目标Clippy -D warnings通过。Release严格构建及生成头校验通过；C/C++静态/共享ABI4项通过。

Qt相关3项覆盖并通过：新增ABR入口端到端、来源查询/旧响应与实际过滤器面板、VBR图片跨仓库回归。新增入口首次断言误将活动工具独立半径当作预设半径，修正为验证原预设半径4px、工具继续保留12px；再手动设置4px验证实际孔洞绘画。入口修改后重新通过，来源面板补充真实ABR FileDialog过滤器和纯文本标签后也重新通过。不是删除像素断言绕过失败。构建中生成夹具的char255触发MSVC /WX，修正字节表示为char(-1)后严格构建通过。

日志：artifacts/abr-entry-build.log、artifacts/abr-entry-qt-import.txt、artifacts/abr-entry-qt-ui.txt；artifacts/abr-entry-qt-tests.txt保留首轮断言失败及已通过的VBR回归，不当作全绿日志。没有运行全仓库/数位板/PS交互对照。Rust/C++生成夹具不声称为真实Photoshop授权语料；外部固定SHA语料仍仅本地ignored诊断，不分发。

完整笔刷系统未完成：旧1/2参数及16位、更多PS动态/真实效果一致性、VBR选择性来源导出/分组/扩展、完整动态与湿混、复杂图片悬停/设备动态继续实施。当前ABR来源预设VBR导出仍明确拒绝，不能静默丢弃来源；整包IO失败可能留下未引用资源文件，未声称磁盘多文件原子回滚。


## <a id="abr-import-validation"></a>ABR整包IO导入验收

2026-10-13：ImportBatch已连通6/10×1/2分节、typed desc、严格身份关联、基础转换/全部真实程序编译、覆盖PNG去重、完整来源与报告批次保存。输出保持同名预设顺序和来源索引，来源与图片身份准确相连；私有批次没有可改的未验证记录。整包结果尚未发布到用户目录，不把IO完成等同用户入口完成。

SourceBatch只在捕获时散列一次原ABR；同一mask每次捕获只编码一次（Importer的资源构建与SourceBatch各有一次去重编码），原包保存/既有校验每批一次。批次在写之前一次检查目录容量，来源JSON总32MiB、转换报告累积估算32MiB、PNG总128MiB、原输入128MiB、共享mask按目录预算限制。单预设合法不能使1024份报告无界累积。失败/取消不返回可用部分列表；后续IO失败可能留下未引用文件，未声称文件级多资源事务。

最小验证：新IO整包3项通过，覆盖四种版本组合真实生成二进制、程序/图片混合、同名与共享资源、逐项来源和实际孔洞像素、后项参数失败、预算/取消/不支持版本、输入移除后持久及坏原包不覆盖；来源原6项和状态3项通过。新增SourceBatch单项覆盖单记录旧格式一致、数量与32MiB总报告拒绝、失败不写文件；转换5项包含新增跨预设报告总量边界。原生准备4项通过。核心/IO/FFI全目标Clippy -D warnings通过。无ABI变化，未运行Qt或全仓库检查。

显式ignored外部诊断通过：沿之前固定SHA的本地ag-psd样本完成整包IO持久、来源字节/97项报告恢复，与已核对alpha的基础覆盖一致；仍标记部分转换，不声称PS全笔触效果等价。不分发外部资产，授权语料与PS实际参考对照仍缺。

后续必须继续C ABI/Qt整包交接和用户ABR入口、旧1/2参数/16位、VBR选择性来源与分组/扩展、完整动态和湿混。暂时显式Unsupported的范围不能算整体完成。


## <a id="abr-opacity-validation"></a>ABR 整笔不透明度验收

2026-10-15。转换器 v2 接通已有整笔 opacity，不修改像素引擎或工具选择；只在新导入实际使用非100% toolOptions.Opct 时产生 v2 来源。未使用新行为的源记录仍为 v1，旧来源不重新转换。来源记录结构仍version1，包含v2来源的公开交换包为VBR1.16；state与C ABI布局/版本不变。

### 有效验证

- `cargo test --manifest-path core/Cargo.toml -p paint-io --test abr_conversion --test abr_import --test brush_source --test vbr_source --test brush_source_state --test brush_wet_settings --test brush_dual_io --locked`：37项通过，日志 `artifacts/abr-opacity-core-final.log`。转换8、整包导入3、来源8、VBR来源9、来源状态4、湿混来源保护2、双笔刷来源3。v1显式入口保留旧基准/报告；0/0.1/25.5/99.999999/100、舍入前越界/NaN/错类型；程序和孔洞图片笔尖真实密集往返25.5%上限、单历史/undo/redo/取消；新旧来源共享原ABR、原记录字节保持、最高minor16及旧minor2/15降级拒绝、真实重开像素一致。发布合法/非法来源样例也由Rust验证。
- `cargo test ... -p paint-ffi --test abr_import --test brush_source --locked`：11项通过，日志 `abr-opacity-ffi.log`。公开ABR缓冲/整包接口和准确prepared状态携带25.5%，来源查询字节与存储档案一致且版本2/基准正确；旧版导入、未发布状态、坏包原子拒绝，以及原来源资源桥/交换回归保持。
- `cargo clippy --manifest-path core/Cargo.toml -p paint-io -p paint-ffi --all-targets --locked -- -D warnings`通过，日志 `abr-opacity-clippy.log`。没有增加产品依赖、修改Cargo.lock或引入新unsafe。
- 以临时已安装的jsonschema4.23.0执行Draft202012Validator.check_schema/validate：公开schema的v1/v2合法来源通过，未知转换器版本及baseline不透明度负值/大于1/字符串共4个非法对象均拒绝。不是仅用JSON语法检查声称Schema有效，也不把它当运行时校验替代品。相关文件在 `core/crates/paint-io/tests/fixtures/schema-history/abr/vbr-abr-opacity-v1.16.schema.json` 和 `contracts/brush/abr/fixtures/abr-opacity-source-*.json`。
- Release构建及构建中的生成头字节检查通过，日志 `abr-opacity-build.log`；C/C++静态/共享ABI四项通过，日志 `abr-opacity-abi.log`。SDK缺翻译索引的既有警告仍用--no-translations处理。
- 原生Windows Qt6.8.3/软件QtQuick、环境缩放倍率1：`qt_ui_tests.exe abrOpacityImportsDrawsResetsAndExchangesWithVersionedSource abrUserImportAddsWholePackageWithProvenanceAndSurvivesSourceRemoval vbrSourceScopeAndFreshStorePreserveOriginalAfterCurrentTipChanges wetPolicyPersistsSharesAcrossDocumentsAndImportsFromVbr`，4项功能用例通过（含初始化/清理6 PASS），日志 `abr-opacity-qt.txt`。新用例验证25.5%导入/实际往返绘画全图alpha上限、来源v2与基准、编辑后重置、精确撤销重做、含来源导出、删除输入后全新目录VBR导入及来源保持；旧ABR/来源界面和湿混IO回归通过。没有新增界面控件，不宣称新高DPI布局或硬件测试。

### 兼容边界

SourceBatch缓存经过验证记录的最高转换器版本，只用于选择包minor，不改写任何记录。v1/v2混合包仍逐记录保留原字节和SHA身份。没有来源数据的新导出继续按实际参数/资源选择旧版包，不为不相关预设一律升到1.16；已有湿混或其他动态参数的行为版本与字段保持。旧转换器仍将非100%标未执行，当前转换器准确标Mapped；Mapped仅指字段执行，不代表整个ABR兼容或PS像素等价。

本轮最初FFI测试尝试直接使用未声明的serde_json失败，改为比较公开返回字节与已有typed来源档案，未新增依赖。fixture扩展后Clippy发现旧fixture入口在一个测试目标未使用，已保留旧入口调用，不以禁用告警解决。最终构建/相关检查通过，无临时调试代码。

未运行全量tools/check.py。完整ABR形状/散布/传递/纹理/双笔刷动态映射、16位和旧参数采样、授权Photoshop真实笔触语料、湿混双色/橡皮、收尖/非分隔、VBR分组及总体性能/设备/跨平台仍继续后续。本阶段只完成ABR基础不透明度接通，不标记完整笔刷系统完成。


## <a id="abr-pressure-validation"></a>ABR 笔压动态阶段验收

2026-10-15，转换器v3 / 来源record1 / ABR交接JSON2 / VBR1.17；既有state5/6与behavior2/3执行，无C ABI变化。

已实现：useTipDynamics/szVr、usePaintDynamics/prVr/opVr笔压与三个最低比例，独立尺寸/流量开关与opacity压感；minimumDiameter优先且冲突Mnm明确未执行；开启模块严格单位/类型/舍入前范围。非零抖动仅保留并报告，笔压分量独立执行；渐隐/未知控制、工具覆盖和保存姿态不误映射。字面点号键不能因报告路径相似而被跳过。

来源：新执行笔压才用converter3，基准含完整压力DTO；v1/v2入口/记录/报告保持，不重算旧数据。v3必须有压力基准，v1/v2拒绝压力基准；其他动态仍拒绝。ABR交接2防旧Qt静默丢最低比例和opacity；Qt接受1/2、复制完整对象到既有state。VBR新旧三代来源混合按最高需求17，16及以下降级拒绝，原记录与原ABR字节保持；无来源导出仍按既有执行能力选择版本。

验证记录：

- `artifacts/abr-pressure-core.log`：paint-io abr_conversion 13、abr_import 4、brush_source 8、vbr_source 10，共35项通过。涵盖独立/组合与开关/未知控制/工具覆盖/非零抖动/错误单位及边界、旧转换对照、真实尺寸/alpha压感与四档压力、两笔程序/图片来源基准及单步历史、三代来源/最高minor/降级/字节和像素往返。
- `artifacts/abr-pressure-ffi.log`：公开ABR读取/缓冲保护/整包持久化/准备准确状态与来源基准3项，原生来源/包9项，共12项通过。
- `artifacts/abr-pressure-clippy.log`：paint-io / paint-ffi all-targets、`-D warnings`通过。
- Draft202012Validator检查新Schema，3个合法/3个非法来源通过；Rust也读取发布样例并验证v3/旧版本降级与未知转换器拒绝。既有1.16 Schema及样例未改写。
- `artifacts/abr-pressure-build.log`：Release构建及生成头字节检查通过；`artifacts/abr-pressure-abi.log`：C/C++ static/shared四项通过。
- `artifacts/abr-pressure-qt.txt`：4个相关Qt函数通过（含初始化/清理6 passed，0 failed）。新用例真实ABR导入三通道/最低比例、交接降级拒绝且库不变、编辑后重置、低压力密集绘画alpha上限/undo/redo、全新库VBR导入后逐像素一致及偏好重开；既有opacity/整包来源/改图后来源交换回归通过。

最小相关检查，未运行无关全量验证。字段参考ag-psd的ABR描述符；人工生成独立wire fixture不代表Photoshop授权资产或PS逐像素等价认证。实际PS工具覆盖、完整随机/渐隐/其他动态、16位采样、旧参数ABR、湿混双色/橡皮、收尖和非分隔等继续后续；整个笔刷系统目标尚未完成。


## <a id="abr-real-corpus-validation"></a>真实ABR对齐与语料验收

2026-10-15。修复ABR8BIM分节载荷后的四字节填充识别，14行生产读取器变更；原有无填充形式、记录内部对齐/覆盖方向、来源原字节及各版本转换不变，无C ABI/state/VBR版本变化。

### 真实来源与发现

在ag-psd与GIMP 16位原始采样分支发现字节序/量化分歧；现有检查文件均8位，因此16位仍明确拒绝。见[调查](../../brush/abr/abr-16bit-investigation.md)，不把本阶段当作16位完成。

真实Photoshop导出ABR的phry末尾、desc节间存在长度字段未包含的对齐填充，旧读取器失败。新增三个未修改的许可资产，见[NOTICE](../../../core/crates/paint-io/tests/fixtures/abr/NOTICE.md)：

- Myer Settlement Brushes：作者K. M. Alexander明确CC0；从作者ZIP核对ABR字节与上游镜像一致。148个8位RLE图片笔尖，901268字节，SHA256 4cb12679582ee908ed8f546d7b45071a2de48fb9af194e649a227f259838f1d6。
- Patchy两个自作者Photoshop2026探针：保留MIT许可证、原NOTICE与固定提交来源，两个各1个8位RLE图片笔尖，2944/3476字节；各自SHA固定在NOTICE和实际Rust回归中。第一个覆盖末尾填充，第二个还覆盖desc节间填充；双笔刷等未支持字段仍按原转换器逐字段报告。

所有资产标记Git binary，禁止文本换行变换。网络下载不是测试前提，常规测试直接读取仓库内许可资产。ag-psd原有资产许可未涵盖图片/笔刷，仍不提交。

### 最小相关验证

- `artifacts/abr-real-corpus-core.log`：paint-io 22项通过（real_corpus1、sections4、sampled3、abr_import4、vbr_source10）。三个真实文件完整解析/关联/导入，全部150个预设逐项比对图片覆盖、名称/索引及原ABR字节；代表笔尖真实绘画/孔洞/像素/undo/redo。生成回归覆盖1/2/3字节填充、非零填充、旧无填充、载荷元数据逐字节一致、错误边界/签名/多余尾随及原有raw/RLE/取消。
- 分节没有总长度/节数封套，完整载荷或其精确可选填充位置结束的前缀可能本来就是合法文件。测试明确枚举这些合法结束位置，仍拒绝跨载荷、非边界和半段填充，不把无法判定的合法前缀宣称为可检测截断。
- `artifacts/abr-real-corpus-external.log`：显式ignored外部诊断1项通过。更新此前旧szVr未执行断言，实际核对新v3尺寸/opacity笔压、满压力参考PNG alpha逐像素一致、半压力alpha上限/缩小范围以及来源保存；原资产SHA及参考PNG SHA保持。它仍不是PS完整笔触渲染对照。
- `artifacts/abr-real-corpus-ffi.log`：公开ABR读取/大小查询不写资源/整包发布/准确准备/来源与损坏后状态保持4项通过，新增真实148项整包。
- `artifacts/abr-real-corpus-clippy.log`：paint-io及paint-ffi all-targets、-D warnings通过。
- `artifacts/abr-real-corpus-build.log`：Release及生成头字节检查通过；`artifacts/abr-real-corpus-abi.log`：C/C++ static/shared四项通过。
- `artifacts/abr-real-corpus-qt.txt`：三个相关功能通过（含初始化/清理5 passed，0 failed）。真实148项用户入口导入、首末选择、实际绘画/历史、选中笔刷带来源VBR导出、删除输入文件后新目录导入的完整来源身份与逐像素一致；旧ABR整包和压力导入/重置/交换回归通过。

未运行无关全量检查。许可真实8位语料门槛取得实质进展，完整16位/旧ABR参数/高级动态、授权PS完整笔触参考、湿混双色/橡皮、收尖/非分隔等仍待后续；完整笔刷系统目标未完成。


## <a id="abr-sampled-validation"></a>ABR 采样读取验收

2026-10-13：Rust ABR1/2、8位采样记录、原始/逐行PackBits读取已实现。保留版本、misc、短/长边界、原始间距、AA与UTF16名称；不反转覆盖，不静默裁剪参数。返回不可变覆盖，整包错误/取消拒绝，没有磁盘写入/目录发布或新ABI。

3项针对性测试通过：生成v1/v2原始与RLE布局、中文UTF16名称/负边界/间距、覆盖孔洞与真实核心绘画；全部前缀截断、未知类型、尾随数据、数量超限与取消拒绝；literal/no-op/repeat及行溢出/欠填拒绝。paint-io全目标Clippy -D warnings通过；日志 `artifacts/abr-sampled-tests.log`。

测试样本是本仓库独立生成的协议夹具，未复制第三方ABR，也不是Photoshop生成的真实兼容语料。未运行Qt/ABI或全量仓库验证，因为本阶段没有对应入口修改。仍需合法授权真实文件、6/10分节/描述符、程序笔尖、16位、动态参数转换/报告与用户导入及VBR来源信息；不能把这些测试称为完整ABR兼容。


## <a id="abr-scatter-conversion-validation"></a>ABR散布转换验收

2026-10-15，按用户确认以Windows为当前验收平台，跨平台验收后置。converter4 / 来源record1 / ABR交接JSON3 / VBR1.18；复用既有state8/behavior5、Qt散布页与统一内核，无C ABI变更。

### 实际行为

useScatter、bothAxes、Cnt 、scatterDynamics.jitter与countDynamics.jitter进入真实ScatterDynamics。数量支持描述符Integer及整数值Double；实际Photoshop探针保存Double(4.0)，小数/非有限/越界拒绝。幅度0..1000%与数量抖动0..100%舍入前校验，native count1..16。完整关闭非默认配置保留，关闭默认保持旧版本/报告，不按非默认无关字段推断旧来源版本。

使用原生seed0及文档笔触序号，非零随机执行标Approximate；PS位移/数量分布和随机序列未作逐像素认证。bVTy设备/渐隐调制不执行，完整原始字段与报告保留。开启/关闭配置、压力/程序/图片共用真实内核，不引入C++采样算法。

v4来源必须有scatter基准，可组合独立pressure DTO；v1/v2/v3不允许夹带scatter。独立v3转换入口保持旧报告；旧记录字节不重算。pressure DTO序列化先剥离scatter且按版本门控，避免新字段污染旧手工基准或把其他动态放进压力对象。VBR四代混合按最高需求18，17以下降级拒绝；不含v4来源的既有包需求不变。交接JSON3使旧Qt明确拒绝，当前Qt1/2/3复制完整配置与重置基准。

### 最小相关验证

- paint-io 42项相关测试通过：abr_conversion最终17、abr_import5、真实语料1、brush_source8、vbr_source11。日志artifacts/abr-scatter-core.log与abr-scatter-conversion-final.log。含单/双轴、数量/抖动/完整关闭、真实程序/图片及压力组合的两笔像素与历史、实际散布范围、整数值Double/非法小数和范围、旧三代转换、关闭默认报告不升级、四代记录字节/最高minor与降级拒绝。
- 显式外部诊断1项通过（artifacts/abr-scatter-external.log）：ag-psd原样本真实压力+散布已执行；参考PNG只在隔离scatter的基础笔尖路径核对alpha，实际散布路径另核对半压力alpha上限/保守范围及来源。该资产仍不分发，不声称PS完整笔触等效。
- 公开FFI ABR读取/准确准备/来源5项通过，包括新v4及真实148预设整包（artifacts/abr-scatter-ffi.log）。
- paint-io / paint-ffi all-targets Clippy -D warnings通过（artifacts/abr-scatter-clippy.log）。
- Draft202012Validator新Schema通过4个合法/4个非法来源，Rust也读取发布的新v4/降级/未来版本样例；旧Schema与原样例未重写。
- Release及生成头字节检查通过（artifacts/abr-scatter-build.log），C/C++ static/shared四项通过（artifacts/abr-scatter-abi.log）。
- Windows Qt6.8.3原生windows平台、software Quick后端，3个功能用例通过，含初始化/清理5 passed、0 failed（artifacts/abr-scatter-qt.txt）。新用例各跑开启/关闭配置，核对完整参数、旧交接版本拒绝且库不变、编辑后重置、真实低压力密集绘画/undo/redo、带来源VBR新目录逐像素一致和偏好重开；原压力及真实148预设整包保持通过。

未运行无关全量或其他操作系统验收。当前Windows阶段通过；完整ABR设备散布/数量控制、其他高级动态/16位/旧ABR参数、湿混双色/橡皮、收尖/非分隔等继续后续，完整笔刷系统目标尚未完成。


## <a id="abr-sections-validation"></a>ABR6/10采样分节验收

2026-10-13：Rust6/10×子版本1/2有界8BIM分节、采样前缀/尾随元数据保留、按4字节记录对齐、共用8位raw/PackBits及mip预算已实现。desc/未知分节保留原始字节与顺序，不推断名称/间距/样本ID或执行参数。

新增2项分节测试及原1/2采样3项回归通过：生成8种版本/子版本/编码组合、两个样本、非零padding、前后desc/重复未知分节保留、负边界/真实孔洞像素；截断（完整分节边界前缀允许）、错签名、超界section/record、重复samp、16位/未知子版本、尾随文件数据和取消拒绝。paint-io全目标Clippy -D warnings通过。日志 `artifacts/abr-sections-tests.log`。

生成协议夹具不是Photoshop真实文件，当前仍没有ABR用户导入入口/新ABI。未运行Qt/全量仓库检查。本阶段不宣称desc、程序笔尖、16位或PS动态兼容；授权真实语料与完整描述符/转换报告/来源持久化继续后续。128MiB覆盖驻留上限不代表含源文件和来源元数据的全进程峰值。


## <a id="abr-shape-conversion-validation"></a>ABR形状抖动转换验收

2026-10-15，Windows优先，跨平台验收后置。converter6 / 来源record1 / ABR交接JSON5 / VBR1.20；复用state9/behavior6、Qt形状动态页面与真实Rust引擎，无C ABI变化。

useTipDynamics、szVr/angleDynamics/roundnessDynamics.jitter和两项最低比例已转换。开启时缺失的动态对象不添加随机量，无非零随机行为时保持旧报告/版本；完整关闭非默认参数保留，不完整关闭/原生默认关闭保持旧行为。已支持尺寸笔压独立执行，重复报告只更新同一字段；未知设备/渐隐控制继续报告未执行，工具覆盖或笔姿下不擅自转换尺寸随机。随机分布、压感后随机下限叠加以及最低圆度转换标近似；圆度由源绝对比例换成相对基础值，内核范围裁剪即使关闭也明确报告，原值仍在原始来源。

v6基准要求shapeJitter，pressure/scatter/color是独立可选对象；压力DTO剥离形状字段，纯形状配置不强加其他模块。旧五代转换入口、来源基准和原记录字节保持，VBR按最高来源需求20导出，降级拒绝。Qt交接1..5，旧交接夹带shapeJitter原子拒绝；导入基准、编辑重置、偏好保存与VBR新库资源交接使用既有统一路径。

最小相关验证：

- paint-io相关51项通过：abr_conversion24、abr_import5、abr_real_corpus1、brush_source8、vbr_source13（artifacts/abr-shape-core.log）。新增程序/孔洞图片、开启/关闭、压力/散布/两色组合真实两笔/alpha上限/历史；三个通道独立/缺省、工具覆盖/设备控制报告、非法单位类型/舍入前范围/渐隐、圆度换算/裁剪、关闭默认旧报告、六代来源最高minor/降级/原记录字节与像素。
- 公开FFI读取/准备/来源7项通过（artifacts/abr-shape-ffi.log），新增开启/关闭及独立/组合配置，明确核对纯形状基准没有被强加其他DTO；真实148支笔刷整包保持通过。
- paint-io / paint-ffi all-targets Clippy -D warnings通过（artifacts/abr-shape-clippy.log）。
- Draft202012Validator通过新Schema，六代合法来源、三个可选模块分别省略/全部省略、未来版本/降级/缺失形状/非法圆度下限（artifacts/abr-shape-schema.log）。旧Schema和原样例未改写。
- Release及生成头字节检查通过（artifacts/abr-shape-build.log）；C/C++ static/shared四项通过（artifacts/abr-shape-abi.log）。
- Windows Qt6.8.3 windows平台/software Quick后端3项功能通过，含初始化/清理5 passed、0 failed（artifacts/abr-shape-qt.txt）。形状新用例开启/关闭、完整参数与编辑重置、低压力两色绘画/alpha上限/undo/redo、旧交接拒绝且库不变、VBR带来源新目录逐像素一致及偏好重开；旧颜色动态三种配置和真实148预设整包保持通过。
- 显式外部ABR基础笔尖/压力/散布诊断1项通过（artifacts/abr-shape-external.log）；该外部样本不作为PS随机形状效果的逐像素参考，不分发其资产。

未运行无关全量和其他操作系统验收。完整ABR/16位/纯度/设备形状控制、湿混双色与橡皮、收尖/非分隔及VBR分组等继续后续，完整笔刷系统尚未完成。


## <a id="abr-texture-validation"></a>ABR 纹理导入验收

日期：2026-10-18，Windows 优先。

已接通 ABR 描述符中的 `useTexture`、`Txtr/Ptrn/Idnt`、`textureDepth`、`textureScale`、`textureBrightness`、`textureContrast`、`minimumDepth`、`textureDepthDynamics`、`TxtC`、`InvT` 与 `textureBlendMode`。`patt` 图案先执行尺寸、通道像素和总预算预检，再解码为灰度覆盖；图案以 PNG 内容哈希作为资源身份，并随 ABR 导入批次、托管资源目录、state11/21 handoff 和 Qt 预设状态保存。

当前映射：

- 文档固定或笔尖局部纹理由 `TxtC` 决定。
- `textureDepth`、`textureScale` 和 `InvT` 转换到已有 `TextureSettings`。
- `textureBrightness`、`textureContrast` 转换到 0..1 采样后的覆盖率近似调整；非零值要求 state21/VBR1.26。
- `minimumDepth`、`textureDepthDynamics` 的笔压深度和逐印章抖动已接入；最低深度作为深度下限，非默认值要求 state21/VBR1.27。
- `Nrml`、`Mltp`、`Drkn`、`Lghn`、`Sbtr`、`Dfrn`、`Scrn`、`CBrn` 映射到 `normal`、`multiply`、`darken`、`lighten`、`subtract`、`difference`、`screen`、`colorBurn`。
- 未识别的模式保留图案和参数，但纹理不启用，并报告 `notExecuted`；不会静默换成普通模式。
- 灰度、索引色和 RGB 图案由本地有界解码器处理 8/16 位 raw/RLE；16 位按四舍五入缩放，RGB 使用 Rec.601 亮度。
- 仅解码被预设引用的图案 ID；未引用图案保留在原始 ABR 中但不分配覆盖资源，缺失引用仍整包拒绝。
- 带非默认纹理的 ABR 来源记录使用 record version2，保存完整 `TextureParameters` 与资源 ID；旧纹理来源保持 version1。包含 version2 来源的 VBR 最低 minor27。

已验证：

- 新增生成夹具覆盖描述符纹理参数、`patt` 图案、资源哈希、纹理 handoff 版本 7、state11/21 绑定和真实两笔像素历史。
- `cargo test -p paint-io --test abr_import`：8 项通过，其中纹理用例验证图案覆盖、multiply/colorBurn 模式、亮度和对比度、深度动态及撤销重做。
- 新增 16 位 raw 灰度图案夹具验证 `0/65535` 量化到 8 位覆盖；真实 `sample-and-pattern.abr` 的 8 位 RLE 图案也通过同一本地解码器。
- `cargo test -p paint-io --test abr_conversion`：28 项通过，既有压力、散布、颜色、形状、设备转换及报告边界保持。
- `cargo test -p paint-io --test brush_texture_exchange`：9 项通过，包含 `colorBurn`、深度动态实际两笔像素、VBR1.25/VBR1.26/VBR1.27 输出、state21 恢复及降级拒绝；`vbr_image` 12 项分组/资源/版本回归保持。
- `cargo test -p paint-io --test vbr_source`：15 项通过，新增纹理来源 version2/资源引用/VBR1.27 往返和 minor26 降级拒绝。
- `cargo test -p paint-ffi --test abr_import`：9 项通过，包含带颜色加深、亮度/对比度和深度动态的纹理 ABR 经公开 `abr_read`、资源写入、state21 准备和来源记录，以及 148 个真实 ABR 预设和旧 v1/v2/v3/v4/v5/v6/v7 来源入口。
- Windows Qt Release 构建通过；含颜色加深、亮度/对比度和深度动态 handoff 的 `abrTextureHandoffImportsMappedModeIntoState11` 和现有 ABR 用户导入回归通过。
- “来源与兼容”页新增“恢复到来源基线”，可恢复导入时的笔尖、纹理、模式、亮度/对比度和深度动态；预设身份、分组和当前来源引用保持不变。
- `paint-io` 与 `paint-ffi` 的 all-target 严格 Clippy 通过。

边界：

- 八种已有纹理覆盖公式、亮度/对比度及深度动态进入执行。其余尚未定义的 Photoshop 模式和 `height` 特殊模式仍保留来源并报告未执行；`colorBurn` 是覆盖率标量近似，需 VBR1.25，亮度/对比度需 VBR1.26，深度动态需 VBR1.27。
- 其他 PSD 图像模式、完整 PS 逐像素对照和纹理角度尚未纳入本阶段；16 位笔尖仍明确拒绝，16 位纹理图案已支持。
- ABR 来源记录已写完整纹理基线和资源身份；Qt 导入快照与 VBR 导出/导入保持该配置。
- 未运行全量 `paint-io` 通过声明；本次运行中既有 `masks` 的 ORA 用例因缺少预期“背景”图层名称失败，与纹理路径无关。未运行跨平台和设备手感验收。


## <a id="abr-transfer-jitter-validation"></a>ABR 传递通道随机抖动验收

2026-10-18，Windows。

- `paint-core --test brush_transfer_jitter` 通过：三通道有界、同笔触/序号确定性、不同笔触变化、开启与关闭像素不同，整笔不透明度上限保持。
- `paint-io --test abr_import` 通过：ABR `prVr`/`opVr` 的 50%/25% 映射到 flow/opacity，`szVr.jitter` 保持形状动态通道且不重复进入传递；raw/RLE 16位笔尖与纹理回归同时通过。
- `paint-io --test brush_state` 5项、`vbr` 4项、`vbr_image` 12项通过；旧 state/VBR 无对象时保持旧行为。
- Windows Qt 最小 `transferJitterStateRoundtripKeepsThreeChannels` 将 state37 三通道恢复为 `.6/.5/.25`；传递页提供大小/流量/不透明度三个抖动滑条，QML 加载与既有组/纹理/湿混/双色移除回归同时通过。
- Release 构建与 C/C++ ABI 链接通过。

未运行全量 `tools/check.py`，未验证 Photoshop 随机序列、实体设备、跨平台或 GPU。
