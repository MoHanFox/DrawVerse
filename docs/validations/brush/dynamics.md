# 笔刷动力学验收汇总

本文合并自原 `docs/validations/brush/dynamics/` 下的 22 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [颜色动态内核验收](#brush-color-dynamics-validation)
- [设备与路径笔尖动态内核验收](#brush-device-dynamics-validation)
- [笔触方向动态验收](#brush-direction-validation)
- [笔触距离动态验收](#brush-distance-validation)
- [动态来源矩阵验收](#brush-dynamics-matrix-validation)
- [笔刷渐隐动态验收](#brush-fade-validation)
- [独立不透明度压感验收](#brush-opacity-pressure-validation)
- [压力动态IO验收](#brush-pressure-io-validation)
- [自动平滑压力曲线验收](#brush-pressure-smooth-validation)
- [压力动态内核验收](#brush-pressure-validation)
- [笔旋转动态验收](#brush-rotation-validation)
- [散布设备控制验收](#brush-scatter-device-validation)
- [散布IO验收](#brush-scatter-io-validation)
- [散布内核验收](#brush-scatter-validation)
- [形状抖动IO验收](#brush-shape-jitter-io-validation)
- [形状抖动内核验收](#brush-shape-jitter-validation)
- [时间平滑IO验收](#brush-smoothing-io-validation)
- [时间平滑内核验收](#brush-smoothing-validation)
- [速度动态验收](#brush-speed-validation)
- [独立笔刷尺寸 / 整笔不透明度验收](#brush-stroke-opacity-validation)
- [切向压力动态验收](#brush-tangent-validation)
- [倾斜幅度动态验收](#brush-tilt-validation)


## <a id="brush-color-dynamics-validation"></a>颜色动态内核验收

2026-10-14。设计见 [颜色动态](../../brush/dynamics/brush-color-dynamics-design.md)。不可变参数、两色与HSV随机通道、整笔/逐实际印章频率、真实颜色写入与分页贡献账本已实施；旧关闭路径保持。背景色为本笔工具字段，核心调用者可指定；ABI仍1.40，旧原生请求暂用白色背景，尚未接用户背景色与界面。状态/VBR明确拒绝非默认新模块，避免丢字段。

实际验证：

- `paint-core --test brush_color_dynamics`：9项通过。真实多色覆盖（不是alpha差异冒充颜色），25%整笔上限；分段一致、精确撤销重做；整笔固定与逐印章、三个HSV通道改变像素、关闭/零配置旧像素；原地不累积、更高压力新增贡献、低压不变浅、取消；图片孔洞及选区擦除/蒙版、手指载色和真实搬运；1瓦片驻留分页恢复、部分前景alpha不突破对应上限、透明锁、预算拒绝重试与参考像素一致。
- `paint-core --lib brush_color_dynamics`：1项通过。参数非法浮点/范围拒绝，1000采样的预乘范围和前景alpha保持，整笔固定序列及下一笔变化，透明前景/背景与两色混合边界。
- 核心相关回归：`brush_opacity` 7、`brush_shape_jitter` 9、`brush_scatter` 7、`brush_mask` 5、`smudge` 3项，全部通过。
- IO：`brush_color_io` 1项通过，启用/关闭的新配置不能被旧state/pressure序列化丢弃且原目录保持；`brush_shape_exchange` 5、`brush_pressure` 6项通过。
- `cargo check --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked`、三包all-targets clippy（`-D warnings`）及相关Rust格式化通过。新增Brush背景字段是Rust内部模型，旧C ABI请求默认白色，无DTO或头文件布局变更。

未跑完整 `tools/check.py`，未做Qt构建、实体设备/跨平台/专项性能。保持前景alpha，透明背景回退前景；HSV在线性RGB执行，未宣称PS感知HSV兼容，后续ABR转换需报告语义差异。保存/VBR/原生工具背景/Qt参数、ABR动态映射仍待接入；纹理/双笔刷/平滑收尖/湿混和完整格式冻结继续后续。本阶段不部署尚无入口的用户功能，不代表完整系统验收。


## <a id="brush-device-dynamics-validation"></a>设备与路径笔尖动态内核验收

2026-10-14。TipDynamics不可变配置与每印章几何已进入真实核心绘画：Fixed/Direction/PenRotation/Tilt角度来源、倾斜圆度及最低比例；程序/图片笔尖共享几何，设备能力缺失使用基础预设，周期旋转走最短路径。方向首印章采用基础角度，后续使用实际线段方向。

通过的最小回归：

- paint-core `brush_device` 7项：真实程序笔尖旋转/倾斜及能力缺失、倾斜最低圆度、方向急转、共线输入拆分精确像素、非方形图片旋转完整角落、非对称图片350→10°跨零方向、擦除/蒙版/手指涂抹与选区共用、在途定义捕获及撤销重做。
- `--lib device_interpolation_tests` 1项：跨360°短路径及能力切换不从缺失通道插值出虚构倾斜/旋转。
- 现有 `brush_mask` 5、`brush_program` 3、`brush_opacity` 7、`brush_pressure` 5项通过；包含默认程序像素兼容、图片孔洞/资源快照/旋转预算、整笔不透明度及压力曲线原有执行。
- paint-io `brush_pressure` 5项通过，新增断言非默认设备几何不能被state/VBR或pressure DTO默默序列化成静态笔尖；既有v5/v6、VBR1.3/1.4继续往返。
- 核心/IO/FFI all-target clippy `-D warnings`通过。

ABI无变化。没有新增Qt控件，没有宣称用户可启用这些控制；保存格式/原生入口/设置/实时光标在后续阶段接入。未跑全量tools/check.py、Qt回归、真实数位板、跨平台或性能基准，不宣称Procreate/PS手感达标。随机、纹理、散布、双笔刷、颜色动态、路径平滑、湿混及ABR动态仍继续后续。


## <a id="brush-direction-validation"></a>笔触方向动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-direction-design.md)。本阶段完成核心方向响应、state29/VBR1.35、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_direction` 3项通过：方向角映射、尺寸曲线真实像素差异、流量/不透明度沉积差异。
- `paint-core --test brush_rotation` 3项、`brush_tilt` 3项及 `brush_distance` 4项通过；第二笔尖拒绝自身方向配置。
- `paint-io --test brush_direction_exchange` 1项通过：`direction-v1`完整保存到state29/VBR1.35/behavior24/`direction-dynamics`，重开读取原曲线；旧state28明确拒绝。
- `paint-io --test brush_state` 5项及 `vbr_image` 12项通过；分组、资源、来源和旧VBR字节保持。
- `cargo fmt --all -- --check`、严格Clippy、schema JSON解析及Windows Release Qt构建通过。
- `directionDynamicsPresetsPreviewAndReopen`通过：state版本29、真实预览、保存和关闭重开恢复完整方向对象。
- `directionDynamicsQmlToggleAndCurve`通过：Qt“传递”页开关、QML `checked`绑定、曲线设置和专用编辑器加载；速度/切向/距离/倾斜/旋转/方向共十四项Qt动态测试一起通过。
- 预览仍固定白色/正常模式；未增加实体设备方向手感、ABR方向来源或完整动态矩阵认证。

证据：`artifacts/dynamics-qt-combined.txt`、`artifacts/direction-qt.txt`及当前Windows构建日志。测试只覆盖当前构建，不据此宣称完整Photoshop等效或完整笔刷系统完成。


## <a id="brush-distance-validation"></a>笔触距离动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-distance-design.md)。本阶段完成核心距离响应、state26/VBR1.32、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_distance` 4项通过：距离尺寸曲线改变笔触起点/终点真实像素，流量与不透明度沉积差异，关闭时像素/历史一致，第二笔尖拒绝自身距离配置。
- `paint-core --test brush_speed` 4项、`brush_tangent` 4项及 `brush_dual` 9项通过；速度、切向压力和双笔尖既有几何/历史保持。
- `paint-io --test brush_distance_exchange` 1项通过：`distance-v1`完整保存到state26/VBR1.32/behavior21/`distance-dynamics`，重开读取原曲线；旧state25明确拒绝。
- `paint-io --test brush_tangent_exchange`、`brush_state` 5项及 `vbr_image` 12项通过；分组、资源、来源和旧VBR字节保持。
- `cargo fmt --all -- --check`、严格Clippy、schema JSON解析及Windows Release Qt构建通过。
- `distanceDynamicsPresetsPreviewAndReopen`通过：state版本26、真实预览、保存和关闭重开恢复完整距离对象。
- `distanceDynamicsQmlToggleAndCurve`通过：Qt“传递”页开关、最大距离、QML `checked`绑定、曲线设置和专用编辑器加载；速度/切向/距离共八项Qt最小测试一起通过。
- 预览仍固定白色/正常模式；未增加实体设备手感、ABR距离来源或完整动态矩阵认证。

证据：`artifacts/dynamics-qt-combined.txt`、`artifacts/distance-qt-model.txt`、`artifacts/distance-qt-qml.txt`及当前Windows构建日志。测试只覆盖当前构建，不据此宣称完整Photoshop等效或完整笔刷系统完成。


## <a id="brush-dynamics-matrix-validation"></a>动态来源矩阵验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-dynamics-matrix-design.md)。本阶段只运行相关最小测试，未执行全量 `tools/check.py` 或跨平台验收。

- `paint-core source_matrix_selects_dynamics_per_target_channel` 1项通过：默认 `All` 对六来源逐通道相乘；显式选择距离/倾斜/旋转后分别取得对应通道因子；`brush_source_matrix` 真实像素用例验证单来源恒等曲线使用归一化输入。
- `paint-io --test brush_source_matrix_exchange` 1项通过：`source-matrix-v1` 写入 state32/VBR1.38/behavior25/`dynamics-source-matrix`，JSON 字段和真实状态重开保持；state31 夹带对象明确拒绝。
- 动态专用包不再误走旧平包：`vbr_image::encode` 和 `vbr::encode` 将 airbrush、六类动态及 sourceMatrix 视为带版本对象；矩阵包实测 manifest minor38，方向/速度交换回归继续通过。
- `cargo check -p paint-core -p paint-io -p paint-ffi --all-targets` 通过；第二笔尖拒绝自身矩阵，主预设因子可分发给配对笔尖。
- Windows Release `cmake --build build/qt --config Release --target qt_ui_tests` 通过，Rust 核心、C ABI 头检查和 Qt 测试程序重新构建。
- `dynamicsSourceMatrixPersistsPreviewAndReopen` 通过：真实预览、state32 保存、关闭重开恢复三个来源选择。
- `dynamicsSourceMatrixQmlDropdowns` 通过：“传递”页三个下拉各7项，`setDynamicsSource` 后绑定索引同步。
- Schema `core/crates/paint-io/tests/fixtures/schema-history/dynamics/vbr-dynamics-matrix-v1.38.schema.json` 已加入并通过 JSON 解析。

证据为当前 Windows 构建和上述测试退出码。未运行全量测试，未宣称实体设备手感、ABR 动态来源映射、跨平台或 GPU 已完成。


## <a id="brush-fade-validation"></a>笔刷渐隐动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-fade-design.md)。只运行相关最小回归，未执行全量 `tools/check.py`。

- `paint-core --test brush_fade` 3项通过：4步尺寸渐隐在真实64×64笔触中缩小末端覆盖，关闭渐隐与参考像素完全一致，第二笔尖拒绝自身渐隐配置。
- `paint-io --test brush_fade_exchange` 2项通过：state34/VBR1.40往返、manifest minor40、旧state33拒绝及schema字段检查。
- `paint-io --test abr_conversion abr_fade_control` 通过：`bVTy=1`、`fStp=4`映射converter10渐隐，尺寸最低比例为0，其他通道保持平坦。
- `brush_source` converter10基线测试通过；converter9携带渐隐明确拒绝。
- Windows Release Qt `fadeDynamicsPresetsPreviewAndReopen`、`fadeDynamicsQmlToggleStepsAndCurve`、`abrFadeHandoffImportsStampStepsIntoState34` 通过：真实预览、步数控件、曲线、state34保存重开和handoff9恢复。
- 严格 Clippy、格式检查、全目标 `cargo check` 通过。

未验证散射/双笔尖的PS步数等价、随机抖动、实体设备手感或多平台。


## <a id="brush-opacity-pressure-validation"></a>独立不透明度压感验收

2026-10-14，ABI1.36 / 状态v6 / VBR1.4 / behavior3 / opacity-pressure。普通绘画、擦除与蒙版使用独立局部压力上限；流量仍控制达到上限的速度。尺寸/流量的旧开关、曲线与默认行为保留。关闭不透明度压感保留编辑曲线与最低比例，全部重置为关闭/默认时可规范化回旧格式。

执行与保存证据：

- paint-core `brush_opacity` 7 项与 `brush_pressure` 5 项通过：同压力往返不突破上限、升压加深/降压不变浅（含原地只改变压力）、流量独立、最低比例、禁用、图片孔洞与选区、蒙版/擦除及取消/撤销重做。沿既有分页覆盖瓦片；没有全画布缓存。
- paint-io `brush_pressure` 4 项通过：v6与VBR1.4往返、有界控制验证、v5与包minor3拒绝新对象、数字enabled/null拒绝、关闭时非默认曲线保留、原v5/VBR1.3仍产生相同压力像素。来源基线仍不执行或伪报未支持参数。
- paint-ffi `pressure_packages_round_trip_through_native_entry` 通过：现有原生package接口读写实际opacity-pressure包并保留开关。
- Qt 4 项通过，记录在本地 `artifacts/brush-opacity-pressure-ui-tests.txt`：真实点击传递分类的不透明度压感开关、保存恢复、VBR往返；原生笔触在50%压力/20%最低比例/40%不透明度得到约24% alpha，并在起笔后关闭开关仍保留捕获配置。旧程序笔尖、独立预设尺寸、旧VBR接口回归通过；无QML警告。
- 核心/IO/FFI all-target clippy `-D warnings`、Release Qt构建/cbindgen检查、C/C++静态/共享4项ABI smoke通过。

公开Schema：`core/crates/paint-io/tests/fixtures/schema-history/dynamics/vbr-opacity-v1.4.schema.json`，JSON可解析；未运行第三方JSON Schema验证器（当前Python未安装jsonschema），实际读写器拒绝边界由Rust测试验证。未跑完整tools/check.py；未做数位板实机验收、跨平台验收或与PS真实输出逐像素核对，不宣称完整PS兼容。

完整笔刷系统仍未完成：随机/倾斜/方向/散布/纹理/双笔刷/颜色等动态、平滑与湿混、ABR动态完整映射、包分组扩展及完整格式冻结继续后续。本阶段不是整体完成声明。


## <a id="brush-pressure-io-validation"></a>压力动态IO验收

2026-10-14：状态v5/pressureDynamics与VBR1.3/pressure-curves、drawverse.brush行为2已实现。序列化不依赖core，PressureParameters私有持有已经核心验证的定义；Serde曲线最多17点，有界读取/顺序端点/有限与范围/最低比例验证；明确字段null拒绝而不是变默认。旧状态1–4/行为1保持默认定义，旧数据不升级；冗余线性节点仍保存编辑结构。源图片与来源行不能回退v5。

相关最小回归：压力IO3项、状态4项、来源状态4项、旧VBR程序4项/图片4项/来源5项、原来源8项通过。压力状态与VBR1.3经真实Document产生相同像素；非法9类数据、数量/行为/能力不一致、旧版/未来版、取消保留目标覆盖；来源/当前不同笔尖和曲线共存保持完整原资源。新的公开Schema明确当前压力参数与converter1原始基线分开，后者不接受压力动态参数，不宣称已映射ABR动态。

原生准备新单项通过，准确v5记录绘制0.3压力响应，坏草稿保留当前和已捕获票据；原生来源/完整交换/暂时压力读写拒绝3项通过。核心/IO/FFI全目标Clippy -D warnings通过。旧图片未来minor测试从3改4，新增合法3后仍检查未来拒绝。Sources曲线组合测试按Clippy改直接初始化；null测试脚本找不到格式化片段后手工补null对象断言，重新执行通过。

无ABI声明/布局变化，没有运行Qt/GUI、C/C++ smoke、硬件或全仓库检查。UI尚不能保存这些曲线，现有package接口临时明确Unsupported曲线1.3包读写，不让旧Qt悄悄丢字段；原生准确准备已有真实核心验证，后续ABI能力及Qt字段/编辑器接入后再解除package边界。完整目标继续推进。


## <a id="brush-pressure-smooth-validation"></a>自动平滑压力曲线验收

2026-10-14，ABI1.45/state13/VBR1.11/behavior10，见brush-pressure-smooth-design.md。尺寸、流量、不透明度及第二笔刷使用同一PCHIP算法；编辑器增加/移动/删除点或改最低比例时显式保存smooth-pchip-v1，旧未编辑曲线仍线性，默认两个点不变。UI采样由PaintCoreClient经纯C ABI读取，实际笔触精确分段求值；非单调节点允许，但局部无过冲。完整关闭配置、预设副本和重置基准沿统一模型保存。

最小证据：
- paint-core brush_pressure 7项通过：旧5项真实写入兼容，新增节点/C1/局部范围/极窄区间/样本预算，以及四角色主尺寸/流量/不透明度/第二尺寸真实像素对参考控制与历史。
- paint-io brush_pressure 7项通过：旧state/VBR不升级及平滑state13/VBR1.11精确恢复与真实像素；state12/旧包minor/错误behavior/capability/未知或null插值拒绝，Schema版本/字段断言。
- paint-ffi native_samples通过：实际核心值、NULL/错位/超长/模型/节点错误与失败清零。
- Qt pressureCurveEditorPersistsAndExchangesNativeCurves在DPR1/2通过：实际编辑器样本、自动模型、关闭保存/导入导出、真实预览及0.25压力的平滑不透明度像素/在途捕获。DPR2另有双笔刷完整状态/真实资源像素/重置基准/涂抹与颜色混合相关8项通过（不含init/cleanup）。
- Release Qt与生成头检查、C/C++静态/动态ABI4项通过，smoke调用新纯采样入口。截图artifacts/pressure-smooth-ui-1.png、-2.png及brush-reset-bottom-1.png、-2.png人工检查；重置位于参数末尾，固定预览上方，窄列限制按钮最小宽度避免压迫参数。

paint-core/paint-io/paint-ffi全targets Clippy（-D warnings）通过。

只验证本阶段相关范围，不宣称全仓tools/check.py完整通过。湿混、路径平滑IO/Qt、双色自动描边和高级ABR仍待后续。


## <a id="brush-pressure-validation"></a>压力动态内核验收

2026-10-14：不可变PressureCurve/PressureControl/BrushDynamics与预编译分段执行已接BrushSettings/Definition/Program；所有印章写入共享size/flow响应。默认线性/最低0直接返回原压力，无新增逐像素动态分支。控制点2–17、有界有限值、严格x顺序/0–1端点、非单调y、最低比例0–1；f64系数和有界输出保持窄区间/最小正f32横坐标的响应，不稀疏采样抹掉变化。控件数据尚未接UI。

最小核心验证：新压力5项、原程序笔尖3项、图片5项通过。包含非法曲线/最低值、非单调/相邻f32控制点/最小正f32、独立尺寸流量与最低值、关闭开关、真实图片/选区/擦除/蒙版/撤销像素、涂抹独立强度开关、线性冗余节点与旧像素逐点完全相同、起笔捕获定义在目录修改后不变。

IO原状态4项、来源8项、ABR整包3项通过；新增状态/来源明确拒绝未支持压力配置，包括看起来线性但编辑过节点的配置。语义等价与数据完全默认分开，不能因线性冗余节点无视觉差异就丢失用户编辑结构。FFI目录2项及ABR1项通过；核心/IO/FFI全目标Clippy -D warnings通过。旧DTO编辑只改变基础参数，保留已有动力学定义，无ABI声明/布局变化。

检查时显式BrushDefinition/Settings构造补全默认动力学，老测试只补默认字段，未移除旧像素断言。新测试首次用了Rust不允许的省略整数浮点字面量，修正语法后真实测试通过。一次Clippy命令的Python路径多写一个python目录，修正后Clippy已执行通过；未把未执行命令当作通过。

未运行Qt/GUI、C/C++ smoke、全仓库或硬件性能检查。本阶段无UI新开关/曲线保存声明；旧状态/来源格式遇非默认动力学Unsupported，等待下一阶段的准确状态/ABI及VBR能力/PS分类曲线编辑。未把ABR动态标为已映射，也未实现完整不透明度、稳定/收尖、散布、纹理、颜色/双笔尖及湿混。完整目标继续推进。


## <a id="brush-rotation-validation"></a>笔旋转动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-rotation-design.md)。本阶段完成核心旋转响应、state28/VBR1.34、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_rotation` 3项通过：旋转角/设备能力映射、尺寸曲线真实像素差异、流量/不透明度沉积差异。
- `paint-core --test brush_tilt` 3项、`brush_distance` 4项及双笔尖回归保持；第二笔尖拒绝自身旋转配置。
- `paint-io --test brush_rotation_exchange` 1项通过：`rotation-v1`完整保存到state28/VBR1.34/behavior23/`rotation-dynamics`，重开读取原曲线；旧state27明确拒绝。
- `paint-io --test brush_tilt_exchange`、`brush_distance_exchange`、`brush_state` 5项及 `vbr_image` 12项通过；分组、资源、来源和旧VBR字节保持。
- `cargo fmt --all -- --check`、严格Clippy、schema JSON解析及Windows Release Qt构建通过。
- `rotationDynamicsPresetsPreviewAndReopen`通过：state版本28、真实预览、保存和关闭重开恢复完整旋转对象。
- `rotationDynamicsQmlToggleAndCurve`通过：Qt“传递”页开关、QML `checked`绑定、曲线设置和专用编辑器加载；速度/切向/距离/倾斜/旋转共十二项Qt动态测试一起通过。
- 预览仍固定白色/正常模式；未增加实体设备旋转手感、ABR旋转来源或完整动态矩阵认证。

证据：`artifacts/dynamics-qt-combined.txt`、`artifacts/rotation-qt.txt`及当前Windows构建日志。测试只覆盖当前构建，不据此宣称完整Photoshop等效或完整笔刷系统完成。


## <a id="brush-scatter-device-validation"></a>散布设备控制验收

2026-10-18，Windows/MSVC/Qt 6.8.3 Release。对应[设计](../../brush/dynamics/brush-scatter-device-design.md)。只运行相关最小回归，未执行完整 `tools/check.py` 或跨平台/硬件验收。

- `paint-core --lib brush_scatter` 5项通过：默认关闭控制；压力控制幅度和数量；渐隐到最低比例并夹限；倾斜/方向/旋转通道；非法最低比例、渐隐步数和关闭控制拒绝。
- `paint-core --test brush_scatter` 8项通过：原有固定种子、数量抖动、图片/选区/擦除/蒙版/涂抹和历史回归保持；默认控制与原像素一致；压力控制真实改变同一笔触的印章数量。
- `paint-core --test brush_dual secondary_scatter_pressure_control_changes_real_stamp_count` 通过：第二笔尖压力控制真实改变同一点的主/第二印章数量。
- `paint-io --lib brush_scatter` 3项通过：旧 JSON 不带控制字段、控制字段往返和非法控制 JSON 拒绝。
- `paint-io --test brush_scatter_io` 7项通过：state35/VBR1.42 保留主/第二笔尖控制与真实两笔像素；旧 state/VBR 版本拒绝；既有 seed/数量边界和 VBR1.42 控制 Schema 保持。
- `paint-io --test abr_conversion` 34项通过：ABR `bVTy=1/2/3/6/8`、`Mnm`/`fStp` 主/第二映射、未知控制报告、旧默认报告和既有双笔刷/形状/颜色/纹理回归。
- Windows Qt `scatterSettingsPersistExchangePreviewAndCapturedPixels`、`abrScatterClosedAndActiveImportResetPersistAndExchangeRealPixels`、`scatterDeviceControlsPersistAndExportNativeContract` 通过；总计 5 passed（含初始化/清理），覆盖主/第二控制状态35、行为27/`scatter-controls`、ABR handoff11、VBR 状态往返和真实像素路径。
- Windows Release Qt 构建、Rust workspace all-target check、格式检查通过。未验证实体设备的非零倾斜/方向/旋转、跨平台、完整 PS 像素等价或 GPU。

明确未完成：Hue/Saturation/Color/Luminosity、ABR 随机抖动、16 位笔尖和完整 PS 对照；这些不能被本阶段结果替代。


## <a id="brush-scatter-io-validation"></a>散布IO验收

2026-10-14。state8 / VBR1.6 / behavior5 / scatter-stamps 已接Rust IO；ABI仍1.38，Qt入口未接。设计见 [散布保存](../../brush/dynamics/brush-scatter-io-design.md)。

本阶段验证：

- `paint-io --test brush_scatter_io`：4项通过。state8及VBR1.6还原散布、压力与方向/倾斜配置，带不同压力的连续两笔全图像素一致；u64最大种子保持、关闭配置保持、旧状态原字节保持。坏类型/范围/null/未知字段/种子与版本能力不匹配拒绝。
- `paint-io --test brush_pressure --test brush_state --test vbr --test vbr_image --test vbr_source`：分别6/4/4/4/6项通过。压力旧对象仍拒绝错误作用域的散布；独立state对象可保存。含图片及原ABR来源的散布包保留来源身份、基线和全部原字节；converter1基线拒绝新动态。
- `paint-ffi --test brush_source`：5项通过。旧包入口拒绝新对象时required为0、caller字节及已有目标保持；既有来源/压力/设备包路径保持。
- `cargo clippy -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings` 通过；本轮相关Rust格式化通过。新Schema字段界限有回归断言，未运行第三方JSON Schema验证器。

未跑完整 `tools/check.py`，未做Qt构建、实体数位板及跨平台验证。本模块仅IO，因此不宣称散布设置界面已可用。下一阶段接原生能力与Qt后解除临时包边界。种子入格式，运行时笔触序号不保存；工程重开不承诺接续旧运行时序列。整个笔刷系统的其他动态、纹理、湿混、完整ABR映射和验收仍见总体计划。


## <a id="brush-scatter-validation"></a>散布内核验收

2026-10-14。不可变散布参数与计数器随机计划已进入统一真实印章路径：单轴法线/双轴偏移、1–16数量、数量抖动、配置seed与每笔/逻辑印章索引；没有按设备事件频率推进随机状态。逻辑路径方向和间距保持，涂抹使用前一实际子印章搬运，默认关闭保持旧像素。

相关最小验证：

- paint-core `brush_scatter` 7项通过：固定种子共线输入拆分逐像素一致、后一笔产生新的覆盖位置、单轴在法线扩散而不向另一轴偏移、数量/流量累积受整笔不透明度限制、数量抖动改变实际沉积且在数量边界内；图片/选区/擦除/蒙版共用，真实红色涂抹搬运及取消恢复；首印章预算拒绝不改像素，超长输入段与非法坐标拒绝保持随机索引/旧状态，重试与无拒绝参考相同，撤销重做精确恢复。
- 原 `brush_device` 8、`brush_mask` 5、`brush_opacity` 7、`brush_pressure` 5、`brush_program` 3、`smudge` 3项核心回归通过。
- paint-io `brush_pressure` 6项通过，新增非默认散布（含关闭但保留参数）不能被旧state或pressure payload默默保存；VBR同样明确拒绝混入未编码散布。既有压力/设备字段保持。
- 核心/IO/FFI all-target clippy -D warnings通过。

工作预算按最大展开数量乘图片旋转/涂抹取样成本，在首点与每输入段预检；不会通过减数量或间距改变通过。瓦片/分页/历史走既有事务，无整画布随机缓冲。运行时笔触序号只在散布起笔成功时推进，不进入工程，撤销不回退序号；这不承诺工程重开后继续相同随机序列。

ABI未改变，没有Qt设置或新保存格式；本阶段不宣称GUI可用。未跑全量tools/check.py、Qt、真实设备、跨平台或性能基准。散布保存/原生Qt和预览继续下一阶段；随机尺寸/角度/颜色、纹理、双笔刷、平滑、湿混、ABR动态与VBR分组等整体范围仍未完成。


## <a id="brush-shape-jitter-io-validation"></a>形状抖动IO验收

2026-10-14。state9/VBR1.7/behavior6/shape-jitter的Rust IO已实现，ABI仍1.39。设计见 [保存交换](../../brush/dynamics/brush-shape-jitter-io-design.md)。独立对象与压力/设备/散布组合，完整十六进制u64种子、关闭值和默认旧状态保持；范围在f64输入层验证后转换，防止略越界数值被f32舍入接受。

本阶段实际检查：

- `paint-io --test brush_shape_exchange`：5项通过。完整四模块组合/state9与VBR1.7还原后的连续两笔逐像素一致，完整seed、关闭后真实像素和参数保持；无散布/无压力的单独形状模块可执行；旧默认状态规范化原字节不变。坏字段/null/种子/类型/范围、略越界与版本/能力不匹配拒绝。Schema的数值边界/seed/冻结来源基线角色有断言；未运行第三方JSON Schema验证器。
- `paint-io --test brush_shape_jitter_io`：1项通过。state9保存启用和关闭配置；错误pressure作用域仍拒绝，VBR旧对象不能隐藏非压力模块。
- IO相关回归：`brush_device_io` 4、`brush_scatter_io` 4、`brush_state` 4、`vbr_source` 6、`vbr_image` 4、`vbr` 4，全部通过。来源图片组合增加形状抖动，真实非空覆盖逐像素还原，当前资源/来源身份与完整原ABR字节保持；converter1基线拒绝新对象，旧资源包仍用最低版本。
- `paint-ffi --test brush_source`：6项通过。当前package入口临时拒绝shapeJitter时required=0且caller字节、现有目标不变；既有压力/设备/散布/来源路径保持。临时检查在import_bundle资源持久化之前。
- `cargo check --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked`、三包all-targets clippy（`-D warnings`）和相关Rust格式化通过。

未跑完整 `tools/check.py`，未做Qt构建、硬件/跨平台/本阶段性能测试。本阶段不部署界面新功能；原生能力和Qt入口下一阶段接入后解除包限制。保存基础seed，不保存运行时accepted随机笔触序号；不承诺重开后接续旧随机序列。ABR动态映射、随机颜色、纹理/双笔刷、平滑收尖、湿混及完整格式冻结仍未完成。


## <a id="brush-shape-jitter-validation"></a>形状抖动内核验收

2026-10-14。设计见 [形状抖动](../../brush/dynamics/brush-shape-jitter-design.md)。不可变参数/独立随机域、accepted笔触与逻辑/子印章序号、压力设备后几何、程序/图片共用覆盖、预算保持名义外界已实施。ABI仍1.39；本阶段没有Qt参数入口，非默认新配置不能通过旧IO保存。

实际检查：

- `cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_shape_jitter --locked`：9项通过。分段一致、不同种子与下一笔新增覆盖、关闭/零抖动的旧像素及散布位置保持；三个通道各自改变真实覆盖、压力/设备组合；随机旋转孔洞图片的中心孔洞与半径外角点、非方形图片完整边界；选区擦除/蒙版透明度限制、精确撤销重做、涂抹真实红色运输和取消；同位置子印章各自产生不同覆盖、预算失败重试与参考序列一致；光标不受随机样本影响。
- `cargo test ... -p paint-core --lib brush_shape_jitter --locked`：2项通过。非法浮点和范围拒绝；1000逻辑印章×16子印章的大小/圆度下限与角度范围、独立通道、子印章及笔触序号变化、零抖动不启用随机机制。
- 核心相关回归：`--test brush_scatter` 7、`--test brush_device` 8、`--test brush_mask` 5、`--test brush_opacity` 7，全部通过。
- IO：`--test brush_shape_jitter_io` 1项通过，启用及关闭的非默认配置均明确拒绝state/pressure旧对象及错误VBR作用域，原目录保持；`--test brush_scatter_io` 4、`--test brush_pressure` 6通过。
- `cargo check --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked`、三包all-targets clippy（`-D warnings`）和相关Rust格式化通过。最后新增测试后再次执行核心tests clippy。

本轮未跑完整 `tools/check.py`、Qt构建及实体设备/跨平台/专项性能。已运行的Qt程序仍为上一阶段散布版本，本阶段不部署仅有内核的用户入口。参数单位和随机语义明确，但未宣称PS真实样本兼容；原生状态/VBR/Qt与ABR形状参数映射继续后续。随机颜色、纹理、双笔刷、平滑收尖、湿混及完整格式冻结仍未完成。


## <a id="brush-smoothing-io-validation"></a>时间平滑IO验收

2026-10-14，state14/VBR1.12/behavior11，当前ABI仍1.45；设计见brush-smoothing-io-design.md。完整time-grid-v1参数以f64严格校验，默认不升级旧字节/版本，关闭非默认保留。无图片的新模块也进入统一bundle格式，执行由ImageBundle.definition/BrushSettings.definition复制原内核设置；主/第二共用同一过滤路径。

对应最小证据：
- brush_smoothing_boundary 1项：启用/关闭非默认state14完整还原，旧state13明确拒绝；默认编码字节往返相同。
- brush_smoothing_exchange 3项：平滑与PCHIP压感/不透明度压感/独立双流组合的两条真实时间笔触，原始/state/VBR逐像素一致且撤销重做一致；关闭参数保持并与未启用像素一致，启用与未平滑像素不同；未知模型/null/缺失/类型/舍入前范围及行为/能力/manifest降级拒绝，Schema版本/范围断言。
- vbr_source 7项：新平滑图片笔触恢复、原始ABR字节与原记录逐字节/来源ID保持；既有完整来源/复杂模块/原包与当前基线资源及1024边界回归通过。
- brush_pressure 7、brush_dual_exchange 3项通过；原7项时间平滑内核回归通过，含输入拆分、设备/独立过滤、预算拒绝与取消、四类写入/选区/蒙版/偏移/分页及真实历史。
- legacy_native_bridge_rejects_smoothing_without_publishing_or_writing通过：开关两种配置在准确准备阶段返回Unsupported，旧目录保持；库导入/两种公开写包入口暂拒并保留原文件。
- paint-io/paint-ffi全targets Clippy -D warnings通过，workspace全targets cargo check通过，生成C头字节检查通过。

证据文件：artifacts/brush-smoothing-io-tests.log、brush-smoothing-io-combined.log、brush-smoothing-io-native.log、brush-smoothing-io-core.log、brush-smoothing-io-clippy.log、brush-smoothing-io-header.log。未运行tools/check.py全仓；本轮没有Qt行为改动，不报告Qt界面完成。当前原生桥/Qt最高state13不能安全保留新字段，显式拒绝是临时兼容保护，后续完整桥/界面接入后解除并发布能力。收尖/双色自动描边/湿混/ABR高级映射与完整系统继续后续。


## <a id="brush-smoothing-validation"></a>时间平滑内核验收

2026-10-14，设计见 [brush-smoothing-design.md](../../brush/dynamics/brush-smoothing-design.md)，无ABI变化。不可变BrushSmoothing捕获到统一程序/笔触，4ms网格上的位置速度自适应滤波、独立压力滤波、像素拖绳稳定器和有界终点释放已接Rust Document。主/第二沿同一过滤路径执行；关闭或启用零通道保持直接路径。逆时/时间溢出/生成数量与累计印章预算预检在更新状态前执行；材料失败按原事务恢复。

相关最小验证：

```text
cargo test --manifest-path core/Cargo.toml -p paint-core --lib brush_smoothing --locked
cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_program --test brush_mask --test brush_dual --test brush_dual_path --locked
cargo test --manifest-path core/Cargo.toml -p paint-io --test brush_smoothing_boundary --test brush_dual_io --test brush_dual_exchange --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings
```

7/24/7项分别通过；固定时间轨迹线性拆分相同、独立压力/速度/稳定器与设备通道、等时直接回退、逆时/极长时间/预算原子拒绝、真实画笔/擦除/涂抹与显式过滤参考逐像素一致、选区/蒙版/图层偏移/分页/取消及真实单笔历史已覆盖。旧圆笔和图片/双笔尖相关回归通过。cargo fmt、clippy、git diff --check通过，Qt Release构建及生成头检查通过（本阶段没有新控件）。

旧state与来源基线对任何非默认平滑（包括关闭但保留不同值）明确拒绝，防止静默丢参数；旧导入默认配置兼容。本阶段未接状态/VBR/原生Qt入口，不能宣称用户已能调平滑；起收笔曲线及有界笔尾回算仍待后续。没有全量tools/check.py、真实数位板手感/跨平台/总体性能验收，完整系统持续推进。用户新增普通画笔混合模式为双色扩展前置，下一实现顺序按该要求调整。


## <a id="brush-speed-validation"></a>速度动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-speed-design.md)。本阶段完成核心速度响应、主/第二笔尖尺寸、state24/VBR1.30、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_speed` 4项通过：尺寸曲线随距离/时间改变真实像素；流量和不透明度曲线改变实际沉积与上限；配对第二笔尖在独立尺寸下也随速度缩放；关闭时像素和历史与参考一致。
- `paint-core --test brush_dual` 9项、`brush_dual_color` 13项通过：双笔刷原有几何、溢出、颜色、湿混、分页、选区、蒙版、锁、历史和失败回滚保持。
- `paint-io --test brush_speed_exchange` 1项通过：`speed-v1` 完整保存到 state24/VBR1.30/behavior19/`speed-dynamics` 能力，重开读取原曲线；旧 state23 和 VBR1.28 明确拒绝。
- `paint-io --test brush_state` 5项和 `vbr_image` 12项通过。分组降级用例的未来 minor 断言改为 `MAX_EXECUTABLE_MINOR + 1`，与当前 VBR1.30 上限一致；旧分组/资源/来源语义不变。
- `cargo clippy -p paint-core -p paint-io -p paint-ffi --all-targets -- -D warnings` 通过，`cargo fmt --all -- --check` 通过。
- Windows Release Qt 构建通过；`speedDynamicsPresetsPreviewAndReopen` 通过：state版本24、真实预览、保存和关闭重开恢复完整速度对象。
- `speedDynamicsQmlToggleAndMax` 通过：实际点击“启用速度动态”、修改速度上限到1200后模型同步，专用速度曲线组件可加载。
- 预览保持白色/正常模式；未新增试画功能。ABR 速度来源映射、任意动态来源矩阵、实体数位板手感、GPU 执行和 macOS/Linux 仍未验收。

证据：`artifacts/speed-qt-build.log`、`artifacts/speed-qt-model.txt`、`artifacts/speed-qt-qml.txt`。测试只覆盖当前 Windows 构建，不据此宣称完整 Photoshop 等效或完整笔刷系统完成。


## <a id="brush-stroke-opacity-validation"></a>独立笔刷尺寸 / 整笔不透明度验收

2026-10-14，用户明确要求覆盖此前共享尺寸断言。预设 radius 现在是实际大小；切换细线圆笔恢复 3px 半径，ABR 导入恢复其 4px 半径；编辑、复制、恢复及原生起笔保持一致。画笔与橡皮使用活动预设自己的尺寸；旧 toolRadii 校验后不再作为执行来源。

普通画笔和擦除的低不透明度现在限制整笔覆盖，流量保留印章累积。核心测试以 1% 直径间距往返绘画验证 10% 上限和第二笔 19%，低流量实际起笔 1% 后渐增；验证擦除、选区、蒙版、单瓦片驻留分页、取消及撤销重做。涂抹强度未改。既有 opacity / VBR dabOpacity 对普通笔触采用新规则，旧历史像素不重算。

数位笔按下与移动经真实 Qt 事件路径更新光标，鼠标移动/悬停在数位笔绘画期间不覆盖其位置；释放后鼠标恢复。覆盖窗口与 item 递送。未使用真实数位板硬件验收，不将合成输入回归等同硬件测试。

通过的最小检查：

- `cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_opacity --test brush_pressure --test brush_program --test brush_mask --locked`：16 项；新增第三项 opacity 测试另行运行全部 3 项通过。
- `cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings` 通过。
- Qt Release 构建与生成头检查通过；6 项相关 Qt 测试通过，见本地 `artifacts/brush-opacity-ui-tests.txt`，包含压力编辑入口、独立尺寸、实际绘画、ABR 和数位笔路径。
- C/C++ 静态/共享 ABI smoke 共 4 项通过。

未跑完整 `tools/check.py`，不声称全量通过。现有压力控制是尺寸/流量；独立不透明度压力开关和曲线尚未实现，其余动态/湿混按总体计划继续。


## <a id="brush-tangent-validation"></a>切向压力动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-tangent-design.md)。本阶段完成核心切向压力响应、state25/VBR1.31、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_tangent` 4项通过：-1/1设备范围映射、尺寸曲线真实像素差异、流量/不透明度曲线沉积差异、关闭时像素与历史参考一致，以及第二笔尖拒绝自身切向配置。
- `paint-core --test brush_speed` 4项和 `brush_dual` 9项通过：速度行为与既有双笔尖几何保持；第二笔尖自身仍拒绝切向压力配置。
- `paint-io --test brush_tangent_exchange` 1项通过：`tangent-v1`完整保存到state25/VBR1.31/behavior20/`tangent-dynamics`，重开读取原曲线；旧state24明确拒绝。
- `paint-io --test brush_state` 5项、`vbr_image` 12项及速度交换回归通过；分组/旧版本字节保持，未来minor断言使用当前`MAX_EXECUTABLE_MINOR + 1`。
- `cargo fmt --all -- --check`、严格Clippy、Windows Release Qt构建和活动C++资源检查通过。
- `tangentDynamicsPresetsPreviewAndReopen`通过：state版本25、真实预览、保存和关闭重开恢复完整切向对象。
- `tangentDynamicsQmlToggleAndCurve`通过：Qt“传递”页开关、QML `checked`绑定、切向曲线设置和专用编辑器加载；与速度四项最小测试一起通过。
- 预览仍固定白色/正常模式；未增加实体数位板非零切向压力的认证，也未宣称ABR切向来源或完整动态矩阵完成。

证据：`artifacts/dynamics-qt-combined.txt`、`artifacts/tangent-qt-model.txt`、`artifacts/tangent-qt-qml.txt`及当前Windows构建日志。测试只覆盖当前构建，不据此宣称完整Photoshop等效或完整笔刷系统完成。


## <a id="brush-tilt-validation"></a>倾斜幅度动态验收

2026-10-18，Windows，对应 [设计](../../brush/dynamics/brush-tilt-design.md)。本阶段完成核心倾斜响应、state27/VBR1.33、Qt 设置和最小回归；不运行全量 `tools/check.py` 或跨平台验收。

- `paint-core --test brush_tilt` 3项通过：倾斜幅度与设备能力映射、尺寸曲线真实像素差异、流量/不透明度沉积差异。
- `paint-core --test brush_tangent` 4项、`brush_distance` 4项及双笔尖回归保持；第二笔尖拒绝自身倾斜配置。
- `paint-io --test brush_tilt_exchange` 1项通过：`tilt-v1`完整保存到state27/VBR1.33/behavior22/`tilt-dynamics`，重开读取原曲线；旧state26明确拒绝。
- `paint-io --test brush_distance_exchange`、`brush_state` 5项及 `vbr_image` 12项通过；分组、资源、来源和旧VBR字节保持。
- `cargo fmt --all -- --check`、严格Clippy、schema JSON解析及Windows Release Qt构建通过。
- `tiltDynamicsPresetsPreviewAndReopen`通过：state版本27、真实预览、保存和关闭重开恢复完整倾斜对象。
- `tiltDynamicsQmlToggleAndCurve`通过：Qt“传递”页开关、QML `checked`绑定、曲线设置和专用编辑器加载；速度/切向/距离/倾斜共十项Qt动态测试一起通过。
- 预览仍固定白色/正常模式；未增加实体设备倾斜手感、ABR倾斜来源或完整动态矩阵认证。

证据：`artifacts/dynamics-qt-combined.txt`、`artifacts/tilt-qt.txt`及当前Windows构建日志。测试只覆盖当前构建，不据此宣称完整Photoshop等效或完整笔刷系统完成。
