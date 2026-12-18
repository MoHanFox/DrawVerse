# 湿混与涂抹验收汇总

本文合并自原 `docs/validations/brush/wet/` 下的 24 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [时间喷枪验收](#brush-airbrush-validation)
- [混合与双笔刷性能验收](#brush-mix-performance-validation)
- [起收笔原生入口验收](#brush-taper-abi-validation)
- [起收笔实际绘画验收](#brush-taper-document-validation)
- [起收笔预设与交换验收](#brush-taper-io-validation)
- [起收笔曲线与笔尾调度验收](#brush-taper-kernel-validation)
- [起收笔 Qt 验收](#brush-taper-ui-validation)
- [湿混原生入口 ABI1.50 验收](#brush-wet-abi-validation)
- [二维湿混载色内核验收](#brush-wet-carrier-validation)
- [湿混与颜色动态验收](#brush-wet-color-validation)
- [湿混文档笔触验收](#brush-wet-document-validation)
- [湿混双色原生入口验收](#brush-wet-dual-abi-validation)
- [湿混双色 Document 验收](#brush-wet-dual-document-validation)
- [湿混双色 Engine 归还验收](#brush-wet-dual-engine-validation)
- [湿混双色保存交换验收](#brush-wet-dual-io-validation)
- [湿混双色 Qt 组合入口验收](#brush-wet-dual-ui-validation)
- [湿混双色贡献场性能验收](#brush-wet-field-performance-validation)
- [湿混状态与VBR交换验收](#brush-wet-io-validation)
- [湿混共享工具载色与原生会话验收](#brush-wet-owner-validation)
- [湿混双载色状态验收](#brush-wet-pair-validation)
- [湿混 Qt 参数与真实绘画验收](#brush-wet-qt-validation)
- [湿混统一设置与载色策略验收](#brush-wet-settings-validation)
- [二维湿混涂抹验收](#brush-wet-smudge-validation)
- [涂抹及参数提示验收（2026-10-12）](#smudge-validation)


## <a id="brush-airbrush-validation"></a>时间喷枪验收

2026-10-18，Windows，对应 [设计](../../brush/wet/brush-airbrush-design.md)。本阶段完成预设设置、state23/VBR1.29、ABI1.57、Rust 定时沉积和 Qt 计时器；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_airbrush` 2项通过：40ms未到50ms间隔不沉积、50ms和100ms各追加一次且整笔一条历史；禁用、移动点和涂抹模式分别拒绝。
- `paint-io --test brush_airbrush_exchange` 1项通过：`time-interval-v1`完整保存到state23/VBR1.29/behavior18/`airbrush`能力，重开读取原值；旧VBR1.28和state22明确拒绝。
- `paint-core --test brush_dual_color` 13项与相关既有回归保持；双色/湿混/涂抹行为未被喷枪路径改变。
- 严格Clippy通过；Windows Release构建、cbindgen头一致性及四个C/C++ ABI烟测通过。
- Qt `airbrushTicksWhileStationaryAndStopsAtStrokeEnd` 通过：按住不动约140ms后低不透明度像素实际加深、结束仍为一条历史、state版本23；已有双色Qt三项回归通过。
- 设置页在“传递”分类提供“喷枪”和1–1000ms间隔；预览仍固定白色/正常模式，定时器只在真实绘画期间运行。

边界：喷枪只支持干画笔和橡皮；普通涂抹、湿混和手指绘画涂抹不启用时间喷枪。喷枪 tick 复用文档事务和历史，不单独增加历史命令。双色喷枪的累积色量仍按双色场规则，不宣称与单色喷枪有相同逐tick加深曲线。证据在`artifacts/airbrush-core-tests.log`、`artifacts/airbrush-io-tests.log`、`artifacts/airbrush-qt-build.log`及Qt测试结果。


## <a id="brush-mix-performance-validation"></a>混合与双笔刷性能验收

### 低流量覆盖停滞补充（ABI1.46，格式不变）

精确比较 accumulated == previous，仅稳定操作、非纸纹、整笔覆盖路径跳过重复颜色重建和混合。不使用近似误差，独立第二场仍按原规则累积。普通硬尖及软边有色动态两组共486种模式/目标/双笔刷组合，对照测试专用旧路径，完整真实瓦片和撤销重做均一致；软边组断言新分支确实触发。Release单项回归通过；Debug同项因耗时主动中止，随后使用Release完整运行63.71秒通过。paint-core all-targets Clippy -D warnings通过。

Release基准沿用512画布/128与256px/40%不透明度，新增软边50%硬度、25%流量、主与第二1%间距、同一笔内四次来回覆盖。3次中位数含End历史，全部16组前后摘要相同。

| 场景 | 直径 | 补充优化前ms | 补充优化后ms | 比例 |
|---|---:|---:|---:|---:|
| 软边混合 | 128 | 785.895 | 483.799 | 1.62x |
| 软边双笔刷 | 128 | 899.083 | 782.419 | 1.15x |
| 软边混合+双笔刷 | 128 | 1156.700 | 895.421 | 1.29x |
| 软边混合 | 256 | 1531.483 | 985.783 | 1.55x |
| 软边双笔刷 | 256 | 1718.670 | 1483.683 | 1.16x |
| 软边混合+双笔刷 | 256 | 2294.495 | 1759.684 | 1.30x |

单次划线没有显著收益，原始证据brush-mix-stagnant-before/after.log；来回覆盖证据brush-mix-retrace-before/after.log、真实像素/历史brush-mix-stagnant-test-release.log。不把CPU固定输入结果当作Qt视口或实体数位板延迟结论。本轮未改Qt行为，未跑Qt测试或全仓tools/check.py。

Release Qt应用与Rust FFI构建通过（brush-mix-stagnant-build.log）；应用未运行时更新build/qt/bin/Release的exe/DLL，DLL SHA256与验证构建相同。

2026-10-14，无ABI/state/VBR变化（当前ABI1.45/state13/VBR1.11）。设计见brush-mix-performance-design.md。主/第二圆尖保守平方距离快路径；整笔达到当前压力上限且操作稳定时跳过重复混合，独立第二覆盖场达到1时跳过重复采样。纸纹和发生过笔/橡皮翻转的主路径不使用此跳过。间距、预算、选区/AA和事务不改变。

工具详情下拉使用窗口Popup跨原生面板置顶，Qt6.5窗口回退含焦点/Esc/外部点击关闭与父项恢复；普通面板下拉未升级到置顶窗口。预览固定正常模式，删除有色底和额外混合预算。模式改变仅通知工具并持久化，不重建预设列表，不失效预览；跨文档restore按完整当前预设行比较，保留相同定义的正常预览、错误、token与在途请求。修改定义仍换token。

### Release基准

命令：cargo run --manifest-path core/Cargo.toml -p paint-core --example brush_mix_performance --release --locked。512x512画布、有色底、40%整笔不透明度、主/第二1%直径间距、80个相同输入、3次中位数，计时含起笔/绘画/End真实历史，不含Qt视口渲染。前后10组稀疏像素摘要逐项相同；摘要不代替下面的全瓦片回归。

| 配置 | 直径 | 优化前ms | 优化后ms | 比例 |
|---|---|---:|---:|---:|
| normal | 128px | 118.923 | 22.753 | 5.23x |
| multiply | 128px | 183.419 | 22.905 | 8.01x |
| dual-path | 128px | 207.099 | 40.649 | 5.09x |
| dual-paired | 128px | 203.544 | 25.603 | 7.95x |
| multiply-dual | 128px | 244.039 | 43.140 | 5.66x |
| normal | 256px | 234.209 | 30.326 | 7.72x |
| multiply | 256px | 345.002 | 30.897 | 11.17x |
| dual-path | 256px | 362.809 | 55.420 | 6.55x |
| dual-paired | 256px | 394.413 | 37.676 | 10.47x |
| multiply-dual | 256px | 470.160 | 60.957 | 7.71x |

原始证据：artifacts/brush-mix-performance-before.log、brush-mix-performance-after.log。CPU/系统负载影响时间，本轮未测实体数位板输入延迟、复杂图片双笔尖或GPU，不把这些固定输入结果宣称为所有场景倍率。

### 最小对应回归

- paint-core brush_blend 6、brush_dual 9、brush_pressure 7项通过，含复杂图片/纹理/颜色/选择/分页与四类操作；饱和跳过参考回归开启测试专用旧路径，27模式×3目标×3双笔刷路径，比较所有真实图层/蒙版瓦片和撤销/重做，不仅比较合成预览。
- 圆尖保守边界对原hypot公式的硬度/大小/边缘逐值比较通过；paint-core全targets Clippy -D warnings通过。
- Qt toolComboDropdownStaysAboveNativePanels在DPR1/2的窗口/强制Qt6.5回退均通过：真实浮动面板覆盖彩色底、屏幕合成像素必须为菜单背景、Esc/重新打开/选择；截图brush-mix-dropdown-1/2.native/fallback.png人工检查。不是只检查z值。
- Qt模式模型与真实笔触/预览/捕获/共享持久化通过；正常预览缓存跨模式相同，主动重生成仍相同，真实混合/历史保持。DPR2另含普通图层混合悬停（停靠/浮窗）、预设独立值/旧请求拒绝、双笔刷真实资源与历史、涂抹和魔棒回归，共10项（不含init/cleanup）。Release Qt与生成头检查通过。

未运行tools/check.py全仓，不报告完整检查通过。双色复合/自动描边、时间平滑IO/原生设置、湿混与ABR高级映射继续后续。


## <a id="brush-taper-abi-validation"></a>起收笔原生入口验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-taper-abi-design.md)。ABI1.51新增STROKE_TAPER（bit46）及显式prepare_state_taper、library_package_read_taper/write_taper，复用原prepared起笔/工具两色/湿混租约。支持级别保存在准备Recipe和资源重建中；原Legacy/Wet入口继续拒绝新起收笔。未修改DTO布局、state18或VBR1.22格式。

最小相关验证已通过：

- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session public_ --locked`：6项通过，包含3项新起收笔及3项旧湿混公开入口回归。新测试覆盖启用/关闭、干绘/湿混的准确准备字节及真实异步两笔，完整线性像素剪贴数据逐字节对照Rust Document；单笔历史、撤销重做和湿混载体revision/中心颜色一致。开始后准备另一修订、第二笔开始后销毁库句柄，仍保持原捕获。
- 新公开入口的版本/feature、参数错误清零、失败草稿保留当前目录均通过。图片VBR在新资源目录写读，size-only和无效输出指针不安装PNG；完整输出后资源存在、配置JSON一致，坏JSON不覆盖文件。持有旧图片票据、准备新无图片修订后再次读取旧票据，完整起收笔和图片身份保持，资源准备Recipe重建支持级别未丢失。
- `cargo test --manifest-path core/Cargo.toml -p paint-ffi --lib old_native_entries_reject --locked`：2项旧Wet/Taper保护用例通过，旧接口支持边界和失败不发布/不写文件保持。
- paint-ffi所有目标Clippy（-D warnings）通过。使用paint-api-gen生成头后，Windows Release及生成头字节检查通过。
- C/C++ static/shared四项ABI通过；共享smoke实际调用新增准备（含旧合法state兼容）和新包接口的坏路径/清零分支，既有DTO尺寸和偏移断言保持。完整新state18执行由上述公开Rust C ABI测试覆盖，不以坏路径调用替代像素验证。
- Qt6.8.3 windows平台、software Quick、环境倍率1：现有双色控件/像素/保存交换及湿混涂抹强度/手指策略/历史两项通过（初始化清理共4 passed，0 failed）。未添加尚未存在的起收笔Qt测试或参数入口，跨平台验收后置。

日志：`artifacts/brush-taper-abi-{tests,legacy,clippy,header,release,smoke}.log`和`brush-taper-abi-qt.txt`（本机输出不入库）。现有工具链包装器执行，无新依赖；无关全量未重跑。Windows开发版在确认应用未运行后同步构建。

下一阶段：Qt完整state18镜像/关闭值与resetState基准、目录复制/重开/VBR、真实白色自动预览及设置页接入；更新Qt最低ABI与所需能力后改用新入口。当前仍无用户可见起收笔设置，不能据此宣布完整笔刷系统完成；湿混双色/橡皮、完整ABR/16位、非分隔、VBR分组及其余整体验收继续后续。


## <a id="brush-taper-document-validation"></a>起收笔实际绘画验收

2026-10-16，Windows。对应 [设计](../../brush/wet/brush-taper-document-design.md)，前置 [数值与调度内核](wet.md#brush-taper-kernel-validation)。

已接Rust Document真实执行：`begin_tapered_brush_stroke`与`begin_configured_tapered_wet_brush_stroke`捕获参数，现有结束/取消/历史入口继续共用。仅活动笔尾保存图层/两份贡献场的首次写入Arc和有界执行检查点，未克隆整笔before或完整贡献映射；恢复后调用原绘画、橡皮、涂抹和双色算子。第二图片笔尖在最终尺寸缩放后重新计算mip/几何。原双流1e-9位置平局规则只规范累计弧长，保留设备点和顺序。滤波单次输入累计计算所有笔尾重绘预算，不能通过拆成4ms点绕开限制。

实际相关验证：

```text
cargo test --manifest-path core/Cargo.toml -p paint-core --lib taper_document --locked
cargo test --manifest-path core/Cargo.toml -p paint-core --lib brush_smoothing --locked
cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_dual_color --test brush_dual_path --test brush_blend --test brush_wet_smudge --test brush_opacity --test brush_texture --test brush_taper --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-core --all-targets --locked -- -D warnings
cmake --build build/verify-ui --config Release
ctest --test-dir build/verify-ui -C Release -R "^abi_(c|cpp)_(static|shared)$" --output-on-failure
```

使用现有工具链包装器、Qt6.8.3 windows平台/software Quick、环境倍率1。最终10项新Document用例通过，8项平滑回归通过，7个相关集成测试文件共52项通过，Clippy通过；Release及cbindgen生成头字节检查通过，4项C/C++ static/shared ABI通过。Qt实际现有双色绘画/捕获/交换/重开与湿混涂抹强度/手指策略/历史两项通过（含初始化清理4 passed，0 failed）。对应日志均在本机`artifacts/brush-taper-document-{tests,smoothing,regressions,clippy,release,abi}.log`和`brush-taper-document-qt.txt`，不入库。

- 新增仅测试参考路径：预先知道最终滤波弧长，立即冻结每个调度命令，按最终曲线只执行一次，完全不恢复活动尾部。40组最终像素逐点相等：10种算子/配置乘普通、选区、蒙版、偏移+透明锁四种目标，含随机散布/形状/颜色、方向/倾斜、主图片、纸纹/局部纹理、灰度/双色配对与独立路径。另验证第二图片缩放和极接近间距双流平局。
- 双色独立路径每次输入后，与对应当前终点的一次性参考逐像素相等，检查旧尾部被清理而非叠画。原始快照保持，真实撤销/重做和取消全部恢复，完成仅新增一条历史；无变化的蒙版橡皮允许不新增历史。首轮测试曾错误要求所有蒙版橡皮操作都发生变化，修正该测试前提后通过，像素检查保持。
- 湿混绘画、湿混涂抹和旧涂抹与一次性参考像素一致；湿混返回载体revision、网格大小及逐格颜色一致。实际文档仅允许1块像素驻留，触发真实暂存分页。该压力用例约60秒，未反复扩大到无关整套测试。
- 1024px长轨迹，整笔before超过8块瓦片，活动尾部记录不超过4、三类日志各不超过2块；独立透明度曲线验证上限不被当成流量，关闭和双零长度与旧绘画逐像素相等。
- 高平滑/拖绳下只使用滤波弧长，释放前后像素相等，不在原始鼠标终点补线。记录窗口预算失败、滤波累计重绘预算失败、非法后续输入及真实暂存盘写入失败均整笔恢复且不增加历史，包含湿混路径；普通不带尾部的相同滤波输入可成功，确认额外预算来自实际重绘工作。

尚未完成：起收笔预设字段/完整关闭基准、state/VBR保存交换、原生准备和C ABI、Qt设置及自动白色预览参数。当前不在用户界面提供起收笔，也不宣称完整笔刷系统已完成。大笔尖/极密集/超长活动尾部仍可触发明确预算错误并回滚，没有提高间距或静默丢印章。无ABI或格式版本变化；跨平台验收按用户要求后置。Windows开发版在确认应用未运行时同步本次构建，现有界面行为保持，后续接入完整参数链路。


## <a id="brush-taper-io-validation"></a>起收笔预设与交换验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-taper-io-design.md)，代码已由用户临时保存为d340ee7，本次补齐发布验收，不改写该提交。

BrushSettings/BrushDefinition/BrushProgram捕获完整起收笔，普通Rust起笔和配置湿混入口自动采用；显式起笔参数仍可覆盖。state18、VBR1.22/behavior15及stroke-taper能力保存启用/关闭的两端长度、四条独立曲线、最低比例和插值方式。默认省略，旧状态/包不升级；混包按全部需求取最高版本。f64范围、曲线端值与顺序先验证，再转换f32，舍入导致节点重合也拒绝。ABR来源记录维持旧模型，不能将新起收笔写入旧基线；用户当前配置可以独立附带原来源。

实际最小验证结果：

- 新增6项IO测试通过：启用/关闭与普通/双路径双色/湿混组合的真实两笔像素和载色、单笔历史及撤销重做；state和VBR往返、持有不可变修订后编辑目录、旧版本默认字节保持、混包最高版本和降级拒绝、严格字段/null/舍入前范围与节点端值、公开示例执行。图片/纸纹与ABR原来源在全新资源目录重开后像素一致，原包及来源记录字节保持，取消保存不覆盖原文件。日志`artifacts/brush-taper-io-final-tests.log`。
- 相关旧回归12项通过：平滑交换3项、湿混交换4项、图片VBR4项、v7来源与七代混包像素/字节1项。日志`brush-taper-io-tests.log`及`brush-taper-io-source-regression.log`；前一个日志包含当时5项新IO用例，新增公开示例和修订持有检查后的最终6项以final日志为准。
- 新增1项原生保护测试通过，分别覆盖启用和关闭配置、普通及wet准备入口、两代库包读写与普通写入口，全部Unsupported，不采用目录也不覆盖已有文件。日志`artifacts/brush-taper-io-native.log`。现有ABI1.50仍不宣称支持起收笔，Qt镜像尚未接入。
- Schema `core/crates/paint-io/tests/fixtures/schema-history/wet/vbr-taper-v1.22.schema.json`及三份公开示例已验证：启用/关闭通过、越界拒绝，另核对旧湿混/关闭双色/设备来源、舍入前端值和湿混+起收笔组合。JSON Schema说明跨节点严格顺序及f32重合由Rust语义验证。日志`artifacts/brush-taper-io-schema.log`。
- workspace所有目标编译、paint-core/paint-io/paint-ffi所有目标Clippy（-D warnings）通过；Windows Release及生成头字节检查通过，4项C/C++ static/shared ABI通过。Qt6.8.3 windows平台、software Quick、环境倍率1的现有双色绘画/保存交换和湿混跨文档持久化/VBR两项通过（含初始化清理4 passed、0 failed）。日志`brush-taper-io-{check,clippy,release,abi}.log`及`brush-taper-io-qt.txt`。未跑无关全量或跨平台验收。

命令使用现有本地工具链包装器，主要为`cargo test -p paint-io --test brush_taper_exchange --locked`、相关文件/函数过滤测试、`cargo test -p paint-ffi --lib old_native_entries_reject_taper --locked`、三crate Clippy、既有CMake Release和ABI CTest。构建日志记录实际工具与命令；无新增依赖或C ABI版本变化。

当前完成范围是Rust预设和保存交换，尚无起收笔设置控件。Qt镜像/重置基准、明确支持state18的新原生准备与库包入口、真实白色预览参数接入仍待下一阶段；旧入口保护届时按支持范围解除。完整ABR/16位、湿混双色/橡皮、非分隔、VBR分组和整体验收继续后续，完整笔刷目标未完成。Windows开发版仅在确认应用未运行后同步构建。


## <a id="brush-taper-kernel-validation"></a>起收笔曲线与笔尾调度验收

2026-10-16，Windows。设计见 [起收笔内核](../../brush/wet/brush-taper-kernel-design.md)。本次只验证独立Rust数值和命令调度；Document像素回算、单笔历史、设置保存、C ABI和Qt入口尚未实现，不能据此宣布画布起收笔功能完成。

实际命令（使用现有本地工具链包装器执行）：

```text
cargo fmt --manifest-path core/Cargo.toml --all
cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_taper --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-core --all-targets --locked -- -D warnings
```

最终结果：10项测试通过，Clippy通过。日志：`artifacts/brush-taper-kernel-tests.log`、`artifacts/brush-taper-kernel-clippy.log`（本机验收输出，不入库）。测试源为`core/crates/paint-core/tests/brush_taper.rs`。

- 尺寸/透明度独立曲线、最低值、起收笔重叠取min、线性与PCHIP、非单调平滑曲线保持范围；关闭值保留、零长度无作用、零最低值单点透明。
- 非法长度/端点/NaN/越界距离、零和最大容量；输入完整坐标、压力、倾斜、旋转、切向压力及单调时间/id验证。
- 400个交替主/第二流记录，含相同弧长记录及完整设备通道；逐条、13条与整批调度最终命令一致，每次预览与完整轨迹数值参考一致，冻结前缀的全局起笔距离不重置。这是调度命令比较，不是像素或PS视觉等效验证。
- 2000条长轨迹、容量4，仅保留4条活动笔尾；满容量后前进可正常冻结前缀，空输入前进会更新笔尾，相同终点空输入不生成重绘，结束只处理剩余尾部且不添加新终点。
- 同点密集尾部容量失败不改变状态；65536条上限成功，上限+1拒绝。已冻结记录仍参与id/时间次序约束。
- 错误批次、取消未采用、过期与异源计划不改变状态；同一不可变基础允许分支，提交不修改另一分支；结束后拒绝追加/再次结束。

无已有绘画路径、依赖、ABI或文件格式修改，因此未重跑Qt、IO或跨平台验收，也未替换开发版可执行文件。后续必须把同一调度器接到真实瓦片/覆盖场/湿混载体检查点，验证有限笔尾像素重绘、分页/选区/蒙版/锁/双流/随机以及失败整笔回滚，再接参数持久化和界面。保留用户确认的平滑拖绳距离，结束不补到原始鼠标位置。


## <a id="brush-taper-ui-validation"></a>起收笔 Qt 验收

2026-10-16，Windows 11 / Qt 6.8.3 Release，software Quick，环境倍率 1。对应[设计](../../brush/wet/brush-taper-ui-design.md)。

Qt 完整镜像 state18 的 strokeTaper，关闭值、复制及 resetState 基准均保留；默认对象省略，不改变旧预设版本。当前预设、准确准备、白色自动预览、保存重开及 VBR1.22 包交换已改用 ABI1.51 显式 taper 入口，最低版本和 feature 检查同步。无新增 ABI 或格式版本。

设置页增加起收笔分类、总开关、起/收端选择、0–4096 文档像素长度、独立尺寸/opacity 曲线与最低比例。共用曲线编辑器，端点固定，编辑自动 PCHIP，旧 linear 数据保持；横轴与最低值说明明确采用距离语义。窄参数列启用至少 200px 内容的横向滚动，扩大面板后完整显示，未改变其他分类的原宽度策略。

Windows Release 和生成头一致性检查通过。最小 Qt 五项通过（含初始化、清理共 7 passed，0 failed）：

- `taperModelPreservesClosedCurvesResetAndExchange`：启用/关闭、f64 长度、自定义曲线、独立最低比例、复制初始基准、重置、快照恢复和包导入基准；最高 state18、behavior15/capability、旧默认版本不变；九类非法范围/类型/字段/模型/端点/f32 重合及低版本夹带原子拒绝。
- `taperControlsCaptureWhitePreviewPixelsVbrAndReopen`：真实键盘输入长度、鼠标启用、编辑器加节点后 PCHIP、实际引擎预览非空且所有有 alpha 像素 RGB255；真实笔触途中关闭预设仍执行捕获版本，笔端 alpha 小于中央；VBR 导出并在新资源目录导入的真实完整图像相等，撤销重做相等，关闭效果则像素不同；关闭配置实际落入偏好并重启恢复，无 QML 警告。
- 既有 `smoothingControlsPreviewCaptureExchangeAndPreferencesReopen`、`wetModelPreservesClosedPolicyResetBaselineAndExchange`、`brushToolbarTransferTracksActivePresetForPaintAndErase` 回归通过。

布局修改后重跑起收笔真实完整链路及共用编辑器的平滑回归两项，通过（初始化清理共 4 passed）；截图人工检查扩大面板后长度、四向节点控制与两条曲线完整可读。窄列内容宽度下限有断言。日志 `artifacts/brush-taper-ui-{release.log,qt.txt,layout-qt.txt}`，截图 `artifacts/brush-taper-ui.png`，均为不入库本机产物。未重跑无关全量，未进行跨平台或真实硬件压力验收。

本阶段起收笔已具有用户可见入口。内核的单双流/双色/湿混/涂抹/选区/蒙版及失败回滚矩阵沿用前置 Document、IO、ABI 阶段证据，不将本轮普通笔触 Qt 用例冒充全部算子重验。完整笔刷系统仍有湿混双色/橡皮、非分隔双笔刷、高级 ABR/16 位与 VBR 分组及整体预设验收等后续范围。


## <a id="brush-wet-abi-validation"></a>湿混原生入口 ABI1.50 验收

2026-10-15，Windows/MSVC/Rust、Qt6.8.3 Release。ABI1.50/WET_BRUSH bit45新增共享工具句柄、状态/清洗/准确准备装载、异步会话绑定和显式湿混state/包入口。state17/VBR1.15/behavior14保持；Qt参数页尚未接，旧prepare/package入口继续拒绝新配置。只验证本阶段及相关路径，未运行完整tools/check.py。

- async_session::wet_api三项公开接口测试通过，日志artifacts/brush-wet-abi-public.log。32/40字节DTO和中心字段offset24，版本50/能力标记、空载/手动清洗装载、描述reserved/size/radius越界拒绝且原载体不变；错类型/过期句柄及错误输出清零。修改当前库后指定旧准备仍使用旧load，指定新准备才用新load。
- 公开会话绑定验证跨core错误归属与序号清零；实际两个独立core/session共享工具，真实两笔图层序列化像素与Rust配置湿混参考逐字节一致，中心载色一致。绘画期间info/clean/reload返回Busy且输出清零，活动会话重绑异步Busy保持当前笔触；取消不采用新载色，undo/redo保持像素；销毁工具令牌和库令牌后，已绑定会话/已捕获笔触仍可成功绘画。
- 新库包读写入口完整保留关闭非默认wetMix；旧入口Unsupported且已有文件不改，size-only/完整读取与文件重开保持。不是旧程序子集无资源包接口的扩展。
- 原生wet_七项通过，日志brush-wet-abi-native.log：Weak限额包含销毁令牌后仍被强引用的64个工具，释放一个所有者可再创建；共享图片笔尖/纹理经新包入口落资源后，state17准备保持完整湿混和同源Arc，捕获预设在外部库令牌销毁后仍可编译；旧入口拒绝及既有四项异步湿混/历史/取消/预算/New/stop回归保持。限额单位测试使用与会话同类的Arc保留来隔离全局并发，未创建64个实际绘画会话。
- 去重共10项相关Rust用例。workspace/all-targets cargo check、paint-ffi全目标clippy -D warnings通过（brush-wet-abi-{check,clippy}.log）。
- cbindgen生成头并由Release构建内--check确认，应用/FFI构建通过（brush-wet-abi-{header,build}.log）。四项C/C++静态/共享smoke通过（brush-wet-abi-smoke.log）：DTO布局、实际create/info/clean/reload拒绝/destroy调用；C检查版本/功能位。现有Qt颜色设置/捕获/真实预览/VBR/保存重开/绘画历史回归通过（brush-wet-abi-qt.txt）。Qt仍使用旧入口，不宣称湿混交互完成；部署工具仍提示SDK缺translations/catalogs.json，--no-translations构建成功。

外部工具最多64个仍被令牌/排队绑定/会话持有的对象，默认内部会话工具不占外部配额；全局tombstone限制仍有效。共享Arc在取出后释放注册表锁，准备装载只try_result，不在调用线程等待编译。手动动作不产生文档历史；40字节状态只报告载体中心预乘RGBA，未初始化与busy/error区分由返回状态和INITIALIZED标志决定。

后续：Qt state17镜像/关闭配置/重置基准与保存、统一共享工具绑定/寿命、湿混分类参数与手动清洗装载按钮、实际有色底预览；随后推进双色湿混、收尖、非分隔、高级ABR及完整设备/跨平台/性能验收。新原生能力不等于完整笔刷系统或用户界面已完成。


## <a id="brush-wet-carrier-validation"></a>二维湿混载色内核验收

2026-10-15，Windows/Rust，纯paint-core数值组件，无ABI或现有state/VBR变化。尚未接BrushDefinition/Document事务或Qt；不宣称应用已经可以使用湿混笔刷。

cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_wet_carrier --locked：7项全部通过，日志artifacts/brush-wet-carrier-core.log。

- 两维红蓝载色保持不同位置颜色，中心为线性混合；移动后保留分布，事务克隆保持原数据，UV外/NaN透明。
- 载色、拾色、混合、沉积的预乘RGBA逐项计算，半透明取样不重复乘alpha；透明底稀释、干笔零取样与零沉积。
- 旋转90度、圆度0.5、压力尺寸变化的实际世界格点及输出颜色。
- 在实际RGBA数组与blend_pixel上完成“读取全部→写入全部→提交载体”，下一准备读取前次写入而非旧底图；这是载色组件的像素回归，不是Document历史测试。
- 距离消耗与拆分在1e-6容差内一致，驻点不消耗，清洗/重载与重置路径，consumption=1边界。
- 非有限/超范围参数、几何和取样权重/回调失败不改变载色；独立来源准备、过期准备和清洗后的旧准备拒绝。基础状态的克隆可用于事务快照，不使用全局对象身份。
- 最大64×64网格4096次取样，最小直径与512边界。源码审计：原/下一/输出三个Pixel网格加一份20字节WetSample网格，转换Arc前释放源，单准备数据载荷约272KiB峰值；不把此数据量当作实测进程内存或性能结果。

paint-core全目标clippy -D warnings和git diff --check通过，日志artifacts/brush-wet-carrier-clippy.log。未运行完整tools/check.py；没有界面变化，本轮不重新部署Qt程序。

下一阶段仍需真正接入逐印章Document采样/写入/预算、取消和历史暂存失败回滚、目标/合成/蒙版取样及选区/锁、持续载色清洗/重载调度、state/VBR/准备桥和Qt；ABR高级映射、收尖和其他全系统验收仍未完成。


## <a id="brush-wet-color-validation"></a>湿混与颜色动态验收

2026-10-15，Windows/MSVC/Rust、Qt6.8.3 Release。真实湿混Document允许既有ColorDynamics，未增加ABI、state或VBR版本。仅验证本阶段及相关回归，未运行完整tools/check.py。

- 新增brush_wet_color五项真实文档测试通过：两种频率×像素/蒙版/透明锁×四种工具混合共24组合，与普通纯载色单印章参考误差小于2e-6；改变标志及真实undo/redo一致。另验证透明沉积不因背景色产生油墨、压力opacity/载色alpha只作用一次、原始载体不被直接变色、关闭参数位级保持、两种频率可见差异、取消恢复。
- 同组测试以图片、局部纹理、纸纹、散布、灰度双路径和时间平滑组合验证分页/输入拆分、返回载体及历史；启用与关闭动态确有像素差异。与既有brush_color_dynamics九项、brush_wet_document十二项共26项集成用例通过，日志artifacts/brush-wet-color-core.log。
- prepared_color_transform_preserves_legacy_sampling_bits：20,736组开关/频率/参数/种子/笔触序号/散布child/两色alpha与灰度组合，对照保留的旧算法；prepare/apply及普通sample均逐f32位一致。Debug和Release均通过，日志brush-wet-color-reference.log及brush-wet-color-reference-release.log。
- 内部wet三项回归通过，暂存与历史写失败分别覆盖颜色动态开/关，整笔恢复像素、已有历史及调用方载体；滤波静止压感总预算回归保持。日志brush-wet-color-failure.log。既有brush_color_exchange五项真实参数/state/VBR/像素回归通过，日志brush-wet-color-io.log。去重共35项Rust用例，位级参考在两个构建配置执行。
- paint-core/paint-ffi全部目标clippy -D warnings、生成头--check、Release构建及四项静态/共享C/C++ ABI smoke通过，日志brush-wet-color-{clippy,header,build,abi}.log。
- Qt colorDynamicSettingsUseCapturedForegroundBackgroundAndRoundTrip通过：实际设置、两色与模式捕获、预览、VBR/保存重开、真实像素和undo/redo。日志brush-wet-color-qt.txt；这是现有普通笔刷回归，尚没有Qt湿混入口。

每实际主印章准备一次随机变换，沉积取样后再变色，RGBA账本保持湿混语义，蒙版在变色后转可见灰度；额外工作纳入印章与像素预算。未增加性能达标声明。

后续：湿混独立参数IO、完整准备桥/ABI/Qt和工具载色清洗/重载调度；有效双色湿混仍明确拒绝。收尖、非分隔绘制、高级ABR和完整跨平台/设备验收仍未完成，不将本阶段视为完整笔刷系统完成。


## <a id="brush-wet-document-validation"></a>湿混文档笔触验收

2026-10-15，Windows/MSVC/Rust及Qt6.8.3 Release。Rust实际Document已接二维载色，新增专用起笔/结束方法；无新ABI/BrushSettings/state/VBR字段，Qt没有湿混入口，不宣称整个湿混系统完成。只运行相关回归，未运行完整tools/check.py。

- brush_wet_document：12项全部通过，日志artifacts/brush-wet-document-core.log。真实红蓝二维搬运、调用方初始载体保持、成功返回载体、单历史及像素undo/redo/取消；分页与输入拆分/图层偏移；目标/可见合成取样只写目标且能读前次印章结果；0opacity/0flow仅拾色；选区外拾色、羽化覆盖与压力opacity上限各作用一次；蒙版可见灰度与合成取样明确拒绝；透明锁逐像素精确alpha；纯载色条件27工具模式与普通绘画数值核对；图片/局部及纸纹/散布/灰度双路径16组合分页像素一致；时间平滑同时间线及历史；低压亚像素/画布外/错误橡皮与段预算原子回滚；结束入口不混淆。
- 内部3项wet回归全部通过，日志artifacts/brush-wet-document-failure.log：暂存写失败恢复已绘印章；历史写失败恢复像素、保留旧历史和可撤销的旧条目；4ms平滑生成的多次静止压感印章合计预算，超限整笔恢复。原始工具载体始终未采用在途结果。
- 相关旧画笔混合6项、旧双色9项、涂抹3项及二维载色7项均通过，日志artifacts/brush-wet-document-regression.log；本轮去重共40项相关Rust用例。非湿混仍走原语义。
- paint-core/paint-ffi全目标clippy -D warnings、cbindgen头--check、Release构建、静态/共享C/C++4项ABI smoke和现有Qt真实描边/捕获/VBR/历史用例均通过。日志brush-wet-document-{clippy,header,build,abi}.log及brush-wet-document-qt.txt。

载色准备先完整读取，再逐瓦片提交像素，最后提交本印章载色；原图/贡献账本依旧分页。零权重格点不读颜色，整数位置不读取权重为零的双线性邻点，图像覆盖计划复用。当前印章直径允许正的亚像素值，初始载色网格标称仍1..512。载色是工具状态，文档undo/redo恢复像素而不重新计算或撤销工具载色。

仍待完成：颜色动态/双色湿混组合暂明确拒绝，独立IO/准备桥/ABI/Qt及自动清洗/重载调度未接；完整ABR、收尖、其他扩展和实体设备/跨平台/性能验收不在本轮通过范围。不以合成回归耗时宣称交互延迟达标。

后续更新：颜色动态临时拒绝已由[湿混颜色动态阶段](wet.md#brush-wet-color-validation)解除；该阶段保持载体隔离和完整失败回滚。其余未完成范围仍有效。


## <a id="brush-wet-dual-abi-validation"></a>湿混双色原生入口验收

2026-10-16，Windows，ABI1.52，WET_DUAL_COLOR bit47。对应[设计](../../brush/wet/brush-wet-dual-abi-design.md)。state19/VBR1.23沿用保存阶段，不新增格式版本。

增加明确的完整准备/包读写三入口、80字节双角色info及复用前景/背景描述符的原子reload，共5个导出。准备支持等级保留到图片修订重建；旧Legacy/Wet/Taper入口仍拒绝新策略，包括关闭值。既有prepared笔触完整捕获，经已有Engine/Document双载色执行。手动与自动装载共用核心标称尺寸映射，普通湿混只装主载体而保留未使用副载体，clean清洗两个角色。旧reload对新策略明确Unsupported。

最小相关验证：

- `paint-ffi --test async_session public_` 共9项通过（新增3、旧湿混3/起收笔3）。新真实绘画用例覆盖起收笔开/关、湿混开/关及配对/独立路径8组合；两笔逐次对照Document完整图层剪贴字节、主副载色revision/中心颜色、单历史与undo/redo。起笔后修改目录、第二笔销毁library令牌仍保持准确捕获。
- 新手动接口用例验证80字节及字段偏移、能力位、相对固定宽度的临时20/24px主副尺寸与两色、独立6px副笔及前景复用；活动Busy清零完整info、取消不采用、旧reload拒绝、普通载色保留副色、关闭策略持久但不可加载、无效半径/背景/空指针/票据、序列输出清零、clean及无效句柄输出清零。初次测试将销毁后的空句柄误写为INVALID_ARGUMENT，按既有注册表契约更正断言为INVALID_HANDLE；实现行为未改。
- 新包用例验证同一PNG用于主笔尖/第二笔尖/纹理，读容量探测和无效输出不安装图片、完整读取安装且JSON准确、错误保存保留原文件、准确旧图片票据退休后重建仍保留state19策略与三资源身份。完整ABR来源字节保留由前一IO阶段验收证明，本轮未重复其语料测试。
- `paint-core --lib wet_dual_` 10项通过，覆盖实际像素、独立网格预算、起收笔重放和失败回滚，确认共享尺寸计算保持原执行结果。
- `paint-ffi --lib wet_dual_` 7项通过：旧三类入口拒绝保护1项、原Engine双载色事务6项（包括跨会话Busy/目标失败/取消/New/stop/预算失败/单载体保留副色）。本轮未复制Engine算法。
- paint-core/paint-ffi全目标Clippy `-D warnings`通过；生成头、Windows Release及生成头字节一致性通过。
- 4项C/C++ static/shared ABI通过，验证80字节/字段偏移及5个新导出的真实链接调用；旧40字节info与32字节load布局保持。
- Qt6.8.3 windows、software Quick、环境倍率1：`wetPolicyPersistsSharesAcrossDocumentsAndImportsFromVbr`、`wetSmudgeUsesOwnToolStrengthAndFingerPolicyWithUndo`通过，含初始化清理4 passed/0 failed。仅证明旧界面兼容；Qt仍用旧入口并拒绝湿混双色组合。此前湿混设置页键盘输入偶发失败未定位，本轮未修改该输入路径或宣称修复。

本机日志：`artifacts/brush-wet-dual-abi-{check,public,core,actor,clippy,header,release,smoke}.log`及`artifacts/brush-wet-dual-abi-qt.txt`，不入库。未运行无关全量或跨平台验收。

后续：Qt完整state19镜像/关闭值/重置基准、准备及库包入口、双角色载色显示与装载、白色正常模式真实预览和设置组合。湿混双色涂抹/橡皮、非分隔、高级ABR/16位及VBR分组等完整系统目标继续后续。


## <a id="brush-wet-dual-document-validation"></a>湿混双色 Document 验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-wet-dual-document-design.md)。

新增 Rust `begin_configured_dual_wet_brush_stroke` / `end_wet_ink_stroke`，实际执行并返回完整 WetInk。旧单载体结束入口对双色明确拒绝且保留笔触，旧普通预设编译仍拒绝该组合；只有明确的 Document 入口使用内部成对编译。当前 Engine、IO/ABI/Qt组合尚未接通，不会因仅修改内核而让旧调用者丢失第二载色。

真实主、第二印章分别拾色/写入/提交载色；配对先主后第二，独立流沿既有调度。两张几何场与两张RGBA场分别分页，湿混颜色饱和后继续更新；软裁切使用几何比例，前后/27模式复用干双色的同一最终合成函数。整笔opacity/选区/纸纹一次应用，before及原历史路径保持。主动态只影响沉积，不改两套原始载色。尺寸沿既有相对/固定边宽映射并限制在合法1–512 nominal域。

起收笔标量检查点包含双载体，新增RGBA场使用首次写入瓦片日志，恢复四场及图层；不克隆整张增长场。工作预检加入两角色采样及额外场成本，取消、分页、图层预算或历史暂存失败整笔回滚。

验证结果：

- 10项新Rust用例分别通过（`wet_dual`主日志6项、几何补充1项、extra最终日志2项、预算1项）。常量载色的27模式×两路径×前后×溢出共216组实际图像与干笔对照（RGBA误差<2e-6）。真实低整笔opacity反复回笔上限、前后颜色、外部保留两色、单历史与undo/redo均通过。
- 图片主/第二笔尖、软边/低流量、两路径、选区/蒙版/偏移和透明锁共8组分页起收笔，完整最终像素及两载体采样/revision与已知终点的一次执行参考精确相等；撤销恢复原图、重做恢复实际图像。
- 主墨透明时第二半透明墨仍在主几何范围内显示；溢出开关控制外侧，证明未以主颜色alpha替代几何。几何覆盖饱和后回笔继续混色；0写入仍真实拾色；所有图层取样及蒙版不允许合成取样的规则保持。无拾色配置中，颜色动态产生不同像素而两原始载体一致，含相对固定边宽配置。
- 取消、瓦片暂存失败、图层预算失败及独立历史暂存失败均恢复原像素和历史深度，外部两载体不变，无半笔提交；历史失败使用合法最小预算及六瓦片非均匀底图实际触发存储失败。预算按两载体实际网格分别计算，新增4阶到64阶第二载体成本差的精确断言；修正后预算/暂存回滚用例再验证通过，未按小主载体乘二低估大第二载体。
- 既有 `brush_wet_document` 12、`brush_wet_pair` 5、`brush_wet_color` 5、`brush_wet_smudge` 6项通过；旧起收笔10项及干双色精确变化像素对照完整瓦片的648组矩阵（1函数）通过，共39项旧函数回归。
- paint-core全目标Clippy（-D warnings）通过；Windows Release/生成头一致性及四项C/C++ static/shared ABI通过。Qt6.8.3 windows / software Quick / 环境倍率1：原有双色控件/像素/交换和湿混涂抹强度/手指/历史两项通过（初始化清理共4 passed、0 failed）。未创建尚未开放的组合Qt假测试。

日志为 `artifacts/brush-wet-dual-document-{tests,geometry,extra,history,budget,rollback,regression,taper,dry,clippy,release,abi}.log`、`artifacts/brush-wet-dual-document-qt.txt`，本机产物不入库。测试修复仅涉及非法测试底图/预算，未放宽运行时校验；无关全量和跨平台未重跑。无ABI或文件格式变化。

确认程序未运行后，开发版exe与DLL已同步最终构建。下一阶段：Engine整对载色归还/成功采用、明确保存版本/能力与原生完整准备及Qt组合；当前UI仍拒绝湿混双色。湿混橡皮/双色涂抹、非分隔双笔刷、高级ABR/16位、VBR分组等仍属后续，不能宣布完整笔刷系统完成。


## <a id="brush-wet-dual-engine-validation"></a>湿混双色 Engine 归还验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-wet-dual-engine-design.md)。

真实 Session actor 的 typed Begin 在有效湿混双色时借用完整 WetInk，调用明确 Document 入口；End 在 Document 像素/历史成功返回后整对 commit_ink。单载体 End 继续通过旧主载体 commit 保留未操作的第二载色。失败路径、跨文档独占租约和工具状态不进入历史的边界保持。不增加ABI/格式或公开准备入口，旧IO/Qt仍拒绝组合。

验证：

- 6项新 `wet_dual_actor` 测试通过。两路径×起收笔开关×主颜色动态共8组真实串行队列，每组两笔，与直接 Document 的完整线性像素图层剪贴字节相等；主/第二载体settings/edge/revision及全部格点中心采样相等。修改起笔方副本不影响在途捕获，两个undo/redo恢复像素且不回退工具载色。
- 显式Cancel、Cancel(true)过载取消路径、无效超预算输入、New、NewWhite和stop分别不采用两角色；跨文档Busy、重复Begin不偷租约/不改选择，错误目标释放新租约，成功后另一个文档继续使用完整载色并对照Document像素。实际图层瓦片预算失败恢复原图/历史/两角色；actor panic后stop释放工具且不采用。这里验证actor的Cancel(true)路径，未冒称新测试实际塞满输入队列。
- 无像素拾色成功仍整对采用且不新增历史；切回普通单载体湿混后，副载体revision及全部采样保持。
- 4项既有 `wet_actor` 及1项 `wet_smudge_actor` 通过；6项 `async_session public_` C ABI旧湿混/起收笔准备、两笔像素/历史、载色/Busy、销毁令牌保留捕获及包资源回归通过。共17项Rust函数验证通过。
- paint-ffi全目标Clippy（-D warnings）、Windows Release及既有生成头一致性、四项C/C++ static/shared ABI通过。
- Qt6.8.3 windows / software Quick / 环境倍率1：湿混涂抹独立强度/手指/历史用例通过；手动载色及预览参数页用例首次在键盘输入湿度15后未提交到.15而失败，单项复核通过（3 passed含初始化清理）。本轮未修改该输入链路，偶发失败根因未定位，不声称整组首次全绿或已修复；保留两次日志，后续若再次出现需进一步定位。没有测试尚未开放的组合UI。

日志：`artifacts/brush-wet-dual-engine-{tests,legacy,smudge,public,clippy,release,abi}.log`、`artifacts/brush-wet-dual-engine-qt.txt`（首轮）、`artifacts/brush-wet-dual-engine-qt-input-recheck.txt`（单项复核），本机产物不入库。未跑无关全量或跨平台验收。

确认程序未运行后开发版已同步最终构建。下一阶段为完整保存版本/能力、原生准备和Qt组合入口，不再把Engine双载色归还作为缺失项；公开C ABI仍没有新组合准备能力。湿混橡皮/双色涂抹、非分隔双笔刷、完整ABR/16位、VBR分组等继续后续，整个笔刷系统仍未完成。


## <a id="brush-wet-dual-io-validation"></a>湿混双色保存交换验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-wet-dual-io-design.md)。实现代码已保存在检查点 `47b27ef`，本验收按当前工作树和实际日志确认，不改写该提交。

WetSettings 的显式独立双载色策略保存在 `wetMix.dualColor:"independent-carriers-v1"`。包括关闭值在内要求 state19、VBR1.23、behavior16 和 wet-dual-color 能力；缺省保持旧湿混语义及旧序列化字节，null/未知模型/错误类型明确拒绝。实际墨水仍属工具状态。Rust目录/包能够编译并执行标记配置，旧Legacy/Wet/Taper原生准备及包入口暂拒该策略，防止旧Qt丢值；没有扩展本轮C ABI或开放组合UI。

最小验证通过：

- `brush_wet_dual_exchange` 6项通过：启用/关闭×配对/独立两路径，state19及VBR1.23往返的真实两笔完整像素及两载体全部格点采样相等，undo/redo保持；标记、旧版本夹带、behavior/能力/配置profile和降级严格拒绝。默认策略恢复后旧状态字节一致，混包选择最高minor23、独立旧预设仍为minor0，持有的旧目录修订不受编辑影响。
- 同源PNG供主/第二笔尖和纹理使用，并与起收笔、原ABR来源组合；新资源目录重建后的实际两笔像素、双载色一致，原包/记录字节不改，取消保存保留原文件。仅新增关闭策略标记也不能写入旧ABR转换基线。合法/关闭/非法公开实例均实际经Rust编译执行或明确拒绝。
- `old_native_entries_reject_wet_dual_policy_including_closed_without_publication_or_resource_install` 通过：开启/关闭策略在三种旧准备支持级别均Unsupported且当前目录不变；三种库包入口的探测和完整缓冲均Unsupported、required清零，不安装PNG；写入及旧独立包写入不覆盖已有文件。
- 既有起收笔交换6项、湿混交换4项和公开C ABI `async_session public_` 6项通过，共16项旧Rust函数回归。保留旧格式及来源行为，不冒称新公开C ABI已支持组合。
- 新完整Schema `core/crates/paint-io/tests/fixtures/schema-history/dual/vbr-wet-dual-v1.23.schema.json` 及3个实例已加入；Draft202012检查、7个新旧实例及6个标记/能力变异结果符合预期。Schema保留先前图片/动态/来源/起收笔子集；严格数值和曲线语义仍按各既有运行时规则校验。
- 三相关crate全目标Clippy（-D warnings）通过。Windows Release、生成头一致性、四项C/C++ static/shared ABI通过。
- Qt6.8.3 windows / software Quick / 环境倍率1：原湿混跨文档偏好保存/VBR导入及湿混涂抹强度/手指/历史两项通过（初始化清理共4 passed，0 failed）。本阶段未重复不相关参数页键盘输入用例，前一阶段记录的偶发输入提交问题仍未定位，不将本轮结果当作该问题已修复。

日志：`artifacts/brush-wet-dual-io-{tests,guard,legacy,public,schema,clippy,release,abi}.log`、`artifacts/brush-wet-dual-io-qt.txt`。本机产物不入库；未运行无关全量或跨平台验收。

确认程序未运行后开发版已同步最终构建。下一阶段增加完整原生准备/包能力与双角色手动装载/状态接口，再接Qt镜像、重置基准和组合控制。湿混橡皮/双色涂抹、非分隔双笔刷、高级ABR/16位、VBR分组与整体验收仍待后续，完整笔刷系统未完成。


## <a id="brush-wet-dual-ui-validation"></a>湿混双色 Qt 组合入口验收

2026-10-16，Windows/Qt6.8.3。对应[设计](../../brush/wet/brush-wet-dual-ui-design.md)。依赖ABI1.52，不增加ABI或格式版本。

Qt完整镜像state19及关闭策略；两种启用顺序自动原子加入独立载色标记，关闭后保留。复制、resetState、原生规范化采用、重启、behavior16/capability和VBR1.23读写全部走新明确入口。旧未标记活动组合/降级/未知模型仍拒绝，不丢字段。手动操作捕获准确预设、尺寸和前景/背景，两角色状态检查与原子reload在后台执行；预览使用独立工具，不消耗实际载色。设置页说明两角色共享湿混比例，按钮在双色活动时显示“载入双颜色”，保留通用控件与1秒提示。

最小Windows验证：

- 新模型用例 `wetDualModelPreservesClosedPolicyBaselineAndStrictState19` 通过：双向启用、关闭值保留、保存副本/独立重置基准、恢复/导入及标记类型/降级/未标记活动组合/错误behavior拒绝，失败保持当前目录。
- 新真实QML用例 `wetDualControlsLoadBothCapturedColorsPreviewAndHistory` 在环境倍率1和2通过（环境缩放，不宣称真实硬件DPR2）。真实点击启用/载色/clean，载色请求后立刻改两色仍绘出已捕获红色主笔和蓝色溢出区域；预览所有可见像素白色、alpha保留、换色不重新请求、画布历史不受预览影响；在途修改第二尺寸保持原捕获，第二笔保留两色，undo/redo完整帧一致，clean后无新增笔画。QML无警告。
- 新交换用例 `wetDualImageVbrFreshStoreAndReopenMatchCapturedPixels` 最终通过：主图片/第二图片/纹理共用资源，真实VBR导出到全新目录导入；起笔后改两色和关闭湿混仍保持捕获，整个连续轨迹的完整RGBA帧与导入后/重开后绘画一致。关闭非默认值也经实际VBR文件导入保持，导入基准重置/偏好保存重开保持；按核心f32实际语义比较传输数值，不把Qt初始f64小数与原生规范化结果逐位混淆。
- 旧6项相关Qt用例通过：wetModelPreservesClosedPolicyResetBaselineAndExchange（更新旧组合拒绝断言为显式策略）、wetSettingsPageManualInkAndPreviewStaySeparateFromCanvas、wetPolicyPersistsSharesAcrossDocumentsAndImportsFromVbr、wetSmudgeUsesOwnToolStrengthAndFingerPolicyWithUndo、allAutomaticBrushPreviewsStayWhiteWithExactAlphaAndColorIndependentCache、taperControlsCaptureWhitePreviewPixelsVbrAndReopen。
- Release和cbindgen生成头一致性通过，C/C++ static/shared四项ABI通过。仅Qt层改动，未重复原生核心全量套件或跨平台验收。

首轮记录及限制不能省略：第一轮新图片交换用例失败（其余8项通过），单次64px密集图片双色湿混超过核心8M估算输入预算，诊断明确resource limit并整笔回滚。未提高预算或修改绘画算法；最终用例以连续8px输入覆盖相同完整轨迹。该结果不证明大跨度输入已支持，**有序分块调度仍待实现**。随后测试发现原生f32规范化与Qt草稿f64小数的比较差异，修正测试参考到实际核心精度后，真实文件/完整像素/重开验证通过。初始失败和诊断日志保留，不能将结果描述为首次全绿。

此前湿混参数输入首次偶发失败本轮旧用例通过，仍未定位根因，不宣称修复。双色湿混目前仅用于画笔；双色涂抹/橡皮继续明确拒绝。

本机日志：`artifacts/brush-wet-dual-ui-release.log`、`...-qt.txt`（首轮）、`...-image-diagnostic.txt`、`...-image-trace.txt`、`...-image-final.txt`、`...-qt-scale2.txt`、`...-abi.log`，及对应构建日志。均不入库。完整系统剩余范围见[剩余功能](../../planning/brush-system-remaining.md)，用户要求本阶段完成后等待下一次指示。


## <a id="brush-wet-field-performance-validation"></a>湿混双色贡献场性能验收

2026-10-17，Windows。对应[设计](../../brush/wet/brush-wet-field-performance-design.md)。主、第二角色均改为瓦片内一次覆盖计算，分别更新原几何/RGBA场和起收笔日记，再按变化像素并集重算。保留四独立场、原浮点积累公式和私有写入/COW；几何饱和仍混色，零覆盖只跳过无效颜色采样，不跳过载色准备、消耗或提交。无ABI/state/VBR变化，没有放宽工作预算。

### 固定输入Release测量

`cargo run --manifest-path core/Cargo.toml -p paint-core --example brush_wet_field_performance --release --locked`。192×128白底；主/副1%直径间距（主spacing内部为半径单位0.02）；40%整笔opacity、60%流量、真实湿度/拾色/混合/沉积/消耗；程序或含透明洞的8×8图片笔尖；8个原始8px输入包含弯曲，走Document分页。每组5次中位数，含Begin、绘画、End及单历史，不含初始化和摘要/Qt视口。前后相同基准源，全部最终像素与双载色65×65采样的浮点位摘要逐项一致，摘要不能代替下面逐像素/逐场回归。

| 直径 | 笔尖 | 副流 | 优化前ms | 优化后ms | 耗时减少 |
|---:|---|---|---:|---:|---:|
| 32 | 程序 | 配对 | 149.656 | 141.236 | 5.6% |
| 32 | 程序 | 独立 | 143.176 | 120.956 | 15.5% |
| 32 | 图片 | 配对 | 147.696 | 111.554 | 24.5% |
| 32 | 图片 | 独立 | 131.240 | 103.883 | 20.8% |
| 96 | 程序 | 配对 | 271.890 | 260.632 | 4.1% |
| 96 | 程序 | 独立 | 274.633 | 243.861 | 11.2% |
| 96 | 图片 | 配对 | 286.937 | 202.222 | 29.5% |
| 96 | 图片 | 独立 | 274.563 | 195.386 | 28.8% |

系统负载影响结果，4.1%的小幅差异可能含测量噪声。没有认证实体笔延迟或所有大笔刷倍率，二维拾色/合成/分页仍有开销，超大单印章和总输入限制保持。

2026-10-18 Windows用户实机复核：湿混性能暂且通过用户验收。该结论代表当前Windows实机体验，不代表所有笔刷组合、硬件/跨平台或Qt呈现延迟已认证；剩余专项性能缩小为非完全覆盖图片笔尖和实体输入。

### 对应回归

- 新3项通过。162组（27模式×2路径×3目标）使用测试专用原两遍color_field作为参考，逐输入比较完整四场、实际像素和每个载体格点的浮点位；包含图片洞/纹理、低流量、前后/溢出配置、蒙版、椭圆AA选区、偏移及透明锁。最终像素、真实历史、undo/redo保持；无像素变化的模式不制造历史。
- 起收笔在驻留1瓦片与正常驻留下对照原两遍，输入分页、活动尾恢复和取消均保持；另经64px原始输入与分页End完成后比较像素/双载色及undo/redo。
- 直接计数用例验证256个位置仅计算256次覆盖、128个非零位置采样128次，而旧两遍为512/256；持有旧瓦片及读取像素的快照时，后续更新采用COW，快照保持，结果与旧路径一致。没有用几何饱和跳过颜色更新。
- `paint-core --lib wet_` 18项通过（含上述3项，随后扩充的分页End部分再运行新3项通过），覆盖旧饱和继续混色、颜色动态、图片/起收笔、透明搬运、瓦片与历史写入失败整笔回滚、预算及零写入拾色等；筛选有交叉，不能再相加为互不重复测试。
- 新分页Actor既有6项、公开API既有9项通过，包括真实线程、64px三图片角色、准确准备修订及双载色/历史/交换。
- paint-core全目标Clippy `-D warnings`通过。
- Windows最终Release、生成头构建检查、4项C/C++ static/shared ABI通过。Qt现有两项湿混组合通过（含init/cleanup为4 passed）：64px单原始输入、三图片用途/新目录VBR交换重开、两色装载捕获与白色预览及历史；没有运行整体硬件验收或无关Qt全套。

首轮编译将新增方法留为子模块私有，修为父模块可用。新对照测试最初假定所有模式都会新增历史；白底上一些模式无像素修改，原算法也不生成历史，断言改为按实际像素变化并与旧路径历史对照，未修改生产历史规则。一次验证命令误写不存在的public_api测试目标，明确失败后改用实际async_session目标，9项通过。未隐藏失败或用缩短输入替代复现。

原始日志为本机`artifacts/brush-wet-field-{before,after,tests,new-tests,core,actor,public,clippy,release}.log`。整体Windows硬件手感由用户自行验收，跨平台后置。其他未完成范围保持[剩余清单](../../planning/brush-system-remaining.md)。


## <a id="brush-wet-io-validation"></a>湿混状态与VBR交换验收

2026-10-15，Windows/MSVC/Rust与Qt6.8.3 Release。state17、VBR1.15、drawverse.brush/behavior14和wet-mix能力已实现于Rust IO；ABI仍1.49，旧Qt尚无湿混字段/绘画入口。对应设计见brush-wet-io-design.md。未运行完整tools/check.py。

- brush_wet_exchange四项通过，日志artifacts/brush-wet-io-test.log。开关×自动清洗×自动装载八组合，带PCHIP大小/不透明度压感与颜色动态；三种定义（原始/state恢复/VBR恢复）在真实分页文档上各执行两笔，跨笔复用返回载体，像素与载体采样精确一致，真实两次undo/redo保持。
- 图片/纹理共享源、灰度双路径、相对固定宽度、关闭双色配置、time-grid平滑与散布组合，state/VBR实际时间输入两笔及返回载体精确一致；原始ABR字节和sourceResource保持。converter v1基线不改写成湿混，当前修改与原记录分离。
- 六比例在转f32前拒绝正负越界，完整字段/缺失/null/未知/错误布尔/模型、profile/behavior/能力、state16与manifest1.14降级拒绝。取消读写返回错误，旧procedural-only容器拒绝湿混，失效包及未支持有效双色湿混组合保存失败不覆盖原文件。合法/非法公开示例由Rust解析，两个合法示例执行真实绘画；最终示例回归见brush-wet-io-fixtures.log。
- brush_wet_settings两项通过：state17保留关闭非默认参数，默认省略与旧状态规范字节往返保持；旧版本/null/舍入前越界拒绝；ABR来源单项/批次基线继续拒绝非默认湿混。日志brush-wet-io-test.log。
- old_native_entries_reject_wet_without_publishing_or_writing通过，启用/关闭非默认state准备返回Unsupported且库不变，公开库包读写/旧无库写入准确拒绝，required为0，已有文件字节不变。拒绝在资源导入前执行。日志brush-wet-io-native.log；这不是已支持原生湿混入口。
- 相关旧brush_smoothing_exchange三项、brush_dual_color_exchange三项、vbr四项、vbr_image四项、vbr_source八项通过，日志brush-wet-io-regression.log。本阶段去重29项相关Rust用例通过。
- 新Schema core/crates/paint-io/tests/fixtures/schema-history/wet/vbr-wet-v1.15.schema.json：沿用完整1.14子集，新增严格11字段wetMix、行为14/能力对应、最高17能力及有效双色湿混拒绝。公开合法、关闭双色合法、非法越界示例位于contracts/brush/wet/fixtures。使用临时工具目录中的jsonschema4.23.0 Draft202012Validator完成Schema自检、两个合法样例与36非法变体验证，日志brush-wet-io-schema.log。可用同版本python -m jsonschema -i contracts/brush/wet/fixtures/vbr-wet-valid.json core/crates/paint-io/tests/fixtures/schema-history/wet/vbr-wet-v1.15.schema.json复核合法示例；非法ratio示例必须失败。工具依赖未加入产品。
- workspace/all-targets cargo check、paint-io/paint-ffi全目标clippy -D warnings、Release构建及构建内生成头--check、静态/共享C/C++四项ABI smoke均通过，日志brush-wet-io-{check,clippy,build,abi}.log。既有Qt颜色设置/捕获/实际预览/VBR/保存重开/像素及历史用例通过，日志brush-wet-io-qt.txt；未宣称Qt湿混可用。Qt部署工具仍提示SDK缺translations/catalogs.json（--no-translations构建成功）。

默认WetSettings不增加对象或提高格式版本；关闭非默认保留。实际前景/背景色、载体网格/路径和工具载色不进入预设或VBR。state17与bundle解析/编译完整对象，执行使用既有Rust配置湿混入口。

后续：完整原生准备/执行桥与Qt分类参数、实际有色底预览、持久resetState基准及工具载体寿命/手动清洗装载；接入后再解除本阶段原生临时拒绝。双色湿混、收尖、非分隔绘制、高级ABR和完整设备/跨平台/性能验收仍未完成，不视为整个湿混或笔刷系统完成。


## <a id="brush-wet-owner-validation"></a>湿混共享工具载色与原生会话验收

2026-10-15，Windows/MSVC/Rust及Qt6.8.3 Release。本阶段实现Rust共享WetTool/独占WetLease及原生Engine湿混起笔/结束；不新增C ABI，ABI1.49的湿混准备/库包临时拒绝继续有效。未运行完整tools/check.py。

- brush_wet_tool三项通过：共享克隆/跨线程独占，busy期间清洗/重载/快照/再租用拒绝；租约drop保留旧载色，consume commit才采用；旧快照保持不可变，非法尺寸重载原子失败、手动清洗。真实Document取消/提交及undo/redo隔离工具状态，错误段回滚；持有线程panic释放租约，独立工具互不占用。与brush_wet_settings七项及brush_wet_color五项共15项核心用例通过，日志artifacts/brush-wet-owner-core.log。
- 原生wet_actor四项通过，日志brush-wet-owner-native.log：真实异步两笔、颜色动态与载色/混合参数捕获，实际图层剪贴序列化像素和三个网格采样与直接Rust参考一致，单笔历史及两步undo/redo不修改工具；取消和有效大段预算失败恢复图层/旧载色，New及stop释放在途占用，取消超载分支保持；共享工具的两个会话报告Busy，重复Begin不释放原笔触，其他文档冲突不会改变原活动图层；0opacity真实拾色仍提交载体但不产生像素历史。
- 原生旧湿混准备/包拒绝一项和既有actor_tests三项通过，日志brush-wet-owner-{gate,actor}.log。液化预览/控制屏障、吸色坐标与panic会话可释放保持。去重共23项相关Rust用例。
- paint-core/paint-ffi全目标clippy -D warnings、Release构建及生成头--check、四项C/C++静态/共享ABI smoke通过，日志brush-wet-owner-{clippy,build,abi}.log。既有Qt实际颜色设置/捕获/预览/VBR/保存重开/像素历史回归通过，日志brush-wet-owner-qt.txt。不是Qt湿混交互验证。构建部署工具仍提示SDK缺translations/catalogs.json（--no-translations构建成功）。

工具锁只保护载体快照/占用及有界手动动作，不持锁执行Document或等待工作线程。lease不可克隆，checked序号不回绕；结束历史成功后执行无额外可失败工作的consume提交。文档undo/redo不回退工具载色，失败/取消/关闭通过drop释放并保留上一笔采用状态。会话可由with_storage_and_wet_tool注入共享工具，当前生产普通构造为独立工具，跨文档应用级共享尚需C ABI/Qt绑定。

本轮验证了真实预算失败和取消路径，未额外注入原生历史/磁盘写失败或构造真实输入队列溢出；不得把超载Cancel分支回归说成队列压力验收。文件替换的防泄漏清理由同一释放路径实现，尚未单独做文件加载与湿混并发测试。

后续：有界外部工具句柄、准备/资源桥、C ABI控制/状态与跨文档绑定；Qt完整湿混参数/关闭保存/基准/有色预览、手动清洗装载入口；双色湿混、收尖、非分隔、高级ABR与完整设备/跨平台/性能验收仍待完成。不将本阶段视为完整用户湿混工具或整个笔刷系统完成。


## <a id="brush-wet-pair-validation"></a>湿混双载色状态验收

2026-10-16，Windows。对应[设计](../../brush/wet/brush-wet-pair-design.md)。新增 Rust WetInk 的主/可选第二载体、按角色起笔重配置/清洗/自动载色，WetTool 的完整状态快照、独占租约和原子采用，以及双角色手动装载。旧主载体接口仍保留第二载色，清洗同时处理两个现有角色。最多两个64阶载体，不保存到预设或历史。

最小相关验证通过：

- `brush_wet_pair` 新增5项：不同颜色/alpha/尺寸、保留载色时修改load不重乘；两条独立时间表的真实二维拾色/消耗/输出，对照两个原单载体，输出网格和载体采样逐值相等，另一角色完全不推进；非均匀二维结果保持。配置尺寸重采样及路径重置、新第二角色从透明开始、清洗两者；第二配置无效不改变原状态。跨线程共享租约Busy、取消不采用、成功整对采用、旧主接口和清洗、第二手动装载超界失败不发布主变化均通过。
- 既有 `brush_wet_settings` 7项、`brush_wet_tool` 3项、`brush_wet_color` 5项、`brush_wet_smudge` 6项通过；含实际文档笔触、载色所有权、取消、像素历史、组合算子和失败恢复。共26项Rust集成测试通过，未重跑无关全量。
- paint-core 全目标 Clippy（-D warnings）通过；Windows Release 和既有生成头一致性检查通过；C/C++ static/shared 四项 ABI 通过，无ABI/格式版本变化。
- Qt6.8.3 windows / software Quick / 环境倍率1：现有湿混设置页手动清洗/载色与画布隔离、湿混涂抹独立强度/手指策略和撤销两项通过（初始化清理共4 passed、0 failed）。本轮没有添加不存在的双色湿混界面测试。

日志：`artifacts/brush-wet-pair-{core,regression,clippy,release,abi}.log` 与 `artifacts/brush-wet-pair-qt.txt`，本机产物不入库。确认程序已关闭后同步开发版，包含前一轮空图层栈改动。跨平台和真实硬件验收后置。

本阶段是工具双载色事务的真实实现与数值验证，尚未将 WetInk 接入 Document 双贡献场、Engine 完整双载色结束返回、taper 双载色检查点或 IO/ABI/Qt组合入口，现有湿混双色拒绝仍保留。现有载体1–512尺寸域未扩大；后续实际第二相对尺寸/溢出需明确核对。不能据此宣布已能在画布画湿混双色或完整笔刷系统完成。


## <a id="brush-wet-qt-validation"></a>湿混 Qt 参数与真实绘画验收

2026-10-15，Windows/MSVC、Qt6.8.3 Release/软件QtQuick，核心ABI1.50、state17/VBR1.15/behavior14。本阶段仅运行对应Qt与ABI回归，未运行完整tools/check.py，也不以单元测试耗时宣称湿混性能达标。

- wetModelPreservesClosedPolicyResetBaselineAndExchange通过：完整11字段映射、默认关闭和默认旧state2、关闭非默认state17保留；副本独立基准/重置/恢复/导出导入；behavior14及wet-mix能力；未知模型/缺失字段/非布尔/舍入前越界、state16降级原子拒绝；有效湿混与有效双色双向拒绝，关闭组合与灰度覆盖允许。默认比对按原生f32语义归一化，避免默认0.1回传噪声误升级状态。
- wetSettingsPageManualInkAndPreviewStaySeparateFromCanvas通过：实际点击新分类/通用复选框，点击数字文本得到焦点并键入15%；窄面板滚动和手动按钮；载入红色后切前景蓝色，主文档仍画红且alpha约0.5；清洗后空载无拾色的一笔不新增历史，手动重载蓝色后实际蓝色像素及undo/redo逐图保持。8位显示通道使用量化容差，不削弱颜色来源和历史验证。
- 同用例验证真实独立红蓝底样；提高湿度/拾色/混合并开启自动载色后，预览改变且紫色混合像素比基准多20以上。还原策略后的实际画布仍使用原手动红色，证明预览没有清洗/染色主工具；全部预览不增加主文档历史。预览固定正常模式，从清洗后的私有载体开始，按预设自动载色规则试画，不读取主工具的保留颜色。
- wetPolicyPersistsSharesAcrossDocumentsAndImportsFromVbr通过：同一BrushCatalogConnection的独立文档共享载色，关闭载入方后另一文档仍画出保留红色；完整关闭策略/独立resetState基准在持久重开后保持；新库包接口导出及新目录导入VBR恢复全部湿混参数。载体本身不保存进预设/文件，重新启动是空工具。
- 三项新增用例及原dualColorClosedValuesHighestVersionResetAndPreviewTokens、colorDynamicSettingsUseCapturedForegroundBackgroundAndRoundTrip、outlineButtonsPressureCaptureCrossingsExchangeAndHistory共6项Qt功能用例通过，日志artifacts/brush-wet-qt-final.txt（含初始化/清理共8 PASS）。完整新参数页/真实像素/预览用例另在QT_SCALE_FACTOR=2通过，日志brush-wet-qt-dpr2.txt（含初始化/清理共3 PASS）。无QQmlEngine警告。截图brush-wet-qt.png与brush-wet-qt-dpr2.png已人工查看，标题、数值、复选框与纵向按钮均在窄参数列内。
- Release应用/测试构建和构建内生成头--check通过，日志brush-wet-qt-build.log；静态/共享C/C++四项ABI smoke通过，日志brush-wet-qt-abi.log。未修改Rust模块或提高ABI/文件版本。Qt部署工具仍提示SDK缺translations/catalogs.json，--no-translations构建成功。

“画笔设置→湿混与载色”提供六个0..100%比例、启用/所有图层/每笔自动清洗/每笔自动载色，以及清洗/载入前景色按钮。关闭时参数仍可编辑。保持来源与兼容页唯一重置按钮，分类索引末尾追加不挪动旧页。

主工具由共享连接持有、所有主文档会话绑定、最后worker停止时释放；预览专用工具不共享。手动操作捕获ID/准确准备序号/颜色/大小，先等待前序编辑完成，再检查占用和准备，异步结束；处理中禁止本会话起笔，3秒超时报告错误，关闭时取消而不冒充成功。当前Qt改用显式wet准备和库包入口，旧C ABI接口仍保留Unsupported保护。

本轮曾发现并修复窄面板横排按钮撑宽导致输入框被裁剪、预览底样命令缺模式两个问题；不保留临时调试输出。标题分行/复选框换行沿用通用复选框指示器。

仍未完成：湿混+有效双色、湿混Erase/Smudge尚明确拒绝（界面提示先关闭湿混）；收尖、非分隔绘制、高级ABR动态/16位及VBR整体扩展、完整设备/跨平台和性能验收继续后续。本轮未单独进行Qt湿混与图片/纸纹/蒙版复杂组合的端到端交互矩阵，其核心/IO/原生组合证据见前阶段文档；不据此标记完整笔刷系统完成。


## <a id="brush-wet-settings-validation"></a>湿混统一设置与载色策略验收

2026-10-15，Windows/MSVC/Rust及Qt6.8.3 Release。WetSettings进入Rust BrushSettings/BrushDefinition/BrushProgram，尚未接JSON/ABI/Qt设置页；本阶段只验证对应范围，未运行完整tools/check.py。

- 新增brush_wet_settings七项真实内核/文档回归全部通过，日志artifacts/brush-wet-settings-final.log。四种autoClean/autoLoad组合产生预期实际颜色和载色量，起笔捕获颜色；保留载体跨笔移动不消耗、大小改变重采样、load改变不缩放原持有量、下次装载使用新load；首次空载拾色/移动沉积/真实undo/redo，取消和错误输入整笔恢复且调用方载体不变。
- 同组验证二维网格新格点中心与旧网格双线性采样一致，同尺寸不改像素；旧预设修订与关闭参数完整捕获。配置笔触与旧手动载体入口的整条实际像素一致；关闭非默认策略保持普通笔刷像素。取样开关用两层实际拾色证明只写目标，蒙版合成取样及非Paint/有效双色/错误入口明确拒绝，不伪装成功。
- 既有brush_wet_carrier七项、brush_wet_color五项、brush_wet_document十二项通过，日志brush-wet-settings-core.log；brush_program三项、brush_mask五项通过，日志brush-wet-settings-legacy.log。默认笔刷、图片/纹理/动态、压感、灰度双路径、选区/蒙版/锁、分页/平滑和历史保持既有回归。
- IO新增两项通过（brush-wet-settings-io-new.log）：启用与关闭非默认湿混均被旧state及ABR来源单项/批次基线明确拒绝；恢复默认后state字节及旧状态往返保持。既有颜色交换五项通过（brush-wet-settings-io.log），覆盖真实state/VBR参数与像素。
- 原生native_smoothing_preparation_capture_and_package_entry通过（brush-wet-settings-native.log），验证准备捕获/当前设置变更隔离及包入口。去重47项相关Rust用例通过。为保持队列命令尺寸，Operation::Begin使用Box持有完整定义，Move不因预设扩大；无ABI布局/函数变化。
- paint-core/paint-ffi全目标clippy -D warnings、Release构建及构建内生成头--check、四项C/C++静态/共享ABI smoke通过，日志brush-wet-settings-{clippy,build,abi}.log。Qt真实颜色设置/捕获/预览/VBR/保存重开/绘画历史回归通过，日志brush-wet-settings-qt.txt。Qt部署工具提示SDK缺少translations/catalogs.json；构建使用--no-translations并成功，未宣称翻译部署已验收。

载体属于工具状态，文档undo/redo只恢复真实像素。私有重配/清洗/装载在起笔执行，只有成功end返回可采用的下一笔载体；下一笔配置不会倒改当前笔触。

后续仍需完整湿混state/VBR字段、关闭值和resetState基准、资源/来源交换、原生准备桥和Qt设置/真实有色预览、长期工具载体所有权与手动操作入口；有效双色湿混、收尖、非分隔绘制、高级ABR及设备/跨平台/性能验收尚未完成。本阶段不是用户可用的完整湿混工具。

后续更新：旧state对非默认湿混的临时拒绝已由[湿混交换阶段](wet.md#brush-wet-io-validation)解除，state17/VBR1.15完整表达策略；旧原生/Qt入口仍暂拒，防止字段丢失。


## <a id="brush-wet-smudge-validation"></a>二维湿混涂抹验收

2026-10-15。Rust 核心与原生会话复用已有二维载色，Qt 独立涂抹使用同一预设和 prepared 入口，无 ABI/state/VBR 版本变化。默认关闭湿混的旧笔刷与涂抹路径保持。

### 核心与原生

- `cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_wet_smudge --locked`：6 项通过，日志 `artifacts/brush-wet-smudge-core-fix.log`。检查手指开关/前景色、强度×流量×压感只乘一次、保留载色与透明搬运、当前位置拾色后跨瓦片拖出颜色、undo/redo、取消及非法输入回滚、工具取样优先级/只写目标、透明锁/零强度仍拾色、选区外取样、蒙版灰度往返与非法合成取样拒绝。
- `--test brush_wet_document --test brush_wet_settings`：12+7 项通过，日志 `brush-wet-smudge-core-final.log` 中对应两个 suite；该次运行的新涂抹 suite 曾失败，修复后另由上面的专用日志确认通过，不把失败日志作为整条命令通过。图片/纹理/散布/灰度双路径组合扩展为 16 个画笔和 16 个湿混涂抹组合，比较常驻/单瓦片分页与拆分输入的完整真实像素；涂抹组合同时启用颜色动态。原湿混画笔 27 模式等回归通过。
- `cargo test ... -p paint-core --test smudge --test brush_wet_color --locked`：3+5 项通过，日志 `brush-wet-smudge-regression.log`，覆盖旧涂抹和湿混颜色动态原有像素/历史规则。
- `cargo test ... -p paint-ffi --lib wet_ --locked`：8 项通过，日志 `brush-wet-smudge-actor.log`。新增湿混涂抹 actor 真实两笔对照 Document，比较完整复制图层字节、多个二维载色位置、工具采用和精确撤销重做；共用租约的占用/取消/错误/关闭及桥和所有者预算回归通过。最初使用文件名作为 test filter 得到 0 项，已改为实际模块/名称过滤，不作为有效验证。
- `cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-ffi --all-targets --locked -- -D warnings` 通过，日志 `brush-wet-smudge-clippy.log`。

蒙版回归曾发现将显示灰度直接当线性 RGB 会改变均匀灰度，已只对新增湿混涂抹分支进行取样解码，保持旧湿混画笔像素；载色采用与前景色一致的线性空间，写回转换可见灰度为隐藏量。均匀内部以 1e-6 浮点容差验证，边缘保留有界载色采样的插值行为。

### Qt 与构建

Windows/MSVC、Qt6.8.3 Release、软件 QtQuick。`qt_ui_tests.exe wetSmudgeUsesOwnToolStrengthAndFingerPolicyWithUndo smudgeSharedBrushParametersInputAndDelayedHelp wetSettingsPageManualInkAndPreviewStaySeparateFromCanvas` 验证真实 Qt→prepared→原生像素：独立涂抹启用湿混，手指关闭不自动带入前景色，开启后强度 40%×压力 50% 得到约20% alpha；起笔后修改工具参数/颜色不污染在途笔触，历史为涂抹，undo/redo 图像保持。旧 R 快捷键、鼠标/数位笔、工具栏/延迟提示及湿混参数页/独立预览回归覆盖。

结果见 `artifacts/brush-wet-smudge-qt.txt`、`brush-wet-smudge-dpr2.txt`、`brush-wet-smudge-abi.log` 与 `brush-wet-smudge-build.log`：普通缩放下 3 项 Qt 功能用例通过，双倍缩放下新增湿混涂抹像素/历史用例通过；4 项 C/C++ 静态/共享 ABI、Release 构建及生成头检查通过。额外运行旧工具栏用例时，双倍缩放的延迟提示可见性断言失败（普通缩放通过），单独复跑仍失败。诊断显示初次 hovered 为 true，延迟后变为 false；尝试对齐系统指针未解决，已撤去临时诊断和无效测试改动。此项原因仍待查，不将整个双倍缩放 suite 计为通过，也不宣称已证明是产品还是测试事件的问题。没有新增布局或图标，不以该轮测试声称实体数位板和跨平台验证。Qt SDK 缺翻译索引的既有警告由 `--no-translations` 处理。

### 使用与剩余范围

在画笔设置启用湿混后选择 R 涂抹；湿混页六比例和清洗/载色策略生效，工具栏仍控制强度、压感、所有图层和手指绘画。自动前景色载入同时要求自动载色和手指绘画；手动/保留载色不因关闭手指而被隐式清除。提示统一 1 秒，预设预览仍为固定正常画笔湿混示例，不随工具切换。

未运行全量 `tools/check.py`；未完成湿混双色、湿混橡皮/翻笔输入、收尖、非分隔、完整 ABR 高级动态/16 位、VBR 整体扩展，以及总体性能/实体设备/跨平台矩阵。该阶段不是完整笔刷系统完成。

### 原生高 DPI 悬停复查

2026-10-15 追加：已定位测试注入输入与实时桌面的原生鼠标移动交错。临时事件记录 `artifacts/brush-tooltip-event.txt` 中，QtTest 输入 timestamp 约2500，另有系统原生 timestamp 约73855000的移动/进入/离开事件；坐标实际移出了复选框。此前失败记录中，hover 在进入十几毫秒内取消，早于1000ms提示显示。向工具栏添加 HoverHandler 的对照也有失败，已撤去，未以偶然通过作为产品修复。

最终只调整已有测试的计时输入：局部 RAII 过滤器在提示框断言段拦截该窗口的外部 spontaneous MouseMove/Enter/Leave，用非spontaneous QMouseEvent 显式进入/移出控件；仍通过正常 QQuickWindow 事件分发，不直接修改 hovered/visible，不过滤点击、数位笔、绘画或其余测试。退出断言段（包括失败返回）自动移除过滤器，不移动真实桌面指针。严格保留400ms未显示、随后1000ms延迟触发及移出隐藏断言，未降低等待条件。所有产品文件与该阶段提交前一致，无ABI/格式/运行逻辑变化。

构建命令沿用 `.tools/run_pass_checks.py <cmake> --build build/verify-ui --config Release`，日志 `brush-tooltip-isolated-build.log`；生成头检查通过。以 `QT_QPA_PLATFORM=windows;QT_QUICK_BACKEND=software;QT_SCALE_FACTOR=2` 运行 `qt_ui_tests.exe wetSmudgeUsesOwnToolStrengthAndFingerPolicyWithUndo smudgeSharedBrushParametersInputAndDelayedHelp` 连续3次全部通过，日志 `brush-tooltip-isolated-1.txt` 至 `-3.txt`（每次2项功能用例，加初始化/清理共4 PASS）。此机系统缩放还参与最终DPR计算，临时窗口记录为3.3；这里的“2”指环境缩放倍率，不能声称是独立硬件DPR恰好2的验收。

`QT_SCALE_FACTOR=1` 下再运行上述2项及 `wetSettingsPageManualInkAndPreviewStaySeparateFromCanvas`，日志 `brush-tooltip-isolated-dpr1.txt`，3项功能用例全部通过（含初始化/清理5 PASS）。没有保留QML/原生临时日志或无效绕过。该结果消除了上文未隔离测试的失败作为湿混功能阻断，但不宣称已经排除所有真实桌面/实体设备问题。本次没有修改Rust或重新运行全量检查/ABI，使用上阶段相关证据；未将临时调试版的offscreen试验作为通过证据。


## <a id="smudge-validation"></a>涂抹及参数提示验收（2026-10-12）

按用户要求只运行最小定向回归，没有运行 tools/check.py 全量验证。

- 核心：`cargo test --manifest-path core/Cargo.toml -p paint-core --test smudge --test selection --locked`，13/13 通过。三项新回归覆盖真实搬色且不注入前景色、静止无历史、单笔历史 26、撤销/重做/取消、压感强度开关、手指绘画、1% 间隔、合成取样只写活动层、活动层偏移、选区写入限制、透明锁/完全锁及蒙版黑色隐藏和撤销；十项既有选区回归覆盖 AA/羽化/组合和画笔/擦除共享覆盖。
- FFI：`cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session smudge_validation_copy_real_pixels_and_single_history --locked`，1/1 通过。88 字节结构、嵌套偏移 32、空请求/保留位/布尔/NaN/嵌套长度/非法模式/低间隔拒绝及序号清零，调用时复制、实际红色帧、单条涂抹历史与撤销。
- Qt：只运行 `smudgeSharedBrushParametersInputAndDelayedHelp`，Windows 原生窗口 100% 和 200% 缩放各一次通过（各含初始化/清理 3/3）。独立 R 工具、预设复用、参数编辑和复选框点击、1% 间隔保存/恢复、鼠标和带压力数位笔输入、实际蓝色帧/历史/撤销；所有工具参数复选框都校验说明非空且延迟 1000ms，真实移动鼠标验证 400ms 未显示、随后出现、离开隐藏。截图检查参数布局和 1% 间距。
- Rust fmt、核心/FFI all-targets clippy（-D warnings）、Release 构建及 cbindgen 头严格字节检查通过。C/C++ ABI smoke 已编译链接，本轮未执行。

日志：artifacts/smudge-native-1.txt、smudge-native-2.txt、smudge-build.log；截图：artifacts/smudge-ui-1.png、smudge-ui-2.png。生成输出不纳入 Git。

实现保留现有圆形笔尖；高级自定义笔尖尚未实现。涂抹参数在当前 client 生命周期保留，不新增跨启动配置。所有图层取样不支持蒙版目标并明确报错。最大笔尖受现有半径 256 限制，源暂存只占一个 dab patch，段预算计入额外取样；未做全量性能基准或真实硬件验收。
