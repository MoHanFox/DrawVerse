# VBR 格式验收汇总

本文合并自原 `docs/validations/brush/vbr/` 下的 5 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [VBR 1.0 兼容性验收](#vbr-format-1.0-compatibility-validation)
- [VBR 图片资源验收](#vbr-image-validation)
- [VBR 程序笔刷包验收](#vbr-procedural-validation)
- [VBR来源交换入口验收](#vbr-source-entry-validation)
- [VBR1.2来源IO验收](#vbr-source-validation)


## <a id="vbr-format-1.0-compatibility-validation"></a>VBR 1.0 兼容性验收

2026-10-18，Windows。对应[设计](../../brush/vbr/vbr-format-1.0-compatibility-design.md)。

- 写出 manifest 的 `minor` 固定为 `0`，带双笔刷、纹理、湿混、平滑、来源和分组等功能的导出均通过。
- 将同一包的历史 `minor` 改为 `0/1/8/24/44/999` 后均可读取；只有非 `1` 的 major、损坏资源、非法字段、错误引用和越界数据继续拒绝。
- 双笔刷对象缺失内部字段时补全后可绑定并执行；整体为 `null` 或缺少 `behaviorVersion`/`requiredCapabilities` 时按关闭或实际字段归一化处理，可选对象缺省保持关闭。
- 颜色、设备、散布、形状、平滑、双色、相对尺寸、湿混及 ABR 来源的历史缺项用例已迁移为“补全成功”，错误类型和越界值继续拒绝。
- `paint-io` 相关目标：`vbr_image` 13项、`vbr` 4项、`vbr_source` 15项、`brush_pressure` 7项，以及颜色/设备/散布/形状/平滑/双色/尺寸/湿混/来源相关交换目标通过。
- Windows Release 构建 `qt_ui_tests` 通过；第二笔刷默认值关闭与导入后重新关闭的最小 Qt 用例通过。禁用子菜单悬停由 QML 启用条件覆盖，未新增依赖弹层鼠标模拟的自动化用例。
- 未运行全量 `tools/check.py`、跨平台、实体数位板或 GPU 验收。仓库内历史版本 Schema 保留为旧字段说明，不再代表当前写出 manifest 的 minor。


## <a id="vbr-image-validation"></a>VBR 图片资源验收

2026-10-13：VBR1.1的完整PNG资产/哈希清单、tipResource/能力验证、整包编译及资源共享、原子归档写入已完成。程序1.0兼容；旧无库接口遇到图片明确拒绝。ABI1.31库级IO与Qt已接入图片包导入导出、多个导入资源交接与v3状态恢复。

针对性Rust：原程序VBR4项与图片VBR4项通过，覆盖共享资源/真实孔洞像素/字节与身份/参数往返、16位原PNG身份与8位执行覆盖、8种坏清单/引用/哈希/能力/版本、取消/非法参数不覆盖原文件与Schema能力。FFI2项文件集成及3项准备生命周期通过，包含新目录图片资产搬迁、容量查询与空输出不写文件、旧程序IO保留。IO/FFI全目标Clippy -D warnings通过。

Qt4项相关测试通过：新图片包导入全新资源目录（删除原始PNG与源端资源后仍能孔洞绘画/真实预览）、重复导入UUID副本、图片预设导出与重启、旧程序包/全局偏好与多文档回归。日志 `artifacts/vbr-image-core-tests.log`、`artifacts/vbr-image-qt.txt`、`artifacts/vbr-image-build.log`。Windows Qt6.8.3软件后端；未运行全量仓库检查、其他平台或真实数位板测试。

Release增量构建（含生成头一致性）通过，C/C++静态/共享4项ABI烟测通过，最终构建日志 `artifacts/vbr-image-final-build.log`。

资源归档不是任意文件解压；读完整验证成功后保存内容寻址资源。若保存后续资产失败，可留下未引用哈希文件，目录没有部分发布。文件IO/资源驻留各自有界，128MiB驻留限制不代表全进程峰值。当前未实施分组、未知扩展保存、来源兼容报告、ABR、高级动态、湿混与完整公开格式冻结。


## <a id="vbr-procedural-validation"></a>VBR 程序笔刷包验收

2026-10-13：首个可执行程序子集已接 Rust IO → ABI 1.26 → Qt 后台 worker → 笔刷库。画笔面板提供导入包/导出当前预设，默认导出扩展名 vbr。参数、UUID、必需能力与行为版本往返；同 ID 导入生成副本，容量不足或包错误整体拒绝；前景色、临时工具尺寸、文档历史与光标状态不进入包。

已验证：

- `cargo test -p paint-io -p paint-ffi --locked` 全部通过，包括 VBR 四项（往返可执行像素与单位、坏定义/取消保存保留旧文件、路径/别名/超限/版本/资源拒绝、Schema 数值边界与内核匹配），FFI 输出大小/非法长度/文件不变与旧异步接口。
- `cargo clippy -p paint-io -p paint-ffi --all-targets --locked -- -D warnings` 通过。
- Release Qt 构建/生成头检查通过；五项相关原生 Qt 测试通过，其中新增真实导出/导入、重复导入副本、参数一致、坏包不改库及文档。无 QML 警告。
- C/C++ 静态/动态四项 ABI smoke 通过。日志 `artifacts/vbr-*`。

范围限制：仅程序笔刷参数，尚未实现资源哈希/PNG 笔尖/纹理、分组、来源扩展和 ABR；包含这些内容的包明确拒绝。UI 沿用64预设上限。Schema 只描述本子集，Rust 另行验证 ZIP 路径与身份关系；未运行第三方全量 JSON Schema 验证器。完整 VBR 草案尚未冻结。本轮是相关模块验证，没有宣称运行完整仓库检查。


## <a id="vbr-source-entry-validation"></a>VBR来源交换入口验收

2026-10-14：ABI1.34来源能力与既有package接口已接1.2，读完整校验/容量检查后才持久来源与基线/当前PNG，Qt保留v4来源引用。写从仓库冷导出原始ABR及原记录、不重编来源ID，再完整编译/原子保存。基线PNG仅持久而不长期驻留mip；当前与来源交接按准确准备采用释放。无来源仍1.0/1.1输出。

用户导出来源先出现范围对话框，默认不勾选“包含原始ABR包”，说明可能包含其他预设和资源；未选择不能继续。默认API导出有来源预设也拒绝，不丢掉来源。显式选择后才允许保存；文件选择期间预设改变会拒绝旧选定导出（expectedPreset）。导入新仓库和冲突副本保留来源身份，当前笔尖改为程序后仍保留导入时图片与报告。

相关最小验证：原生来源查询及新读写交换2项通过（size不写资源、原包/JSON、目标已有文件遇源损坏保持）；原生准备原5项通过，新基线mip释放/来源采用单项通过。IO/FFI全目标Clippy -D warnings通过。严格Release构建、生成头校验和C/C++静态/共享ABI4项通过。日志 artifacts/vbr-source-entry-build.log。

Qt3项通过：新增实际选项对话框/默认不选/未选不写/切换拒绝/程序笔尖来源导出/跨全新仓库导入、重复UUID副本、完整原目录和输入删除、真实预览与当前实心像素、重开来源报告；旧VBR图片跨目录及ABR整包入口回归。日志 artifacts/vbr-source-entry-qt-tests.txt（含init/cleanup为5通过，0失败）。没有运行全仓库、真实PS画笔效果或数位板测试。

原生防丢弃临时拒绝测试已替换为真正完整交换回归，拒绝未实现来源的guard随能力接入移除，不保留假成功。一次把integration与filter一起传入的测试运行只涵盖准备5项，随后独立执行实际来源2项；没有把0项当成功覆盖。

完整笔刷系统仍未完成：VBR分组/有界未知扩展、全部ABR参数/旧参数16位/真实授权PS一致性、动态曲线/散布/纹理/双笔尖/色彩/整笔不透明度、湿混和复杂图片/设备动态继续实施。当前1.2保存完整原包不代表这些参数已执行，兼容报告保持未执行项。


## <a id="vbr-source-validation"></a>VBR1.2来源IO验收

2026-10-14：来源预设引用、三种资源角色、来源原JSON/原ABR/导入时笔尖与当前笔尖并集已实现于已有有界ZIP读写器。来源按原包分组，冷导出/恢复不按预设复制原包；每批原包读取/散列次数与记录数无关。记录字节不重编，含空白的JSON仍保留原SHA身份。SourceBatch拥有已验证不可改的记录与共享原数据。公开Schema覆盖manifest/preset/sourceRecord、版本/角色与既有参数单位范围。

最小验证：新增来源IO5项通过（前三项、1024资源边界、Schema/未来版本分别执行）；旧VBR1.0四项、图片四项、来源存储七项通过。5121真实ZIP条目回归验证1024预设×当前PNG/基线PNG/来源记录/原包共4096资产，旧4096总条目上限已按角色组合改为5121，仍有128MiB输入/256MiB展开预算。当前与基线不同图案时用真实Document像素验证中心实心/孔洞差异；程序笔尖切换不丢弃原图片来源。缺PNG/原文件、伪造记录/原数据、额外来源、降到1.1、未来minor、取消与目标文件保留均覆盖。

IO/FFI全目标Clippy -D warnings通过；原生准备5项、ABR接口1项、来源查询/旧接口防丢弃2项通过。一次同时指定filter及integration目标的命令只运行了准备5项，integration为0项；随后无filter独立运行三项FFI真实回归，不把0项当作已验证。图片旧未来版本断言从minor2改为3，因为2成为当前合法版本，仍检验拒绝未知版本。新增FFI guard fixture首次缺CancellationToken导入，补全后测试通过。

本阶段无ABI声明/布局变化，未运行Qt、C/C++ smoke或全仓库检查。现有原生VBR接口明确Unsupported有来源的1.2包，不把完整JSON交给尚未接source字段的Qt而丢弃来源；不写caller buffer/资源，required清零已有FFI回归。旧1.0/1.1仍正常处理。下一阶段必须连接原生仓库、Qt保存引用和显式包含原ABR选项，再算用户来源交换完成。

完整原ABR可能包含同包其他预设与资源，本IO保存不定义默认用户导出行为。Qt必须显式选择原始包范围，不能默认在单预设后附带全部原数据。完整VBR分组/扩展、高级动态、湿混和ABR真实效果一致性仍未完成。这里的opaque有效来源头用于资源IO，不宣称完整PS文件语义。
