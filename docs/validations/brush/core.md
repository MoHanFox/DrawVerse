# 笔刷核心验收汇总

本文合并自原 `docs/validations/brush/core/` 下的 11 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [设备笔尖动态保存与交换验收](#brush-device-io-validation)
- [复刻主体落笔描边验收（2026-10-20）](#brush-stroke-replay-outline-validation)
- [SDF 遮罩描边接入验收](#brush-sdf-outline-validation)
- [整条笔触描边原生入口验收](#brush-stroke-outline-abi-validation)
- [整条笔触描边分阶段验收](#brush-stroke-outline-validation)
- [整条笔触描边保存交换验收](#brush-stroke-outline-io-validation)
- [画笔混合原生入口验收](#brush-blend-abi-validation)
- [画笔颜色混合内核验收](#brush-blend-validation)
- [颜色动态IO验收](#brush-color-io-validation)
- [图片笔尖内核验收](#brush-mask-validation)
- [程序笔尖第一阶段验收](#brush-tip-validation)


## <a id="brush-device-io-validation"></a>设备笔尖动态保存与交换验收

2026-10-14。状态v7和VBR1.5/behavior4/tip-dynamics已执行，tipDynamics独立于pressureDynamics。所有角度来源、倾斜圆度/最低比例可持久化，恢复时组合成同一内核配置；旧默认状态仍输出旧版本。来源converter1基线继续禁止动态编辑对象。

相关最小验证通过：

- paint-io `brush_device_io` 4项：四种角度来源+倾斜圆度与压力/不透明度共存，state/VBR恢复后与原始定义逐像素完全一致；只有几何时没有伪造压力载荷；旧状态不升级；坏枚举/布尔/范围/额外字段/null、state6和VBR1.4携带新数据、缺能力/错行为拒绝；公开Schema的枚举、单位、能力和原始来源角色检查。
- `brush_pressure` 5、`brush_state` 4、`vbr` 4、`vbr_image` 4、`vbr_source` 6项通过。新来源测试验证动态编辑后的图片笔触、完整原ABR字节、来源/图片引用保持；converter1原基线拒绝新对象。完整旧程序/图片/来源包的缺项、变更hash、路径、额外条目、取消/原子目标保护继续通过。
- 两处旧未来版本测试仍把已实现minor4/5当作未知版本，已改用公开MAX_EXECUTABLE_MINOR+1/+2，保留未来版本拒绝与全部资源损坏断言；设备数据降级测试仍明确使用minor4拒绝。
- paint-ffi `brush_source` 4项通过：旧压力/来源交换保持；新增新设备包在现有入口返回Unsupported，required清零、caller缓冲未动、原目标文件不覆盖。
- 核心/IO/FFI all-target clippy `-D warnings`通过。

ABI和Qt未升级：现有Qt模型只理解到state6/behavior3，package临时边界防止导入后丢失设置。本阶段没有新增Qt操作界面或动态光标，不能宣称GUI功能完成。下一阶段接原生能力/准确准备与Qt设置、实际输入光标，并解除文件入口临时边界。

Schema为 `core/crates/paint-io/tests/fixtures/schema-history/dynamics/vbr-tip-dynamics-v1.5.schema.json`，此轮Rust读取并检查公开字段，未运行第三方Schema验证器。未跑全量tools/check.py、Qt测试、设备实机、跨平台或性能基准。其余随机/纹理/散布/双笔刷/颜色/平滑/湿混、ABR动态与分组扩展继续后续，完整系统未完成。

### 2026-10-28 最小方向与滑条回归

- paint-core `brush_device` 10项通过，含初移方向下笔无像素、转弯保持角度、新笔重置，以及分页/直接输入逐像素一致。paint-io `brush_pressure initial_direction` 1项状态往返通过。
- Qt软件后端 `brushSliderCommitsOnlyAfterRelease`、`cursorDirectionStartsAtOwnershipBoundary` 四行、`brushSliderPreviewWaitsForRelease` 共6功能行通过（输出8通过包含初始化/清理）。实际滑条拖动时设置通知0、数值框变化，释放后设置通知1。日志 `build/brush-direction-slider-passed.txt`。
- Release应用及Qt测试构建、生成头检查、Rust fmt、diff检查通过，标准 build/bin/Release 已更新。无完整check、D3D11或实体笔验收。
- 保留首次缺少MSVC环境及并发构建失败；软件初始测试夹具层级错误失败，以及修正夹具后发现旧preview结束额外settingsChanged的失败日志。移除滑条不再需要的preview编辑开关后最终通过。


## <a id="brush-stroke-replay-outline-validation"></a>复刻主体落笔描边验收（2026-10-20）

对应[设计](../../brush/core/brush-stroke-replay-outline-design.md)。

### 第一步：纯数值算子

paint-ops::replay_outline 已实现两尺度落笔、四通道灰度max并集、差集与可选主体几何裁剪。单次至多64×64、输出合成至多8Mi像素；返回私有候选，失败保留输入。共享来源复用主采样，两个通道均满覆盖时跳过无效重复计算。CPU参考，不依赖文档/Qt/颜色，未新增GPU计算。

7项新测试通过：Outside/Center/Inside圆环逐像素参考，重复和交叉印章顺序无关，独立形状允许溢出，亚像素软边变换，负世界坐标与分块一致，内半径退化，非法参数/中途采样失败不修改输入。paint-ops完整最小包共8单元+5算子+10 SDF回归通过；严格Clippy和格式通过。

当前尚未接入实际笔触、尾部回放、预览和设置；未移除旧UI/算法，state/VBR/ABI保持。不能把此步视作用户新描边需求已完成。Release程序仍为上一项通过的完整子树变换版本，未将未接入算子宣传为可用功能。

### 2026-10-21 核心实际印章接入

`document_stroke_replay_outline` 新5项通过：真实软边/旋转扁平/图片笔尖三位置逐像素与独立两尺度算子对照，单历史撤销重做；独立笔尖溢出与主体来源等价；压力/收笔/交叉路径分页与直接一致、取消无残留；低瓦片配额失败回滚；画布外几何不沿视口边缘描边。既有document_stroke_outline9、existing1、preview1及内部缓存/尾部3通过。paint-core/all-targets严格Clippy与fmt通过。ABI/格式未变，尚未触及Qt或重建Release，不把该小项称为UI描边完成。

### 2026-10-21 IO、Qt与Release

IO描边交换7项通过，新增四来源（含已有图片笔尖+纹理）×开关×溢出状态的state45/VBR37往返、真实像素一致，拒绝旧state携带新模型及缺失/null/错误类型allowOverflow；保留旧编码。原生async_session描边准备/真实像素/历史回归1项含新Replay通过。paint-io/paint-ffi全目标严格Clippy、fmt及生成头一致性通过。

Qt workflow软件/D3D11各8行通过：旧Path/Sdf迁移与失败原子性；真实鼠标点击溢出开关改变像素和标准预览、单笔历史及撤销重做；自身独立纹理新路径和旧SDF迁移两行；异步导入角色捕获；无主纹理选择描边纹理；整数控件及大范围像素滑条。UiTests原描边设置/复制重置、预览/像素/交换重开、资源迁移三项在软件/D3D11各通过。日志 `artifacts/replay-{workflow,ui}-{software,d3d11}.txt`；D3D11设置截图 `artifacts/replay-outline-d3d11.png`已检查，算法入口消失，溢出/大小及来源可见。

迁移测试初次失败是QVariant数字/null的JSON往返类型差异，改为按QJsonObject比较完整语义后通过，未删字段断言。完整Release及Qt目标构建、C11/C++20静态/共享四ABI通过；ABI1.75 bit63、state45、behavior37，产物 `build/qt/bin/Release`。未跑全量check/跨平台/实体连续输入；新功能限干画笔普通像素层、原预算保持，无新增GPU。旧UI入口已移除，原生旧算法兼容执行尚在，不宣称旧代码删除完成。

### 2026-10-21 删除旧原生算法

旧建路径盖章、SDF描边执行器/缓存、二值band和核心算法选择类型已删除，默认唯一Replay。原数值旧band测试随退役功能移除，三位置实际笔触改用独立两半径灰度量化参考；旧边缘满覆盖断言改验真实采样的精确灰度AA，而非放宽误差。已有来源的独立间距/散布不再另排动作，测试验证输出相同、图片孔洞/实际第二颜色和分页一致。

核心设置2、实际笔触9、来源图片1、预览1、Replay5、内部尾部参考1及paint-ops复刻7通过。IO描边7通过，包含旧state41/42/43迁移为新规范目录、资源/关闭参数和真实像素；VBR5/图像13/state6共享24通过。原生准备1覆盖旧轮廓、旧SDF、新Replay三个模型，验证prepared目录为state45、实际像素/历史一致和旧入口拒绝。三crate全目标严格Clippy及格式通过。

Qt工作流软件/D3D11各6行、UiTests各3项及四ABI通过；日志 `artifacts/replay-cleanup-{workflow,ui}-{software,rhi}.txt`。生成头一致，ABI1.75/state45/behavior37保持。完整Release依赖与全部测试目标成功；原drawverse.exe被用户正在运行的进程占用，未结束该进程，新主程序输出 `build/qt/bin/Release/drawverse-next.exe`，原EXE仍为前版。O1功能及旧执行删除完成，限制仍为干画笔普通层、既有预算、未新增GPU，未验收全量/跨平台/实体持续输入。


## <a id="brush-sdf-outline-validation"></a>SDF 遮罩描边接入验收

当前：实际笔触、缓存、设置、交换及笔刷GPU覆盖文档已接入，以下按阶段保留证据。

2026-10-20 Windows，对应[设计](../../brush/core/brush-sdf-outline-design.md)。

### 第一步：可复用 CPU 算子

- `paint-ops/tests/sdf.rs`新增10项通过：99种尺寸的加权欧氏距离与穷举对照、非法输入修改前拒绝；内负外正/半像素/透明边界/空场；孔洞、鞍点、开放线、闭合接缝、精确格点交点和8组碎片遮罩；法线/切线、弧长间距；重叠印章max保持0.4而非加深；6400万访问预检先于回调；四种灰度布尔；三位置、内描边非空、原A不改写、亚像素及超细步长拒绝；600×600棋盘达到线段上限时返回资源错误。
- 旧核心描边13项通过（参数4、文档7、已有笔刷1、分页预览1）：距离带与独立穷举参考、画布外形状、纹理/位移/选区/透明锁、同色绘画、单历史、取消、尾部重放、分页与资源错误回滚。旧建路径移除重复EDT，使用共用的列→行变换。
- 原生公开描边2项通过，覆盖真实像素/历史、资源包及旧入口拒绝。`paint-ops`既有单元1项、严格Clippy（paint-ops/paint-core）通过。
- Windows Release旧描边Qt三项通过（另含初始化/清理共5通过）：真实预览/颜色像素/历史/保存重开、资源进入新目录、state41/复制/重置及非法参数原子拒绝。格式与生成头检查通过，完整Release与QtUI目标重建通过，产物 `build/qt/bin/Release`；ABI1.69、state41与VBR1.0不变。

此步只提供CPU算子并接入旧描边距离计算；新SDF尚无设置入口，不代表新算法实际笔触、独立自身纹理或GPU完成。未跑全量/跨平台/实体输入。

### 第二步：自身描边独立纹理

- 现有建路径已支持自身来源的独立纹理，主笔刷texture不改；资源选择/导入、空间、深度、独立开关和移除已接入。异步角色4捕获目标和自身来源，角色3仍为原纹理来源，完成时不根据当前选中预设或来源猜测。
- IO描边4项通过（新增1项、资源往返旧用例扩展自身来源）：state42/旧state41拒绝、旧编码保持、启用与关闭参数、资源新目录、VBR实际像素及旧行为元数据规范化。黑色纹理擦除蓝色描边而主红色像素保持，纹理禁用恢复原描边。
- Windows Release Qt新增2项及旧入口1项通过：实际QML角色、白色预览、两色真实像素、单历史撤销重做、VBR导入新资源目录、最近快照、重启恢复、非法旧state原子拒绝；异步切换来源/预设仍回填捕获目标，已有资源重选及移除。另含初始化/清理共5通过。
- 原生描边2项、严格Clippy（ops/core/IO/FFI）、格式和生成头检查通过。ABI1.70支持state42，VBR1.0/behavior34与`outline-self-texture`；原模式仍state41/behavior33，没有新增GPU计算。
- 工作流整组30通过、软件后端GPU专项1跳过，无失败；四C/C++静态/共享ABI消费者通过，完整Release重建通过，产物 `build/qt/bin/Release`。未跑全量、跨平台或实体连续输入。

新SDF算法仍仅完成算子，尚未接入实际笔触/缓存/算法选择；最终笔刷GPU覆盖文档将在该算法接入后更新。

### 第三步：实际 CPU 笔触与缓存（2026-10-20）

核心新增 OutlineAlgorithm::Sdf，独立执行 A→SDF→等距线→max 印章→位置遮罩→一次预乘着色。灰度瓦片 max 保形，缓存 A/场/遮罩，覆盖变化及起收笔回放失效。自身/已有图片笔尖和独立纹理复用既有采样，旧 Path 默认不变。

新增实际笔触两项验证三位置、AA、半透明重叠不上色加深、单历史/撤销重做/取消及独立图片/纹理；新增缓存单元验证灰度保留、身份复用、形状增长失效和取消释放。起收笔分页比较扩展到两算法。核心描边4+9+1+1及内部3项通过；新采样调整后两项复跑通过，严格 Clippy 与格式检查通过。该提交只接核心，设置、交换版本及 Release 将在下一小项验证；无新增 GPU 计算。

### 第四步：设置、预览与交换（2026-10-20）

- “整笔描边→算法”选择建路径/SDF遮罩，默认旧建路径；已有来源仍可选预设并捕获独立笔尖，新算法隐藏不参与执行的大小/间距/散布参数。自身独立纹理保留完整功能，设置→实际绘画/真实预览使用同一个核心模型。
- 新模型state43/behavior35及`stroke-outline-sdf`，独立自身纹理仍同时要求`outline-self-texture`，VBR1.0不变。Qt目录/预览/导入/恢复共用版本辅助函数。原生API为ABI1.71，无新增DTO；低版本state拒绝SDF，旧state41/42与对应行为保持。
- IO5项通过：新增SDF用例覆盖关闭/启用和四种核心来源、state43字节往返、41/42拒绝、含实际资源VBR编码/解码、最终像素一致及旧元数据重算。原生公开描边2项通过，真实准备/绘画/历史与旧入口拒绝扩展到两算法。
- 软件Qt工作流整组31通过、GPU专用1跳过，无失败；SDF数据行检查实际算法控件切换、已有预设可选/无效参数隐藏、真实预览、独立纹理只影响描边、undo/redo、新目录VBR往返同像素、最近快照与重启、低版本原子拒绝。D3D11后端SDF工作流单独通过（报告含初始化/清理3通过）。旧描边Qt三项通过（报告5通过）。
- 可复用算子10项复跑通过，四C/C++静态/共享ABI消费者通过。严格Clippy（ops/core/IO/FFI）、格式、生成头与diff检查通过；完整Release及QtUI目标重建通过，用户产物`build/qt/bin/Release/drawverse.exe`。
- GPU分工与调用示例已写入`docs/platform/gpu-acceleration-design.md`：实际笔刷/SDF像素计算仍CPU，Qt硬件显示和自适应轮廓为已存在GPU路径，没有新增wgpu描边计算。

普通13的本轮接入完成；50%几何、内等距线不存在的细区域、8Mi像素/线段与印章/6400万采样限制见设计。未验证任意复杂图片的持续性能、实体连续输入、跨平台或全量测试，不能将这些专项通过外推。


## <a id="brush-stroke-outline-abi-validation"></a>整条笔触描边原生入口验收

2026-10-19 Windows。对应[原生入口设计](../../brush/core/brush-stroke-outline-abi-design.md)。

ABI1.60、`PAINT_FEATURE_STROKE_OUTLINE`、`paint_brush_library_prepare_state_outline`及VBR 1.0描边包读写已接通。生成头包含新常数和三个导出，`cargo run -p paint-api-gen --locked -- --check`与格式检查通过。

`cargo test -p paint-ffi --lib --locked`六十六项通过，含既有准备、资源释放、冷重建、来源票据、分组和旧入口保护。`cargo test -p paint-ffi --test async_session --locked outline_public`新增两项通过：

- 启用/关闭描边预设经新准备入口真实绘制，像素与核心Document参考一致，单历史撤销重做及在途修订替换保持；旧taper准备对同一state41返回Unsupported。
- 已有图片笔尖来源经新包入口写入和读取，资源进入目标库，关闭值/来源/位置保持；普通、taper和wet-dual读取及普通写入均拒绝且不改目标。

`cargo clippy -p paint-ffi --lib --test async_session --locked -- -D warnings`通过；全部paint-ffi测试目标编译通过。未运行全量`tools/check.py`、Release/CTest ABI、Qt、跨平台或设备验收。Qt镜像仍待后续，本阶段不宣称整项描边完成。


### 2026-10-19 继续开发前复核

工作区干净，已有核心、IO 和 ABI 提交。依赖升级至 ZIP9/XML 新版后发现编译失败，已按新接口显式处理文件名解码结果、取得独立字符串并使用文本字节迭代；安全路径、重复项和预算检查保持。修复后核心描边13项、IO描边3项、ABI描边2项通过；ORA files18项、VBR image13项、IO内部7项通过，paint-io全部测试目标编译通过，生成头一致。没有运行全量验证。


## <a id="brush-stroke-outline-validation"></a>整条笔触描边分阶段验收

对应[设计](../../brush/core/brush-stroke-outline-design.md)，2026-10-19 Windows。

### 当前范围

首阶段新增独立描边配置和有界覆盖距离带；第二阶段通过显式Rust入口接入干画笔的自身／纹理描边和真实Document历史；第三阶段接入已有笔刷快照和活动预览；保存交换与原生入口见[保存验收](core.md#brush-stroke-outline-io-validation)及[ABI验收](core.md#brush-stroke-outline-abi-validation)。Qt设置仍待接，整项反馈保持未完成。

`cargo test -p paint-core --test brush_stroke_outline --locked`四项通过：540组距离带与独立穷举参考逐像素一致（五类尺寸、六类输入、三种位置、六种宽度），重叠无内接缝／完整带宽／亚像素覆盖，关闭值与宽度切换，空覆盖／50%阈值／超限和非法值。输入覆盖保持不变。

`cargo clippy -p paint-core --lib --test brush_stroke_outline --locked -- -D warnings`通过；首轮发现一处可替换为枚举迭代的循环，修正后复测。格式及diff检查通过。该阶段不改变ABI、state或VBR；未跑全量、设备、跨平台或GPU。

### 第二阶段：Document像素和历史

独立几何位图按实际主／双笔刷、纹理、散布和起收笔尺寸的50%覆盖记录，不受目标图层颜色影响，也不把整笔不透明度当作轮廓阈值。额外采样计入原有输入访问预算；最大2048个几何瓦片。画布外保留足够几何余量，内描边不把画布边缘误判为笔触边界。几何随起收笔检查点一起回退和回放。

`cargo test -p paint-core --test document_stroke_outline --locked`七项通过：三位置×两宽度逐像素参考／单历史撤销重做，同色底图／取消，起收笔普通与分页一致，文档外轮廓，真实纹理文档／局部坐标，选区／图层偏移／透明度锁，新增瓦片及8Mi包围区域失败的整笔回滚。另一个内部单元验证起收笔几何与已知最终距离的一遍参考相同。首轮暴露内描边画布外余量不足，修复并复测通过。

`cargo clippy -p paint-core --lib --test document_stroke_outline --locked -- -D warnings`通过。现有起收笔与分页相关回归单独执行并记录于反馈总验收；没有ABI、state或VBR变化。显式入口目前要求干画笔普通像素层，尚未支持的湿混／旧彩色双笔刷／蒙版和已有笔刷来源在起笔前明确拒绝，避免静默变成普通描边。

### 第三阶段：已有笔刷与活动预览

已有笔刷在起笔时保存不可变参数快照，提取整笔覆盖的闭合轮廓，按来源间距沿轮廓排布实际图片笔尖，再叠加来源散布；外／中／内通过轮廓位置与最终带宽裁剪共同实现。来源选择、源笔刷后续修改或删除不改变在途笔触，也不建立预设递归引用。

活动笔触在下一次输入前移除上一版描边预览，再按完整覆盖重绘；分页输入未完成时不发布缺少描边的中间画面，分页完成后才恢复可发布状态。结束笔触沿用同一完整覆盖重绘，因此预览、最终像素和单次撤销一致。

`cargo test -p paint-core --test document_stroke_outline --test document_stroke_outline_existing --test document_stroke_outline_preview --locked`九项通过：既有Document七项保持通过；已有笔刷快照验证图片笔尖、间距、两轴散布及孔洞/分离轮廓，普通与分页结果一致；活动预览验证旧位置无残影、分页完成前禁止发布、结束像素一致及单次撤销。瓦片和包围区域资源失败现在可能在起笔或后续活动预览即发生，测试按首个失败验证整笔回滚且不留下活动历史。

`cargo clippy -p paint-core --lib --test document_stroke_outline --test document_stroke_outline_existing --test document_stroke_outline_preview --locked -- -D warnings`及`cargo fmt --all -- --check`通过。该阶段无ABI、state或VBR变化；未跑全量、设备、跨平台或GPU。


## <a id="brush-stroke-outline-io-validation"></a>整条笔触描边保存交换验收

2026-10-19 Windows。对应[保存交换设计](../../brush/core/brush-stroke-outline-io-design.md)。

state41、VBR 1.0、behavior33和`stroke-outline`能力已接通。默认BrushCatalog仍写state2且不出现`strokeOutline`；启用与关闭的非默认对象都提升state41，state40携带该对象明确拒绝。纯文字VBR明确拒绝描边，ImageBundle保存自身、已有笔刷和纹理来源，manifest写到1.0，并保持完整关闭值与资源引用。

`cargo test -p paint-io --test brush_stroke_outline_exchange --locked`三项通过：自身来源在启用/关闭、state/VBR与真实像素一致；已有图片笔尖的间距、散布、随机翻转及纹理来源在state、VBR和全新资源目录重开后像素一致；f64舍入前的宽度范围、未知字段、未知模型、null和非法组合均拒绝。普通`begin_brush_stroke`直接执行预设描边，不依赖显式参数入口。

相关旧回归38项通过：平滑3、来源8、state6、起收笔8、ImageBundle13。覆盖默认旧字节、state1/2迁移、旧minor、资源身份和取消保存。`cargo test -p paint-io --tests --no-run --locked`编译全部paint-io测试目标；`cargo clippy -p paint-io --lib --test brush_stroke_outline_exchange --locked -- -D warnings`和`cargo fmt --all -- --check`通过。

未运行全量`tools/check.py`、ABI/Qt、跨平台或设备验收。ABI与Qt仍待后续步骤，本阶段不宣称整项描边完成。


## <a id="brush-blend-abi-validation"></a>画笔混合原生入口验收

2026-10-14，ABI1.44，设计见 [brush-blend-abi-design.md](../../brush/core/brush-blend-abi-design.md)。新增16字节PaintBrushBlendDesc及paint_session_begin_prepared_preset_with_blend、PAINT_FEATURE_BRUSH_WRITE_BLEND=549755813888。原Tool/Background/Point DTO布局和所有旧导出签名不变，旧prepared入口显式正常；state12/VBR1.10无改变。

新模式/颜色在函数返回前复制，与准确目录票据一起进入actor；actor等待原票据再应用捕获模式，库销毁和后续修改不改变已提交笔触。错误模式/保留值/大小/对齐/空指针以及非正常擦除组合在排队前拒绝、sequence=0。

```text
cargo test --manifest-path core/Cargo.toml -p paint-ffi --test async_session --test brush_catalog --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked -- -D warnings
cargo run --manifest-path core/Cargo.toml -p paint-api-gen --locked
```

异步35项/目录2项通过，新增prepared_blend验证上述拒绝边界、调用后改模式/颜色、库销毁后的真实Multiply/Screen像素、单条笔触历史与精确撤销重做。原背景捕获测试扩展到新正常入口，与旧有背景入口逐像素相同、均不同于白色默认旧入口，且颜色动态读取捕获两色。既有准确准备/新版草稿/资源生命周期等异步回归通过。

Qt Release完整构建通过，cbindgen生成头严格字节检查通过。C/C++静态/动态ABI smoke四项通过：新DTO大小/偏移/能力，以及从四种链接调用新符号并验证空指针失败清零输出。cargo fmt、clippy及diff检查通过。

本阶段未添加Qt模式下拉、工具偏好或有色底模式预览，当前用户界面仍正常绘画。没有全量tools/check.py、Qt新功能行为、实体设备/跨平台/整体性能或PS逐像素验收；完整用户入口下一阶段接入。双色与自动描边/平滑入口/湿混及ABR完整映射仍待后续。


## <a id="brush-blend-validation"></a>画笔颜色混合内核验收

2026-10-14，设计见 [brush-blend-design.md](../../brush/core/brush-blend-design.md)，无ABI变化；工具栏/原生新入口尚未接入。

27种颜色混合复用现有Rust BlendMode计算，组穿透及非正常擦除/涂抹拒绝。普通像素、灰度蒙版、透明锁分别处理；非正常模式使用整笔贡献与before目标重算，不改变图层appearance。默认正常路径与旧接口保持原行为。溶解按稳定文档坐标/捕获笔触序号取样；下一笔重新混合，历史恢复实际像素。

相关最小验证：

```text
cargo test --manifest-path core/Cargo.toml -p paint-core --test brush_blend --test brush_program --test brush_mask --test brush_opacity --test masks --locked
cargo test --manifest-path core/Cargo.toml -p paint-core --lib brush_smoothing --locked
cargo clippy --manifest-path core/Cargo.toml -p paint-core -p paint-io -p paint-ffi --all-targets --locked -- -D warnings
```

前者27项（新混合6、旧图片5、整笔透明度7、程序笔尖3、蒙版6）通过，平滑7项通过，clippy与fmt/diff检查通过。新测试覆盖：

- 27模式×透明/半透明/不透明目标逐像素参考；Multiply实际加深及ColorDodge提亮，图层appearance保持。
- 整笔密集回擦及不同事件拆分一致，下一笔再次施加、捕获模式/撤销重做；同笔不会重复混合before结果。
- 27模式的透明锁保留alpha位值，27模式的蒙版可见灰度参考。蒙版先保留旧显示灰度转换，再把可见结果转内部隐藏量，不能直接把隐藏量当作颜色。
- 溶解同笔不闪烁/新笔不同、真实历史；非法工具/组模式拒绝、超预算段在写入前拒绝并可取消恢复。
- 图片笔尖、纹理、第二覆盖、逐印章颜色、透明度压力、羽化选区和分页同时开启时，与独立生成的正常整笔颜色贡献对before目标混合逐像素一致；真实分页有page_writes证据。

未运行全量tools/check.py、Qt新功能测试、ABI新增入口或跨平台/实体设备/总体性能/PS逐像素验收。当前开发版没有画笔混合模式下拉，不提前升级ABI或宣称用户入口完成。下一阶段接原生/Qt工具状态、持久化及有色底真实预览；双色复合/自动描边继续后续。


## <a id="brush-color-io-validation"></a>颜色动态IO验收

2026-10-14。state10/VBR1.8/behavior7/color-dynamics接Rust IO，ABI仍1.40，Qt尚未接。设计见 [保存交换](../../brush/core/brush-color-io-design.md)。模型严格字符串linear-hsv-v1，范围在f64检查后转f32，完整seed及关闭参数保持。工具前景/背景不进入预设，测试显式供应相同两色。

实际检查：

- `paint-io --test brush_color_exchange`：5项通过。完整压力/设备/散布/形状/颜色组合state10及VBR1.8还原后连续两笔逐像素一致，完整种子、关闭后配置及真实像素保持；单独颜色配置和整笔/逐印章频率正确还原；旧默认状态原字节保持。模型未知/数字/对象、字段/null/类型/范围/略越界、版本/能力不匹配拒绝。Schema模型/seed/来源基线角色有回归断言，未运行第三方JSON Schema验证器。
- `paint-io --test brush_color_io`：1项通过。启用和关闭配置可保存state10，错误pressure作用域仍拒绝并保持原目录。
- IO相关回归：`brush_shape_exchange` 5、`brush_pressure` 6、`vbr_source` 6、`vbr_image` 4、`vbr` 4通过。来源图片测试新增实际颜色动态和两色工具输入，非空真实像素还原、当前资源/来源身份与完整原ABR字节保持；converter1基线拒绝新对象，旧资源包仍用最低版本。
- `paint-ffi --test brush_source`：7项通过。ABI1.40 package暂拒绝新对象时required=0且caller字节、已有目标保持；既有压力/设备/散布/形状/来源路径不变。检查在import_bundle持久化之前。
- `cargo check --manifest-path core/Cargo.toml -p paint-ffi --all-targets --locked`、三包all-targets clippy（`-D warnings`）和相关Rust格式化通过。最后模型字符串收紧后重跑颜色exchange及IO all-targets clippy通过。

未跑完整 `tools/check.py`，未做Qt构建、实体设备/跨平台/专项性能。本阶段不部署新界面。原生背景传入和Qt入口后续接入，完成后解除临时包边界。运行时随机笔触序号不入格式，不承诺重开接续原序列；线性HSV不宣称PS感知HSV兼容。ABR动态映射、纹理/双笔刷/平滑/湿混与完整格式冻结仍未完成。


## <a id="brush-mask-validation"></a>图片笔尖内核验收

2026-10-13：已完成不可变8位覆盖图及有界 mip、资源快照、保持比例/圆度/方向、旋转矩形外包围盒、双线性/跨 mip 平滑采样。层级与几何按印章编译，像素循环不计算对数；程序笔尖与图片笔尖使用独立 const 路径，保留普通圆笔算法。

相关验证：

- 图片笔尖五项 Rust 测试通过：尺寸/字节验证及 mip 驻留、孔洞/非方形/旋转角点、删除外部引用后的笔触/取消/擦除/历史、选区/蒙版/手指涂抹共用覆盖、旋转矩形输入预算与取消。
- 原程序笔尖3项、蒙版6项、选区10项、涂抹3项回归通过。
- paint-core/paint-ffi/paint-io 全目标 Clippy（-D warnings）通过；FFI 全部测试继续通过，旧 ABI 构造的定义明确引用空图片资源。

日志 `artifacts/brush-mask-*`。这是内核资源阶段，尚未提供图片笔刷 UI、VBR PNG/SHA256 或 ABR 导入，不将其报告为用户已可导入图片笔刷。无 ABI/Qt 行为变化，本模块未重复原生 UI 验证。下一阶段需要持久资源身份与 Rust 库所有权，不能把图片解码和绘画算法移到 QML。


## <a id="brush-tip-validation"></a>程序笔尖第一阶段验收

2026-10-13：已实现 Rust `BrushDefinition` / `BrushProgram`，程序笔尖硬度、圆度、角度、流量、大小/流量压感。画笔/擦除/蒙版/涂抹共用覆盖；旧入口保留默认硬圆像素。新增 ABI 1.25，生成头同步。Qt 预设状态 v2 读取 v1，失败恢复保持原状态；PS 分类面板、真实后台预览、旋转椭圆双线光标。

相关验证：

- `cargo test -p paint-core -p paint-ffi --locked`：核心全部通过；FFI 旧组测试的硬编码版本改为当前常量后，`cargo test -p paint-ffi --locked` 全部通过（24 单元、31 异步、1 回调测试）。
- `cargo clippy -p paint-core -p paint-ffi --all-targets --locked -- -D warnings` 通过。
- Release Qt 构建通过，生成头字节检查通过；四项相关 Qt 测试通过：新笔尖像素/光标/保存/真实预览、旧预设/迟到预览、画笔橡皮共用与独立大小、跨窗口设置/后台预览。无 QML 警告，原生 Windows 截图检查通过。
- C/C++ 静态/动态四项 ABI smoke 通过。

日志在忽略的 `artifacts/brush-tip-*`。这是相关模块验收，不表示本轮运行了完整 `tools/check.py`。VBR/ABR、图片笔尖、散布、纹理、稳定器、整笔不透明度、湿混及额外全局光标设置尚未完成。
