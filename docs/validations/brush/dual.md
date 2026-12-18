# 双重笔刷验收汇总

本文合并自原 `docs/validations/brush/dual/` 下的 11 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [原生第二笔尖资源生命周期验收](#brush-dual-bridge-validation)
- [双色双笔刷整笔合成内核验收](#brush-dual-color-core-validation)
- [双色双笔刷保存与交换验收](#brush-dual-color-io-validation)
- [双色整笔重算性能验收](#brush-dual-color-performance-validation)
- [双笔刷覆盖模式扩展验收](#brush-dual-coverage-modes-validation)
- [双笔刷状态与 VBR 交换验收](#brush-dual-io-validation)
- [第二笔尖独立路径验收](#brush-dual-path-validation)
- [第二笔尖尺寸保存与交换验收](#brush-dual-size-io-validation)
- [第二笔尖相对尺寸内核验收](#brush-dual-size-validation)
- [逐印章双笔刷双色验收](#brush-dual-stamp-validation)
- [双笔尖覆盖核心验收](#brush-dual-validation)


## <a id="brush-dual-bridge-validation"></a>原生第二笔尖资源生命周期验收

2026-10-14，无ABI变化。PreparedCatalog 已将第二图片加入导入交接、发布/变更采用以及闲置准备记录释放。当前、在途目录持有真实资源；没有消费者的旧记录只保留state12配方和资源目录，重查从PNG验证身份后重编译。关闭配置同样拥有资源，不被忽略。

`cargo test --manifest-path core/Cargo.toml -p paint-ffi --lib brush_preparation::tests --locked` 11项通过，其中新增2项：

- 16组（配对/独立路径×启用/关闭×第二独占/共用主笔尖/共用纹理/三者同源）导入只暂存一个同源覆盖；默认目录不能误采用；发布和mutate均完成正确交接，图片Arc身份共享，当前state12准确保留。
- 第二独占的4组配置在错误资源身份准备失败后保持有效当前目录；切换后捕获消费者仍能绘出原像素，消费者释放后旧源覆盖/mip真正释放，按原配方重新准备产生相同JSON、实际笔触及撤销重做结果。

既有纹理、主图片、来源凭据、ABR采用、准备失败/淘汰回归通过。`cargo clippy --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked -- -D warnings`、cargo fmt 与 git diff --check通过。

ABI仍1.42、Qt仍state11；公开库package对dualBrush的临时拒绝保留。下一阶段接完整Qt保存/设置、第二图片导入目标与资源导出后解除，不宣称用户已能操作双笔刷。未运行全量tools/check.py、Qt构建、跨平台或实机验收，开发版未更新；完整笔刷系统继续后续。


## <a id="brush-dual-color-core-validation"></a>双色双笔刷整笔合成内核验收

2026-10-15，无ABI/state/VBR变化。DualColor配置及separated-stroke-v1真实路径已进入Rust，主颜色矩/第二覆盖分别分页，溢出/前后顺序/背景色及两贡献混合模式执行；整笔opacity只在复合后作用一次。六种旧灰度模式不变。旧IO对任何非默认色彩配置Unsupported，包括双笔刷或色彩模块关闭时的保留值。本阶段不公布用户入口，不能把核心验证当作Qt功能完成。

- brush_dual_color 9项通过，真实像素：配对/独立第二路径、反复回笔内部主色及外侧第二色、前后/溢出与背景来源、透明主色和软边min裁切不平方、27贡献模式与27工具模式在有色半透明底上的精确结果、选区/蒙版/透明锁精确alpha、正负局部图层坐标、页池驻留1瓦片与常驻结果/拆分输入一致、取消和撤销重做、独立静止不透明度压感更新两场、相对尺寸两压力规则和起笔捕获、图片孔洞/空第二图片、纸纹与颜色动态组合、第二巨大散布预算预检与逻辑瓦片失败回滚、未定义橡皮/涂抹及设备橡皮拒绝。
- color_storage_failure_rolls_back_the_whole_active_stroke通过：真实页写失败后无活动笔触、文档瓦片及历史回滚，再次正常绘画成功。
- brush_dual_color_boundary通过：双笔刷/颜色模块开关四种组合，旧DTO/状态编码明确拒绝而非丢字段。
- 相关旧brush_dual 9、brush_dual_path 7、brush_dual_size 4项通过，含旧图像/方向/动态/蒙版/压力/分页/历史行为。新绘画和存储测试使用Release执行；IO边界使用Debug。
- paint-core/paint-io all-targets Clippy -D warnings通过。日志brush-dual-color-core-tests/new/storage/io/clippy.log。没有运行全仓tools/check.py或Qt交互测试。
- Release Qt应用/Rust FFI及生成头一致性构建通过（brush-dual-color-core-build.log）。工作预算按主/第二重算范围同时计入内部两模式和工具混合成本。应用未运行时更新开发目录exe/DLL，核对DLL与验证构建SHA256一致。

当前合成按受影响瓦片重算，尚未进行实体设备延迟或大图性能验收，不声称达到最终绘画性能。后续保存交换版本、原生/Qt双色入口与真实预览、非分隔逐印章模式、自动描边预设及复合光标继续推进。橡皮和涂抹双色语义未定义，明确拒绝启用；不阻止旧灰度双笔刷工具复用。收尖、湿混及高级ABR仍未完成。


## <a id="brush-dual-color-io-validation"></a>双色双笔刷保存与交换验收

2026-10-15，state16/VBR1.14/behavior13/dual-color-stroke；ABI仍1.47。嵌套color严格保存separated-stroke-v1、三个开关、前后顺序和两个27种模式名称，实际工具RGBA不入预设。默认省略、旧字节及版本不升级。原生/Qt尚未接色彩配置，准备/包入口暂拒非默认双色配置以防丢失。

- brush_dual_color_exchange 3项：双笔刷开关×双色开关×配对/独立路径×前后/溢出共16组，组合相对固定宽度、time-grid平滑、PCHIP大小和不透明度压感；恢复后在有色半透明底上执行两笔不同前景/背景色的真实Multiply工具绘画，state/VBR逐像素一致、三条历史（底色+两笔）及撤销重做保持。state15/manifest1.13拒绝，缺失能力及behavior错误拒绝。
- 严格完整字段/unknown/null/类型/组穿透及未实现per-dab模型拒绝；Schema模型/版本和27个主/第二模式名称与Rust表逐项一致。未运行完整JSON Schema解释器验证。
- brush_dual_color_boundary 2项：双模块开关四组合、全部27模式确切枚举往返；默认目录编码/恢复字节保持旧版本。
- vbr_source的dual_color_current_image_preserves_shared_secondary_and_original_provenance通过：当前图片共享给第二笔尖，与平滑及双色共同保存；原ABR字节/记录/sourceResource保持、图片身份一致、真实时间笔触像素一致。原始converter基线不改写成双色定义。
- native_dual_color_gate_preserves_current_catalog_and_file通过：关闭/启用双色的state准备与图片包接入返回Unsupported，当前库保持；公开库包写入返回Unsupported，已有文件不变。
- 相关brush_dual_size_exchange 3项、原生相对尺寸准确准备/捕获/库包1项通过；合计11项唯一对应回归。workspace all-targets cargo check、paint-io/paint-ffi all-targets Clippy -D warnings通过。证据brush-dual-color-io-tests/new/source/native/related-native/check/clippy.log。
- Release Qt应用/Rust FFI与生成头一致性构建通过（brush-dual-color-io-build.log）；应用未运行时更新开发目录exe/DLL并核对DLL SHA256。

未运行全仓tools/check.py或Qt交互测试。下一阶段先优化双色重算范围，再接原生准备/Qt入口、真实预览/完整重置/关闭重开、自动描边预设与复合光标；非分隔模式、收尖、湿混、高级ABR与完整设备/跨平台验收仍未完成。


## <a id="brush-dual-color-performance-validation"></a>双色整笔重算性能验收

2026-10-15，无ABI/state/VBR变化（ABI1.47/state16/VBR1.14）。主/第二变化采用每瓦片64个u64行掩码，合并逐行OR；只重算变化像素。主变化仍重新裁切第二贡献。捕获before后仅当前独占热瓦片私有写入，释放本次读pin后再修改像素，快照保持原身份；无变化不分配整瓦片副本。场与目标共用页池。预算包含包围盒floor/ceil额外一列/行，按实际保守像素范围而非整瓦片范围计入两内部模式与工具混合，不改变8M上限或间距。

### Release基准

命令：cargo run --manifest-path core/Cargo.toml -p paint-core --example brush_dual_color_performance --release --locked。256×128画布、主直径8/64/128px、第二半径比主多4px、40%整笔opacity、主与独立第二1%直径间距、40个固定输入、3次中位数；计时含起笔/绘画/End真实历史，不含Qt视口。六组全部画布RGBA摘要前后一致，摘要不替代下面的真实瓦片对照。

| 主直径 | 第二路径 | 优化前ms | 优化后ms | 比例 |
|---:|---|---:|---:|---:|
| 8 | 配对 | 280.115 | 11.142 | 25.14x |
| 8 | 独立 | 321.534 | 9.037 | 35.58x |
| 64 | 配对 | 60.651 | 8.104 | 7.48x |
| 64 | 独立 | 96.875 | 8.614 | 11.25x |
| 128 | 配对 | 40.613 | 9.064 | 4.48x |
| 128 | 独立 | 69.001 | 9.943 | 6.94x |

证据brush-dual-color-performance-before/after.log。仅为此CPU固定输入场景，未测实体数位板、GPU或Qt呈现延迟，不宣称所有笔刷达到此倍率。

### 对应回归

- 测试专用完整瓦片路径同时禁用目标私有写入。27模式×3目标（普通/透明锁/蒙版）×配对独立×前后×溢出，共648组带AA椭圆选区、颜色动态和压感的笔触：所有真实图层/蒙版瓦片、历史深度及撤销重做逐像素相同。
- 单独证明热目标身份复用，共享snapshot后生成新身份，旧快照像素不变；取消恢复before。页写失败整笔回滚并可重新绘画保持。
- 8px小笔尖1%间距48px单段（配对/独立）不再因整瓦片估算拒绝，与逐1px拆分真实像素一致、单条历史保持；不靠提高间距或放宽硬阈值。
- 四项上述unit回归、既有brush_dual_color 9项及双色IO交换3项通过，合计16项唯一对应回归。原有图片孔洞、纸纹/动态、页池1瓦片、坐标偏移、预算/逻辑瓦片错误、前后/半透明/软裁切/27混合及起笔捕获保持。
- paint-core/paint-io all-targets Clippy -D warnings、Release应用/Rust FFI/生成头检查构建通过。日志brush-dual-color-performance-reference/core/io/clippy/build.log；没有运行全仓tools/check.py或Qt交互测试。
- 应用未运行时更新开发目录exe/DLL，核对DLL SHA256与验证构建相同。

下一阶段接通双色原生/Qt入口、自动描边预设和复合光标。非分隔逐印章模型、收尖、湿混、高级ABR和完整设备/跨平台验收仍未完成。

2026-10-18首层混合快路径：新增`normal_composition_matches_two_step_reference`及`first_blend_fast_path_matches_reference_for_all_modes`；27种模式、两种前后顺序及透明/部分/完整覆盖均与逐次`blend_pixel`参考一致，首层`Dissolve`用同一哈希决定源/透明。`brush_dual_color_performance` 同命令六组RGBA摘要全部保持；两次快路径中位数约8.2–11.6ms，之前约8.7–12.9ms，属于同机固定CPU场景，不能外推为所有笔刷或Qt延迟。


## <a id="brush-dual-coverage-modes-validation"></a>双笔刷覆盖模式扩展验收

2026-10-18，Windows/MSVC/Qt 6.8.3 Release。对应[设计](../../brush/dual/brush-dual-coverage-modes-design.md)。只运行相关最小回归，未执行完整 `tools/check.py` 或跨平台/硬件验收。

- `paint-core --test brush_dual` 11项通过：新增 13 种扩展模式与 `TextureMode` 公式逐值一致；原有六种模式、主零覆盖裁切、图片孔洞、涂抹、历史、预算和散布回归保持。
- `paint-io --test brush_scatter_io` 9项通过：state36/VBR1.43 保存 `Overlay` 与真实两笔像素，VBR1.42 及旧 state 拒绝；主/第二散布控制和旧版本往返保持，VBR1.43 模式 Schema 校验通过。
- `paint-io --test abr_conversion` 34项通过：ABR `Ovrl` 导入为 `DualMode::Overlay`，双笔刷散布控制及既有 ABR 动态/形状/颜色/纹理回归保持。
- Windows Qt `scatterSettingsPersistExchangePreviewAndCapturedPixels`、`abrScatterClosedAndActiveImportResetPersistAndExchangeRealPixels`、`scatterDeviceControlsPersistAndExportNativeContract` 共 5 passed（含初始化和清理）：新增模式状态36、behavior28、`dual-cover-extended`、VBR 包导入及 Qt 双笔刷页写入。
- 新增 `core/crates/paint-io/tests/fixtures/schema-history/dual/vbr-dual-modes-v1.43.schema.json`；VBR1.43/state36门控和旧版本拒绝已覆盖。Windows Release、workspace all-target check、严格 Clippy 和格式检查通过。

未完成：Hue/Saturation/Color/Luminosity 的颜色语义、ABR 随机抖动、16 位笔尖、实体设备和跨平台验收；这些不能由本阶段结果替代。


## <a id="brush-dual-io-validation"></a>双笔刷状态与 VBR 交换验收

2026-10-14，state12 / VBR1.10 / behavior9 / dual-cover，ABI仍1.42。独立预设级dualBrush保留配对/路径模型、必需null间距及资源、六种模式、第二大小/笔尖/压感曲线/设备动态/散布/形状及完整seed、启用和关闭配置。Scalar数值f64范围检查后编译；只允许已执行的第二size/flow压力，不接受第二opacity/颜色模块。

主图片/纹理/第二图片/原始来源基线并集已接IO；同源PNG和覆盖Arc共享，目录预算包含周期mip。源ABR基线和原字节保持独立。Schema见 `core/crates/paint-io/tests/fixtures/schema-history/dual/vbr-dual-v1.10.schema.json`，PNG仍使用覆盖角色tip-mask；新清单6144/ZIP7169边界通过。旧对象保持最低版本。

通过的最小验证：

- `paint-io --test brush_dual_exchange` 3项：24组（配对/路径×启用/关闭×六模式）state12/VBR1.10两笔逐像素还原，完整第二动态/最低1%间距、三角色同源、预算边界和旧minor拒绝；模型/模式/舍入前范围/必需null字段/错误资源/能力版本/第二opacity拒绝；Schema模型与版本上限。
- `paint-io --test brush_dual_io` 3项：程序、非默认关闭及路径模型准确往返，state11拒绝新对象，默认不升级；匿名第二图片拒绝保存，来源基线继续拒绝丢配置；1024个复杂预设超过2MiB时编码明确返回Limit，避免写出无法重开的状态。
- 纹理交换3、来源包6、颜色交换5、旧状态4、VBR图片4项通过，本轮IO共28项。来源组合增加真实独立第二笔尖，与主图片/纹理同源，原始字节/报告/当前像素保持；1024条目边界增加独占第二PNG，4096PNG/6144资源/7169ZIP完整写入解码通过。
- `paint-ffi --test brush_source` 9项通过：新临时边界读取required=0、不改caller、不采用包内第二PNG到已绑定目录；写入不改已有目标。旧纹理、颜色、设备、散布、形状、压力和来源包接口回归通过。
- core/io/ffi all-target clippy `-D warnings`、cargo fmt、git diff --check通过。Schema已解析并核对实际模型；未运行第三方JSON Schema验证器，不将字段断言声称完整Schema验证。

Qt仍只保存state11，库package对dualBrush暂返回Unsupported，旧程序包接口仍明确拒绝。原生第二资源采用/闲置修订释放与Qt分类、真实预览、组合光标提示继续后续，不宣称原生用户入口完成。未运行全量tools/check.py、Qt构建、跨平台、实机或PS兼容验收；完整系统的平滑、湿混、ABR动态及VBR分组扩展继续后续。开发版未更新。


## <a id="brush-dual-path-validation"></a>第二笔尖独立路径验收

2026-10-14，ABI保持1.42。SecondaryTip.with_spacing 已执行直径1%..100%的独立距离调度；未设置 spacing 的既有配对配置保持原行为。两个流按距离合并，相同位置先第二后主；第二序号及覆盖场不随主间距/主散布数量重新取样。终点补齐、原地有效第二压力更新和主整笔上限接通。

第二覆盖只存于笔触级稀疏分页瓦片，以目标层局部坐标查询；主像素循环每瓦片加载一次。每个实际第二散布子印章独立扫描自身矩形；字段与主/第二事件的采样成本均有界。第二字段不成为图层、不进入历史，完成或取消释放；存储或字段上限失败回滚整个笔触。段工作量失败发生在状态推进之前，可安全重采样重试。

真实证据：

- `paint-core --test brush_dual_path` 7 项通过：1%..100%范围拒绝边界、疏密间距实际条纹/历史、第二形状散布及输入拆分一致、终点补齐、单瓦片驻留与冷页逐像素一致/取消/重做、第二字段上限回滚和最大密度拒绝后重试、选区/擦除/蒙版/偏移层、真实涂抹运输、原地升压、图片孔洞及转弯方向几何。
- `paint-core --lib dual_path_tests` 2 项通过：直接检查第二事件计数及字段，在主间距与散布数量变化后完全相同，同时主随机序号确实不同；字段完成释放、取消不留下像素；真实线程局部暂存写入失败回滚图层和历史后可重新起笔。
- 旧配对 `brush_dual` 8、整笔不透明度 `brush_opacity` 7、纹理 `brush_texture` 7、涂抹 `smudge` 3 项通过。本轮对应核心集成测试共32项（含新路径7）。
- `paint-io --test brush_dual_io` 2 项通过，新增仅 spacing 不同的关闭配置也明确拒绝旧state保存，源基线继续拒绝非默认双笔尖。
- core/io/ffi all-target clippy `-D warnings`、cargo fmt 与 git diff --check 通过。

本轮不改变 ABI、Qt 或公开格式，既有开发版仍为纹理入口版本。双笔刷 state/VBR/资源采用与原生Qt设置、组合光标提示/真实PS兼容核验仍待后续；未运行全量tools/check.py、Qt构建、跨平台或真实数位板性能验收。总体平滑、湿混、ABR动态完整映射、VBR分组扩展及冻结继续后续，完整笔刷系统未完成。


## <a id="brush-dual-size-io-validation"></a>第二笔尖尺寸保存与交换验收

2026-10-14，state15/VBR1.13/behavior12；ABI保持1.46。sizing严格对象位于dualBrush，默认省略，关闭或独立模式保留完整非默认值。能力dual-relative-size与最高版本检查生效；内核算法未改。

- brush_dual_size_exchange 3项通过：关闭/开启×独立/相对×跟随/固定规则八组，合并真实time-grid平滑，state与VBR恢复后两个带时间/压力的笔触逐像素一致、两条历史及撤销重做保持；旧state14及manifest1.12拒绝；缺失能力或错误behavior拒绝。默认状态编码/恢复字节相同、旧版本不升级。
- 严格DTO验证未知model/mode/rule/字段、缺失字段、null/类型错误与f64舍入前越界。Schema模块及manifest版本断言通过；未运行完整JSON Schema解释器验证。
- brush_dual_size_boundary 1项通过：关闭/开启及独立/相对非默认选项完整回核心；默认DTO恢复保持默认。替代上阶段旧格式临时拒绝测试。
- 原生native_relative_sizing_gate_preserves_current_catalog_and_file通过：state准备及资源包接入均Unsupported，当前预设未发布；公开库包写入返回Unsupported且已有文件字节保持。Qt还未接新尺寸，所以这些是临时入口保护，并非功能完成。
- 相关brush_dual_exchange 3项、brush_smoothing_exchange 3项通过；paint-io/paint-ffi all-targets Clippy -D warnings及workspace all-targets cargo check通过。日志brush-dual-size-io-tests/new/native/clippy/check.log。
- Release Qt应用及Rust FFI构建通过（brush-dual-size-io-build.log）；应用未运行时更新开发目录exe/DLL，DLL与验证构建SHA256一致。

未运行全仓tools/check.py或Qt交互测试。下一阶段接通原生准备与Qt分类控件/重置/有效尺寸显示，并解除临时入口拒绝；双色合成、溢出与自动描边及复合光标仍待实施。


## <a id="brush-dual-size-validation"></a>第二笔尖相对尺寸内核验收

2026-10-14，ABI1.46/state14/VBR1.12不变。核心新增DualSizing/DualSizeMode/DualWidthRule及完整不可变捕获，独立/相对/跟随/固定宽度规则真实执行；不表示双色绘制或外描边已完成。

- brush_dual_size 4项：[-511,-8,0,8,511]直径偏移夹限，配对/独立路径与显式第二半径逐像素对照、输入拆分、单条历史及撤销重做；固定宽度在0/0.25/0.7/1压力下与显式实际第二半径对照，第二曲线保留但不重复执行；独立固定路径含主尺寸抖动拆分一致；非法值及关闭保留。
- sizing_tests 2项：独立步长、固定尺寸忽略第二大小抖动、主压力变化检测/最小半径；起笔独立第二覆盖场4096像素与真实主序号0形状样本的计划相同。
- brush_dual 9项、brush_dual_path 7项旧行为通过，含图片孔洞/方向/选区/蒙版/锁/实际像素、分页、取消/撤销重做、预算和存储失败原子回滚。
- brush_dual_size_boundary 1项：旧IO拒绝启用或关闭、独立或相对所保留的非默认尺寸配置；默认DTO绑定回核心保持默认。
- paint-core及paint-io all-targets Clippy -D warnings通过。对应日志brush-dual-size-core/unit/io/clippy.log。没有运行全仓tools/check.py或Qt交互测试，本阶段没有Qt新入口。
- Release Qt应用及Rust FFI构建通过（brush-dual-size-build.log）；应用未运行时更新开发目录exe/DLL，核对DLL与验证构建SHA256一致。

后续继续显式state/VBR版本、原生准备捕获、Qt相对滑条与有效尺寸显示；双色颜色贡献、叠放/溢出/整笔合成、自动描边预设及复合光标仍未完成。固定宽度的均匀描边保证依然只针对同步路径与几何，独立动态不承诺均匀轮廓。


## <a id="brush-dual-stamp-validation"></a>逐印章双笔刷双色验收

2026-10-18，Windows，对应 [设计](../../brush/dual/brush-dual-stamp-design.md)。本阶段完成 `interleaved-stamp-v1` 的核心、state22、VBR1.28、ABI1.56 和 Qt 设置入口；不宣称修复未定位的设备输入问题，也未运行跨平台验收或全量 `tools/check.py`。

### 核心

- `paint-core --test brush_dual_color` 13 项通过。新增 `interleaved_stamp_order_overlays_later_secondary_on_earlier_primary`：在同一位置构造前主印章与后第二印章交叉，逐印章像素为后一组的蓝色，整笔分隔对照为先前主印章的红色，证明两组模型的实际顺序不同。
- 同一测试集新增 `interleaved_model_is_paged_split_deterministic_and_undoable`：192×64 画布、`max_resident_tiles=1`、拆分输入与常驻像素一致，撤销回透明、重做恢复。
- `interleaved_model_requires_paired_dry_painting` 拒绝独立第二路径和湿混，同时接受关闭状态下的模型保留值。既有 27 种贡献模式、蒙版、透明锁、选区、偏移、纸纹、图像笔尖和历史回归保持。
- 橡皮与未开启手指绘画的涂抹忽略颜色模块并正常执行；`regular_smudge_does_not_inject_the_second_color` 验证普通涂抹不会注入第二色，`finger_painting_smudge_deposits_both_dual_color_contributions` 验证手指绘画涂抹的第一笔沉积实际产生主色中心与第二色外圈，历史仍为单笔。
- `paint-core --test import` 2 项通过；空图层栈按既有 `empty-layer-stack` 契约接受，其他非法元数据/像素/预算仍拒绝。

### 保存交换

- `paint-io --test brush_dual_color_boundary` 4 项通过：颜色对象严格读写 `interleaved-stamp-v1`，state 自动升到22，旧 state21 和启用独立路径的 state22 明确拒绝。
- `paint-io --test brush_dual_stamp_exchange` 3 项通过：behavior17/`dual-color-stamp`、VBR1.28 完整往返，两条真实笔触在重开后逐像素一致；VBR1.27 和 behavior16 明确拒绝，独立第二路径包明确拒绝。
- 既有双色、纹理、来源及分组包验收未改变；旧 `separated-stroke-v1` 字节和 state16/VBR1.14 语义保持。

### 原生与 Qt

- ABI 升到1.56，新增 `PAINT_FEATURE_DUAL_COLOR_INTERLEAVED`（bit51）。`paint-ffi --test async_session groups_public_state20_exact_capture_two_strokes_and_history` 通过，确认能力位在公开 capabilities 中。
- Windows Release `cmake --build build --config Release` 通过，包含 Rust 核心、paint_ffi、cbindgen 头一致性、`drawverse.exe` 和 `qt_ui_tests.exe`；四个 C11/C++20 静态/共享 ABI 烟测实际执行通过。
- Qt `dualColorClosedValuesHighestVersionResetAndPreviewTokens` 通过：逐印章模型完整保存、导出/导入保持、state22、路径模型组合被拒绝。
- Qt `dualColorControlsTwoColorPreviewCaptureExchangeAndReopen` 通过：既有整笔分隔双色的真实预览、捕获、像素、交换和重开未回归；设置页不再显示“使用第二颜色”，开启双色后配置和旧配置规范化都固定使用背景色。
- Qt `dualColorInterleavedPreviewPixelsAndPersistence` 通过：真实逐印章预设预览非空、真实笔触产生像素、撤销历史一条，偏好保存为 state22 且模型保持 `interleaved-stamp-v1`。
- Qt 设置页新增“整笔分隔合成/逐印章交织”下拉；逐印章要求配对笔尖，独立路径组合在设置层拒绝。橡皮和普通涂抹忽略双色，手指绘画涂抹使用双色；双色湿混的涂抹/橡皮经用户确认没有实际意义，保持不处理并移出待办。

### 证据

- `artifacts/dual-stamp-core-tests.log`
- `artifacts/dual-stamp-io-tests.log`
- `artifacts/dual-stamp-ffi-test.log`
- `artifacts/dual-stamp-clippy.log`
- `artifacts/dual-stamp-qt-build.log`
- `build/bin/Release/dual-stamp-qt-result.txt`
- `build/bin/Release/dual-stamp-qt-windows-result.txt`

### 边界

整笔不透明度只应用一次；逐印章只改变主/第二贡献的叠加时机，不改变工具混合模式、选区、图层锁或历史事务。该模型不处理湿混、橡皮、涂抹和独立第二路径。实际数位板手感和跨平台仍由后续验收，未用本轮 Qt 软件窗口测试替代设备测试。


## <a id="brush-dual-validation"></a>双笔尖覆盖核心验收

2026-10-14，ABI 保持1.42，无 Qt 新入口。DualBrush/SecondaryTip 配置不可变且共享；已接 paired-dab-v1 的六种覆盖组合、独立大小/流量压力曲线、设备角度/倾斜几何、程序/图片笔尖、第二散布及形状抖动。每个实际主子印章使用独立第二随机域；先组合覆盖再纹理/整笔不透明度/选区及写入。主轮廓限制第二区域，关闭配置不执行但保留资源与预算。

原地改变有效第二压力响应会更新普通写入，曲线输出不变时不增加印章；沿用整笔不透明度上限。工作预检包含最大第二数量和最坏图片采样成本，失败不推进随机序号、不修改像素/历史。第二图片与主图片/纹理源按身份共享预算，在途编译捕获资源。

阶段证据：

- `paint-core --test brush_dual` 8 项通过：六模式数值与主边界、真实第二大小和整笔上限/历史；独立压力/原地升压及笔旋转；图片孔洞与旋转非方形；双层散布/形状随机和输入拆分一致；关闭与旧像素相同；选区/擦除/蒙版/手指涂抹/移动图层；同源预算与关闭资源/在途捕获；起笔及段工作量原子拒绝；纸纹/颜色整笔上限、透明锁与真实涂抹搬运历史。
- 相关 `brush_mask` 5、`brush_opacity` 7、`brush_scatter` 7、`brush_texture` 7、`smudge` 3 项回归通过（连同双笔尖共37项，新增第8项另行运行）。
- `paint-io --test brush_dual_io` 2 项通过：启用与非默认关闭均明确拒绝旧状态保存；原始来源基线不允许丢弃双笔尖配置。既有纹理交换3项与来源包6项通过。
- `paint-ffi --lib brush_preparation::tests` 9 项通过，准确准备/纹理生命周期/来源及 ABR 交接仍有效。内部旧转换补默认值，预设标量编辑保留 DualBrush。
- core/io/ffi all-target clippy `-D warnings`、cargo fmt 与 git diff --check 通过。

本阶段不代表完整双笔刷已完成。第二独立路径间距/调度、state/VBR交换、原生Qt分类与资源采用、组合光标策略及真实PS兼容核验继续后续；旧格式明确拒绝非默认对象。没有新增 ABI 标志，未运行 Qt 构建、全量 tools/check.py 或实机性能/跨平台验收；既有开发版仍为纹理入口版本。完整系统的平滑、湿混、ABR动态与VBR分组扩展仍未完成。
