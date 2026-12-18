# 纹理验收汇总

本文合并自原 `docs/validations/brush/texture/` 下的 5 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [原生纹理资源生命周期验收](#brush-texture-bridge-validation)
- [纹理溶解模式验收](#brush-texture-dissolve-validation)
- [纹理IO验收](#brush-texture-io-validation)
- [纹理混合模式验收](#brush-texture-mode-validation)
- [纹理内核验收](#brush-texture-validation)


## <a id="brush-texture-bridge-validation"></a>原生纹理资源生命周期验收

2026-10-14，ABI 保持 1.41。PreparedCatalog 已将纹理源纳入包导入交接、发布采用及闲置修订释放；启用和关闭均保留资源身份，同源笔尖与纹理共享覆盖 Arc。在途消费者持有不可变纹理，释放后从 state11 配方和持久 PNG 重新准备。

通过最小回归：`cargo test --manifest-path core/Cargo.toml -p paint-ffi --lib brush_preparation::tests --locked`，9 项通过。新增两项覆盖：纯纹理/共用笔尖、启用/关闭交接及不误采用；当前配置缺失资源引用拒绝且不替换有效目录、在途保持、旧纹理源与周期 mip 释放、重建 JSON 及实际像素一致、真实撤销重做。既有图片、来源基线、ABR、准确准备和修订淘汰回归通过。

`cargo clippy --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked -- -D warnings`、cargo fmt 与 git diff --check 通过。

未更改公开 ABI、Qt 或公开包兼容边界。Qt 尚不能保存 texture 对象，package 暂拒绝仍有效；设置界面及纹理包用户入口继续下一阶段。未运行全量 tools/check.py、Qt 构建或实机性能验收；完整笔刷系统尚未完成。


## <a id="brush-texture-dissolve-validation"></a>纹理溶解模式验收

2026-10-18，Windows，对应 [设计](../../brush/texture/brush-texture-dissolve-design.md)。只运行相关最小回归，未执行全量 `tools/check.py`。

- `paint-core dissolve_mode_dithers_coverage_deterministically` 通过：输出仅 0/1，10,000 个像素均值落在 0.45–0.55，同一坐标重复结果一致。
- `paint-io --test brush_texture_exchange` 15项通过：`dissolve`写入 state33/VBR1.39，manifest minor39，重开后模式保持；低版本38/state32明确拒绝；`vbr-texture-modes-v1.39` schema通过解析且包含 dissolve。
- Windows Release Qt 构建及 `advancedTextureModesPresetsAndReopen`、`advancedTextureModesQmlDropdown` 通过：Qt 下拉21项，state33保存重开恢复 dissolve。
- 严格 Clippy、格式检查、全目标 `cargo check` 通过。

验收仅证明覆盖率二值抖动近似，不证明 Photoshop 颜色 Dissolve、Hue/Saturation/Color/Luminosity 或完整像素等价。


## <a id="brush-texture-io-validation"></a>纹理IO验收

2026-10-14。state11/VBR1.9/behavior8/texture-cover已接Rust IO，纹理是预设级资源绑定，ABI仍1.41。设计见 [纹理保存](../../brush/texture/brush-texture-io-design.md)。同源PNG只保存一次，按hash共享周期TextureResource；源Mask与周期mip计入预算，新增mip构建前拒绝超预算。当前Qt尚未接，库包入口暂拒绝texture对象。

实际验证：

- `paint-io --test brush_texture_exchange`：3项通过。两坐标/启用关闭/旋转深度反相偏移、state11和VBR1.9恢复真实连续两笔逐像素一致；同源笔尖/纹理、两预设共享同一源Mask和周期资源，原PNG字节保持；低1字节预算拒绝、旧VBR降级拒绝。坏模型/空间/类型/范围和轻微越界、资源null/缺字段/缺文件拒绝，合法最低缩放可重新验证。新Schema模型、源基线角色和5120清单上限有断言，未运行第三方Schema验证器。
- `brush_texture_io` 1项通过，未持久身份的启用/关闭纹理仍明确拒绝保存；`brush_color_exchange` 5、`brush_state` 4、`vbr_image` 4项相关回归通过。
- `vbr_source` 6项通过。实际纹理叠加设备/散布/形状/颜色的非空图片结果还原，完整原ABR和资源/来源身份保持；1024预设各有独立当前笔尖/纹理/来源基线和原包，3072 PNG、5120清单与6145 ZIP条目可完整往返。旧minor仍限定4096清单，原角色和基线不变。
- `paint-ffi --test brush_source`：8项通过。旧库包入口暂拒绝texture时required=0且caller字节/目标文件不变；既有来源/压力/设备/散布/形状/颜色读写保持。
- `cargo check --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked`、三包all-targets clippy（`-D warnings`）、Rust格式化和diff检查通过。

未跑完整 `tools/check.py`，未做Qt构建、实体设备/跨平台及性能基准。本阶段不部署新界面；原生资源采用及Qt纹理入口下一阶段接入后解除临时包边界。其他纹理组合、ABR纹理映射、双笔刷、平滑收尖、湿混和完整格式冻结仍未完成，本阶段不是完整系统验收。


## <a id="brush-texture-mode-validation"></a>纹理混合模式验收

日期：2026-10-17，Windows 优先。

核心 `TextureMode` 已实现二十一种覆盖组合并支持亮度/对比度调整。`normal` 与旧版纹理覆盖保持一致；旧 state/VBR 缺少字段时由 IO 和 Qt 规范化，`colorBurn` 需要 VBR1.25，前八种新模式需要 state30/VBR1.36，四种需要 state31/VBR1.37，`dissolve`需要 state33/VBR1.39，非零亮度/对比度需要 state21/VBR1.26，带纹理来源快照需要 VBR1.27。

已验证：

- 核心模式数值组合单元测试通过。
- 新增八种模式的标量组合单元测试通过。
- 鲜明光、线性光、点光和划分的标量组合测试通过。
- 纹理溶解的确定性覆盖率二值抖动测试通过；state33/VBR1.39 往返和 Qt 21项下拉通过。
- 纹理在文档空间和笔尖空间的现有像素路径继续使用纹理资源、LOD、深度、反相和历史逻辑。
- 纹理 state/VBR 交换测试通过，包含真实资源绑定和历史像素恢复。
- Qt 纹理导入、设置、预览、绘画、导出/导入回归通过；纹理设置页新增模式下拉。
- Release Qt 构建通过。

范围说明：这些模式作用于笔尖覆盖率与纹理采样值，不直接替代最终画布颜色混合模式。ABR `Txtr` 参数与 `patt` 图案现已接入二十一种子集（含覆盖率近似 `dissolve`），`BlnM` 代码映射见[设计](../../brush/texture/brush-texture-mode-design.md)；Hue/Saturation/Color/Luminosity 等颜色空间模式仍保留来源并报告未执行。


## <a id="brush-texture-validation"></a>纹理内核验收

2026-10-14。设计见 [纹理覆盖](../../brush/texture/brush-texture-design.md)。Document固定纸纹和Tip局部纹理、不可变覆盖资源/周期mip/编译计划、TEXTURED专用路径和共用写入已实施。ABI仍1.41，尚无IO/原生Qt纹理入口；非默认纹理保存明确拒绝。

实际检查：

- `paint-core --test brush_texture`：7项通过。真实周期孔洞/分段一致与精确历史、密集1%间距下固定灰纸纹在40%/100%不透明度不被填平、Tip移动和跟随笔尖角度、纹理角度/深度/反相、关闭/零深度/恒等纹理旧像素保持；图层偏移仍对齐文档、图片/选区/擦除/蒙版/手指涂抹共用、颜色贡献与纸纹上限组合；资源在途捕获、共享Mask和周期mip分别去重、失败目录修订不变、段预算拒绝不改像素及取消恢复。
- `paint-core --lib brush_texture`：2项通过。周期缝/负坐标、3像素奇数边缘缩小平均、浮点余数可能等于周期的边界处理、缺资源和非法参数拒绝。周期mip按面积加权逐级8位量化，旧image clamp/mip未修改。
- 核心相关回归通过：`brush_mask` 5、`brush_opacity` 7、`brush_color_dynamics` 9、`smudge` 3、`brush_program` 3、`brush_catalog` 5项。
- IO `brush_texture_io` 1项通过：启用和关闭资源不能被旧state丢弃，目录仍持有资源；`brush_color_exchange` 5项通过。
- 三包all-targets clippy（`-D warnings`）及相关Rust格式化通过；编译覆盖原生层。旧C参数编辑保留新纹理字段，直接旧请求使用默认无纹理；没有C DTO或生成头布局变更。

未跑完整 `tools/check.py`，未做Qt构建、实体设备/跨平台/专项性能基准。周期取样按最大8访问计入段预算，不通过改变间距降低质量；没有新增整图纹理缓存。纸纹对绘画/擦除/蒙版是固定整笔覆盖限制，涂抹仍按每印章搬运强度作用。真实资源IO/VBR与原生Qt下一阶段接入，其他纹理组合/ABR映射、双笔刷/平滑/湿混及完整格式冻结继续后续；不宣称PS全部纹理或完整系统完成。
