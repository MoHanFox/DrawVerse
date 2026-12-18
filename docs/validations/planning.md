# 整体与阶段验收汇总

本文合并自原 `docs/validations/planning/` 下的 6 篇验收记录，保留各文档原有结论、证据与日期；按最近提交时间倒序排列，章节锚点为原文件名（去掉 `.md`），链接已更新至合并后的位置。

## 目录

- [原始清单与 UI 回归统一修复验收](#2026-10-21-remaining-fixes-validation)
- [2026-10-20 分项修复验收](#2026-10-20-bugfix-validation)
- [用户反馈分步执行记录](#brush-feedback-execution-validation)
- [统一笔刷系统验收计划](#brush-system-validation)
- [遗留功能修复验收（2026-10-11）](#deepseek-recovery-validation)
- [第一轮验证记录](#validation)


## <a id="2026-10-21-remaining-fixes-validation"></a>原始清单与 UI 回归统一修复验收

### H1：多类长任务共享结果历史

自由变换、整图翻转、栅格化、油漆桶接入PagePool结果引用，保持选区、置入源及原始瓦片身份；未托管/跨池或元数据超预算回退原编码。选区按实际内存计账。核心结果六项/历史五项/直接跳转三项/进度一项/公开变换七项/原生三项，软件和D3D11各九行真实Qt回归、四ABI/严格Clippy/格式/生成头/完整Release通过。75MiB固定样本热物化中位275.930→0.129ms，未包含界面显示或冷IO；标准drawverse.exe更新于17:16，ABI1.75/state45保持。详见[历史验收](document.md#2026-10-21长任务共享结果历史扩展)。H1仍保留冷读取时延、液化会话字段及完整8K/16K验收；T2复杂回退、M1持续手感、P1首次QML/资源准备继续待办。

2026-10-21。[范围及当前状态](../planning/2026-10-21-remaining-fixes-design.md)。

### 建立清单

逐项对照用户《新建 文本文档 (4).txt》、实现设计及验收，区分已完成、部分优化、只完成算子和未归因回归。U1–U4 的原失败见 welcome-workspace-validation，U2 独立复核仍失败，见 collapsed-panel-flyout-merge-validation。未把这些失败归类为既有问题。

本提交仅建立追踪入口，无运行时修改；未宣称上述待办已完成。后续在这里追加每项根因、改动、验证及限制。

### U3：快捷键列表旧断言

根因是测试仍要求早期26条，当前35条包含图层复制/粘贴、复制、合并、成组、删除、全选/取消/反选、移动工具九项。核对Main快捷键后，测试验证九项名称与键位、所有行三列非空及名称唯一、模型与实际行数一致，保留渲染像素和打开/关闭验证；没有删除产品快捷键迁就旧断言。

软件和D3D11下 `editMenuOpensKeyboardShortcutList` 各通过（含初始化清理3 passed），零QML警告。日志 artifacts/remaining-u3-{software,d3d11}.txt。Release/全部Qt及四ABI目标构建通过，生成头一致；无生产代码或ABI变化。其余待办保持。

### U2：异步图层面板创建

PanelContent异步创建LayersPanel期间，自定义属性尚未全部就绪；LayerLock内部Connections提前连接selected/kind时收到不存在信号警告，Instantiator的菜单项提前读取selected.mask。锁图标改为控件自身的属性变更处理，图标尚未创建时不请求绘画；菜单在selected尚未就绪时禁用。没有屏蔽Connections警告或改成同步加载。

`panelTabsRetractWithoutExpandingRailsAndKeepSharedPresentation` 在软件和D3D11通过，原7条QML警告消失，保留所有折叠、跨窗口、源栏状态断言；日志 artifacts/remaining-ui-probe.txt、remaining-u2-d3d11.txt。Release与Qt目标构建通过，ABI/state不变。退出仍有4个异步创建对象诊断，由U5继续跟踪；没有把该诊断称为已解决。

### U4 窄笔刷设置面板（2026-10-21）

方向盘固定横排的最小宽度使左列设置超宽，大小输入框点击落入画布。BrushTipShapeControl 在宽度小于220px时改为纵排；ScrollView 最小/隐式宽度为0，由外部面板分配，消除独立创建时的内容宽度循环。标准预览固定大小/不透明度，旧测试改验此契约；不同预设各自保留参数，切换默认压力圆笔验12px半径，再切回细线笔验20px半径。

原 `brushLibrarySettingsAndEnginePreviewsShareSelectionAcrossWindows` 在软件与D3D11各通过一次，保留真实40px输入、跨窗选中同步、标准预览/间距变化、实际透明像素、单历史及保存重开验证。日志：`artifacts/pixel-slider-ui-software.txt` / `artifacts/pixel-slider-ui-d3d11.txt`。方向盘两项软件通过；D3D11随S1最终共享回归记录。完整Release构建通过。

同批附加的旧液化事务用例软件通过、D3D11在3953行等待CPU frameRevision失败；未删除断言或标记通过，GPU常驻显示路径不保证逐笔CPU图像，该用例仍需专门分析。U1/U5及算法剩余项目保持待办。

### O1 新描边可操作链路

核心按实际主体印章复刻四通道max差集；Qt删除旧算法选择及独立建路径调度，接入允许溢出、实际笔触与预览、state45/VBR37及旧设置迁移。核心新5/旧11/内部3、IO7、原生1、Qt workflow软件/D3D11各8行、UiTests各3项、四ABI、严格Clippy/格式及Release通过。详见[描边验收](brush/core.md#brush-stroke-replay-outline-validation)。原生旧Path/Sdf仍为兼容/参考执行保留，不将O1的“删除旧算法代码”标为完成；T1/T2/M1/H1/P1及U1/U5仍待。

### S1 大范围像素滑条

共用有符号对数坐标与指数反函数，跨度≥512px时启用，保留1px加减与精确输入。软件/D3D11各7项通过，含真实输入/鼠标/键盘及笔刷、液化模型双向同步；Release构建通过。详见[设计](../interface/pixel-slider-exponential-design.md)与[验收](interface.md#pixel-slider-exponential-validation)。U4共享方向盘两项D3D11也通过。U5透明交换链提示在3行真实拖放仍存在，默认alpha缓冲配置并未消除提示，因此撤回该无效候选，不称其修复。

### O1 旧原生执行清理完成

删除Path/SDF实际执行、缓存和核心选择接口；旧格式只在IO严格解析，绑定时产出Replay，规范目录写回state45。核心19、纯算子7、IO新旧迁移7/共享24、原生三模型1、软件/D3D11工作流各6行及UI各3、四ABI、严格Clippy/格式/生成头与Release均通过。旧主程序正在运行而链接失败，保留用户进程，新产物为 `build/qt/bin/Release/drawverse-next.exe`。详见描边验收末节；O1标完成，其余T1/T2/M1/H1/P1、U1/U5仍待。

### T1 普通根层局部选区常驻预览

一次捕获原始选中像素/余像素，原位保持精确原图；持续变换只改CPU几何并由Qt GPU显示，确认按原始完整源生成结果。支持像素半透明、羽化及图层偏移；图层属性opacity/fill非1、自身蒙版、组内/多目标仍归T2。核心12/公开7/原生2、软件/D3D11各10行及硬件Warp独立复跑3次、四ABI/Clippy/格式/生成头/Release通过。

4096×2160约256px套索六次Warp核心中位334.561→1.556ms，最终摘要相同；确认从0.319→61.887ms，因为取样转移到确认阶段。该计时不含真实显示/首次资产，不能写成交互时延。截图夹具的ready生命周期和历史深度作用域两次失败均已定位改正，未删产品行为断言。详细证据和限制见[变换验收末节](tools.md#transform-resident-preview-validation)。新Release程序仍为drawverse-next.exe。T2、M1/H1/P1、U1/U5与实体持续性能继续待办。

### U6 文件成功文字残留

移除通用“文件操作完成”，文件成功清空旧通知，失败与保存关闭保护保持。白底/透明真实新建直接关闭、实际保存ORA再关闭、打开不存在文件报错，软件/D3D11各2行通过；Release构建通过。D3D11退出仍有1个异步对象诊断，继续归U5。见[欢迎页验收末节](interface.md#welcome-workspace-validation)。

### T2 第一项：组内完整普通目标

移动和变换共用可消去祖先分割，变换覆盖不可变原层时保留显示parent；两级Normal/PassThrough祖先、链接蒙版、半透明目标及静态兄弟可常驻，真实结构不改。核心变换13/公开7/共享移动3/液化3、原生3、Qt复合变换软件/D3D11各7行及共享移动7/4K选区2通过；硬件焦点混合批次未能激活窗口，独立同例通过，原失败保留。四ABI、严格Clippy/格式/生成头/Release通过。

2000px带灰度链接蒙版、两级Normal组的六次Warp核心中位18335.863→5.087ms，确认355.272→3231.376ms，最终摘要相同；不含首次资产或UI显示。标准 `build/qt/bin/Release/drawverse.exe` 已可写且更新。详见[变换验收末节](tools.md#transform-resident-preview-validation)。固定/祖先蒙版、非连续等T2剩余项及M1/H1/P1、U1/U5保持待办。


### U5：隐藏窗口孵化和浮窗透明 surface

PanelContent 检查真实窗口可见与客户端关闭状态；卸载仍在 Loading 的内容时先完成已启动的 deferred 控件，再卸载。LayersPanel 自身完成后才填充子委托，浮动列展开/折叠保持透明 surface。软件及D3D11的欢迎生命周期、白底/透明保存关闭、原生拖动合并三来源共各6行通过；显式检查关闭后的Loader不激活，并将残留创建/cancel/alpha诊断作为测试失败，零上述诊断。完整Release通过，标准drawverse.exe已更新。见欢迎页验收及 artifacts/batch-workflow-{software,d3d11}.txt；U1与原始性能项目继续推进。


### T2：组内局部选区常驻

两级Normal/PassThrough下的局部套索接入共享祖先显示分割，核心预览14/公开7/共享移动3/液化3、软件与D3D11各5行4K实际预览通过；六种确认插值、历史/取消及晚启用与CPU一致。固定4K六次Warp中位345.593→1.528ms，最终摘要一致，仅核心计时；完整Release/四ABI/严格Clippy/格式与生成头通过。详见变换验收末节，固定/祖先蒙版、非连续等复杂T2范围及首次资产持续时延仍待。


### U1：浮动画布跨窗口纹理源解绑

先纠正原回归对Ctrl+Y的旧假设并等待真实缩放终值，以实际静止中键停止惯性；继而D3D11复现跨窗ShaderEffectSource仍持有旧窗口，画布标签激活后留在主窗口。CanvasPane先隐藏解绑、再重设parent，完整工作流软件及D3D11均通过；原有鼠标/像素/撤销重做/手写笔/窗口身份和关闭保护断言保持。日志canvas-window-{software,d3d11}.txt，有两条测试故意发送窗外捕获鼠标的QtTest提示，未屏蔽；GPU窗口归属诊断消失。首开图层异步软件/硬件心跳20/27ms，原80层测试通过。Release已更新，详见欢迎页验收。


### P1：state45 等价目录误判修复

等价比较上界44与已支持45不一致，导致原生回传及文档间偏好反复完整恢复。补齐45，保留46/非法低版本拒绝与真实参数变更恢复。确定性回归软件/D3D11各通过；真实489项约2MB目录，两后端各80次选择的本地/双文档/跨工具隔离通过，双文档目录重建16→0，热轮GUI最大间隔16/23ms，双文档17/18ms。首轮仍374/367ms，冷restore168/179ms，不能标P1全完成。Release已更新；证据与计时限制见笔刷切换延迟验收。

### U5 补充收尾与批量共享回归

额外原分类双击回归发现直接销毁仍遗留2个创建计数（artifacts/batch-panels-software.txt），已在 PanelContent.Component.onDestruction 完成 Loading 后卸载。原测试增加 failOnWarning，不屏蔽或等待：最终软件与D3D11各2项（快速收起分类、跨窗共享笔刷设置）通过，欢迎生命周期/白底透明关闭/原生拖动三来源/state45等价目录各7行通过，无残留/cancel/alpha或QML警告。日志 artifacts/panel-destroy-final-{software,d3d11}.txt 与 panel-destroy-shared-{software,d3d11}.txt。

共享复合移动与变换回归两后端各14行通过（artifacts/batch-shared-transform-{software,d3d11}.txt）。最终完整Release与生成头检查通过，标准 build/qt/bin/Release/drawverse.exe 更新于2026-10-21 14:32。未跑全量check、跨平台或实体持续输入；T2复杂回退、M1/H1及P1冷准备继续保留待办。

### P1 启动配置准备移出GUI

完整Qt校验及快照编码移入BackendWorker，传递无QObject的不可变结果，发布前拒绝陈旧共享偏好、关闭后丢弃，非法候选保留现状。新跨线程配置/工具/颜色/光标/失败原子性及共享工作流各11行、UI各3项在软件/D3D11通过；完整Release/生成头通过。489项完整同步恢复187/178ms，已准备配置GUI应用0.171/0.177ms，首轮其他首次显示心跳仍469/361ms，P1只更新部分完成。证据与撤回异步面板候选见笔刷切换验收末节；ABI/state保持。

### 2026-10-21 液化会话位移场历史分块读写

会话字段每块改为4KiB有界读写，保持原小端浮点编码、完整校验和及两侧有限/范围校验。读取仅为需要恢复的一侧分配位移数组，未使用的一侧仍逐值校验。不是字段引用历史迁移，也没有新增无预算缓存。

- 核心液化单元16通过/2手工项忽略、公开液化11通过/1忽略；新增逐位字节兼容、截断/非法浮点与有效校验和但未使用侧损坏的原子回滚测试。
- 显式Release字段负载：64块、每个检查点前后共4MiB、4检查点、五次中位数。六次直接跳转累计跨20条：内存174.236→109.497ms，磁盘后备274.228→174.277ms；单检查点提交内存6.743→5.938ms、磁盘17.187→17.591ms，磁盘写入基本持平。磁盘处于OS热缓存，且只测字段处理，不代表UI、完整像素重采样或物理冷盘速度。
- 原生液化1、软件Qt液化发布/事务2及直接历史1通过；D3D11液化发布/常驻网格2及直接历史1通过。D3D11事务用例在3955行等待focus模式像素帧修订失败，两次复现；旧build/qt的改动前程序同项同位置也失败，记录为既有问题，不能称该项通过。
- 四ABI、paint-core/paint-ffi所有目标严格Clippy、fmt、完整Release及Debug应用构建通过。标准输出build/bin/Release/drawverse.exe；ABI1.75/state45不变。

日志：artifacts/liquify-fields-{before,after,core,public,native,clippy,abi}.txt及对应ui/workflow/build日志。未验收完整8K/16K、冷盘或实体持续交互。套索液化、翻转历史、结束编辑焦点及变换首次资源准备按用户新增问题继续处理。

### 2026-10-21 编辑结束快捷键恢复

用户报告结束液化/变换仍需点击画布。新增editingCompletionRestoresShortcuts在实际选项控件持有焦点、另一原生窗口激活时结束会话，旧代码transform-cancel-main稳定失败于宿主未激活。修复保留待恢复标记，等busy/窗口/可见状态满足后完成焦点恢复。

最终用例实际修改变换几何或液化像素后，通过选项确定/取消，主窗口/浮动文档共8行；结束后不调用focus辅助、不点击画布，直接E/B/M均成功。软件及D3D11各8行与欢迎页文档生命周期1行通过，零QML警告。日志artifacts/edit-focus-before.txt及edit-focus-final-{software,d3d11}.txt。完整标准Release构建通过，build/bin/Release/drawverse.exe更新；ABI1.75/state45保持。本项不宣称其他性能问题已完成。

### 2026-10-21 首拖CPU代理准备提前至进入工具

新增Actor回归确认：带羽化套索的BEGIN完成前，真实拖动sourceId的资产已缓存，和初始精确图sourceId不同；首次UPDATE直接返回同一Arc字节身份，三次初始/变形往返均复用两套，CANCEL清空。该回归1项、核心变换预览14项、paint-core/paint-ffi所有目标严格Clippy及fmt通过。

实际4K Qt套索affine/Warp及两级Normal/PassThrough五行、原工具完成快捷键一行，软件/D3D11各6行通过，含静止余像素、纹理身份、取消及文档历史。完整标准Release/生成头、四ABI通过，输出build/bin/Release/drawverse.exe。日志artifacts/transform-preparation-{actor,core,clippy,software,d3d11,abi,build}.txt。

没有将缓存命中或核心计时称为首拖端到端延迟；Qt显卡纹理首上传、复杂CPU回退及实体持续性能仍需验收。ABI1.75/state45保持。

### 2026-10-21 翻转名称及共享冷页历史恢复

图像菜单及自由变换纯水平/垂直反射分别记录kind39/40和中文名称，局部历史按相邻确认几何、永久历史按初末几何判断；复合变化保持自由变换。ABI1.76添加常量，DTO及state45/VBR不变，Qt最低1.76。

共享Inline/Paged历史先按Tile身份去重，冷页仅校验原编码checksum，不解码、不触碰LRU；恢复只换不可变引用，显示时再按需读取。保持两侧错误校验与失败原子性。新测试验证同一冷页在before/after只验证一次、验证不加载/淘汰像素、后续实际读取和损坏拒绝。既有桶历史失败测试仍注入不再使用的独立编码写入，改为1块驻留时注入真实PagePool写失败，像素/修订/历史回滚及恢复undo/redo保持。

固定1024密集图、256瓦片、驻留16、5次中位数，六次历史往返核心368.722→214.985ms。磁盘后备处于OS热缓存，仍有完整校验IO，不含GUI/显示或冷盘时间，不承诺任意大图瞬时切换。日志artifacts/flip-history-{before,after}.txt。

Release核心单元192通过、4手工项忽略、1项耗时mix测试过滤；公开paging3/history_storage3/transform7/liquify11通过（液化1既有手工项忽略），原生整图翻转及变换各1，严格Clippy/fmt/生成头通过。实际Qt图像/自由变换×水平/垂直四行，均反复直接历史恢复精确像素；4K选区变换五行及结束工具快捷键一行，软件/D3D11各10行通过。四ABI及完整标准Release通过，build/bin/Release/drawverse.exe更新。

首次Debug宽范围单元运行发现上述旧桶断言及新冷页测试在把受损页读热后的测试顺序错误；均修正并在Release回归通过。Debug耗时mix用例主动停止，未称全量通过。最终日志artifacts/flip-history-core-release.txt、flip-history-public.txt、flip-history-native.txt、flip-history-transform-native.txt、flip-history-final-{software,d3d11}.txt、flip-history-abi.txt及final-build/clippy/header-check。未跑跨平台、实体连续时延及16K整图。

### 2026-10-21 套索液化粘滞

兼容普通根层选区液化不再逐输入物化像素，CPU按行覆盖/场更新、Qt GPU目标坐标遮罩混合恒等与变形源；确认完整采样。新增ABI1.77的focus bit2/kind2，DTO/state45不变。核心12组合、选区行采样3、公开液化11及原生2通过；Qt硬/羽化套索软件/D3D11各2行，验证选区外保护、源/遮罩身份、局部历史、取消/确认与文档历史；既有D3D11无选区2000/15000px亦通过。

固定2048×1536套索六输入核心像素1441.085→网格17.376ms，最终摘要一致，不含资产准备/首次上传/显示/确认。四ABI、严格Clippy/fmt/生成头、完整标准Release通过。复杂图层/软件回退、2048代理与极窄选区粗场边界仍在；详见液化常驻预览验收末节。首次GPU资产和实体持续性能仍列待办，不能称整份清单全部完成。

### 2026-10-21 变换两套GPU资产预热

T3继续：ABI1.78 kind3预读取备用静态源，Qt后台一次创建两套QImage，渲染线程按窗口/sourceId共享纹理并在进入后的首次网格渲染提交两套上传。4K套索硬件五行确认首拖前各一次，首拖/两轮原位往返/连续更新后不新增，QImage身份复用；实际像素/羽化/取消/历史保持。原生3/Actor1、软件共享14行/D3D11共享16行、两后端快捷键及欢迎关闭各9行、四ABI/严格Clippy/fmt/生成头/完整Release通过。辅助上下层Loader在会话结束销毁，注册表无GPU强引用。

详见变换预览验收末节及transform-gpu-preparation日志。标准build/bin/Release/drawverse.exe更新；state45保持。入口首个真实渲染帧前的极早输入、驱动冷编译及实体端到端仍待，不能以上传次数冒充帧耗时；T2/M1/H1/P1/L1复杂边界保持待办。

### 2026-10-21 组内普通层液化常驻

L1扩大到可消去Normal/PassThrough祖先的组内普通层，有/无选区共用现有常驻网格与mask协议。私有显示上下文复用移动/变换逻辑，真实parent及最终采样不变。核心4项包含36组合的最终逐瓦片等价及7类回退，公开液化11/变换14/原生mask1通过；实际2K Qt软件/D3D11各5行，覆盖根层硬/羽化、两种两级祖先及祖先蒙版回退，局部/文档历史与选区外保护正确。已有硬件无选区15000px、四ABI/Clippy/fmt/头及完整标准Release通过。

初次软件根层撤销抓图一次失败，独立通过后将断言改为等待真实像素匹配、同容差和超时，最终整批通过；错误模块过滤的0项不作证据。详见liquify-resident-preview验收末节及liquify-nested日志。ABI1.78/state45保持，自身/祖先蒙版、半透明祖先等仍回退；复杂T2/M1/H1/P1及L1边界/实体持续性能未结项。

### 2026-10-21 复杂移动只合成所需显示坐标

M1继续：固定/祖先蒙版等CPU回退按实际预览坐标合成，与普通行共用完整组/蒙版/剪贴/PassThrough及混合规则；每层不再合成并丢弃相邻采样点之间的源像素，冷瓦片按需读取。共享Rust入口 `read_sampled_row` 可供其他代理复用，当前仅接复杂移动。

3项核心新回归、paint-render全部23项、共享定向28项、原生2项通过；4K密集层及有效固定自身/祖先蒙版的真实鼠标移动、取消、确认、完整帧恢复及undo/redo，连同原七类移动软件/D3D11各11行通过。严格Clippy/fmt/生成头、四ABI及标准完整Release通过。4K基准46.208→20.461ms、2000px48.657→32.193ms，仅CPU帧合成；首次资源、冷IO/深组和实体持续延迟仍待。ABI1.78/state45不变，输出build/bin/Release/drawverse.exe；详见layer-move-bounded-fallback验收末节及move-sparse日志。

### 手绘笔异常离开与变换面板（2026-10-21）

- `CanvasItem` 对 TabletLeaveProximity 结束已接受笔触一次，停止液化 timer，释放 pen-owned 移动/导航/选区手势；鼠标失抓同样清掉 tablet 标志。绘画 TabletPress 与鼠标保持一致，主动取得画布焦点。
- Main 将 liquifying（仅液化隐藏）与 editing（两工具操作锁）分开。自由变换保留浮面板和其他文档窗，文件操作守卫显示正确工具名，结束只清自己的编辑守卫文字，真实文件失败保持；状态栏明确显示当前液化/自由变换。
- 新真实窗口用例 `tabletProximityLossEndsStrokeAndEditingRemainsUsable` 两行：刷/液化 press+move 后不发 release 直接 proximity loss，确认 drawing/busy 结束，迟到 release 后再次起笔/收笔可用，编辑可开始/取消，最后图像可抓取。`transformKeepsFloatingPanelsAndUsesCorrectFileGuard` 验证实际浮动笔刷面板在变换保留、液化隐藏/恢复、正确状态栏与清空提示。复用原 `finishingEditRestoresCanvasShortcutsWithoutAClick`。
- 软件与 D3D11 各 6 行（含 init/cleanup）通过，无 QML 诊断；日志 `artifacts/tablet-interaction-final-{software,d3d11}.txt`。完整 Release/生成头构建通过，日志 `artifacts/tablet-interaction-release.txt`，产物 `build/bin/Release/drawverse.exe`。无 Rust/ABI/state 改动。
- 限制：输入为真实窗口上注入的 QTabletEvent，未声称实体驱动压感已通过；未定位所有“命令继续但图像不刷”的原因，I3/I6及 I1/I2/I5 与 P1/H1/T2 继续跟踪。

### Windows Ink 关闭后的 WinTab 输入接入（2026-10-21）

- 启动后、创建任何应用窗口前初始化 Qt 的 `QNativeInterface::Private::QWindowsApplication`。自动默认尝试 WinTab，读取 `isWinTabEnabled()` 判定实际打开成功，未成功回到 Windows Ink。不能只信 `setWinTabEnabled()` 返回值：Qt 6.8.3 `initTablet()` 在 create 返回空时仍可返回 true。
- 首选项→偏好新增自动/Windows Ink/WinTab 与实际当前后端，选项写入同一个 INI `input/tabletApi`，重启生效。非法值拒绝写入；异常旧值按自动处理。不会在进行中的笔触切换驱动后端，也不会伪造鼠标压力。
- 平台私有 API 限定于 `platform/TabletInput.cpp`，Windows 目标链接与所用 Qt 配套的 GuiPrivate，其他平台不调用 Windows API。升级 Qt 时需重新构建此适配层。
- 源码依据：Qt v6.8.3 `src/plugins/platforms/windows/qwindowsapplication.cpp`（`setWinTabEnabled/isWinTabEnabled`）、`qwindowscontext.cpp`（`initTablet`）、`qwindowstabletsupport.cpp`（打开驱动并注册带压力能力的设备）。检查副本保存在 `artifacts/qt-6.8.3-*.cpp`，未复制进产品。
- 新用例覆盖三种请求×有/无驱动六组合（包括“初始化返回 true 但实际未启用”的情况）、真实 Qt native interface 手动 Ink 与自动初始化、真实 QML 首选项选择及落盘/非法值。此机器实际自动后端为 `wintab`；软件/D3D11各7行（含既有异常笔触/编辑焦点/浮窗与init/cleanup）通过。日志 `artifacts/tablet-backend-final-{software,d3d11}.txt`。
- 完整 Release及生成头通过：`artifacts/tablet-backend-release.txt`；追加 Qt 用例构建 `tablet-backend-final-test-build.txt`。真实应用 D3D11 `--preview` 正常退出并生成 `artifacts/tablet-backend-startup.png`。最终产物 `build/bin/Release/drawverse.exe`。无 Rust/ABI/state变化。
- 实体驱动关闭 Ink 后的连续压力曲线、倾斜/橡皮翻面及重复输入还需设备验证；初始化成功不等于实机压感验收完成。首次误在测试新二进制链接前运行得到 unknown-function，已在最终链接完成后重跑上述两后端通过，未计作有效验收。


### 选区删除与复制（2026-10-22）

- 核心新增3项：12组羽化/反选/负偏移的逐像素复制与清除、撤销重做；低预算/锁定/无覆盖不改变文档；组附带蒙版保持与置入源撤销身份恢复。原层操作/选区/蒙版/组共28项通过。日志 `artifacts/selection-pixels-core-final.txt`、`selection-pixels-shared-core.txt`。
- 新原生异步测试验证选区门禁、剪贴板结果、单历史/保留图层与粘贴后像素，日志 `selection-pixels-native.txt`。无选区失败使用独立会话，避免既有 sticky last_error_status 干扰后续成功断言。
- 实际 Main 窗口以 Ctrl+C 复制选中红点并粘贴到独立文档，验证另一未选红点不复制；Delete 后原层ID/数量与选区保留、另一红点不变、历史为清除选区内容、undo/redo像素恢复。软件/D3D11各7行，含原编辑结束焦点、笔丢release两行与变换浮面板；`selection-pixels-{software,d3d11}.txt`。
- 初次真实界面回归暴露新增历史名称未同步图标列表的越界崩溃；已补齐 eraser 图标且 known 同时检查两列表长度，随后两后端均通过。未屏蔽失败或删除像素断言。
- 四ABI、严格Clippy、fmt与生成头/完整Release通过，`selection-pixels-abi.txt`、`selection-pixels-clippy.txt`、`selection-pixels-release.txt`。标准产物 `build/bin/Release/drawverse.exe`，ABI1.79/state45保持。未验收8K/16K连续大图交互或实体手绘板；P1/H1/T2与I3/I6剩余原因继续跟踪。


### 编辑结束原生笔事件补验（2026-10-22）

`finishingEditRestoresCanvasShortcutsWithoutAClick` 增加 mouse/pen 两行：两工具×确定/取消，笔通过 Qt QWindowSystemInterface 的平台事件队列（含真实 Qt 鼠标后备），不直接调用按钮或退出接口；结束后直接E/B/右括号。软件新两行与D3D11新两行连同异常离笔/浮面板通过，日志 `pen-finish-{software,d3d11}.txt`。测试初次把逻辑坐标传给要求原生坐标的QWS接口而点偏，改用配套QHighDpi转换后通过，未更改产品交互；直接sendEvent不经过QtGui后备，不作为按钮验收依据。测试目标显式链接配套GuiPrivate，产品ABI/state无变化。仍为注入输入，不能替代实体板在Ink关闭后的持续压力/焦点验收，I3/I6实体复现仍保持。

### 液化会话字段引用（2026-10-22）

H1已接预算内不可变字段引用，超预算保留完整编码/校验及磁盘后备；引用与磁盘两条路径实际像素/重建/分支一致，核心23/公开11/原生1、软件四项与D3D11五项、四ABI/Clippy/fmt/头/完整Release通过。64字段块六次跳转核心160.736→0.044ms，仅字段处理非UI/冷盘。细节和日志见长任务资源预算验收末节，输出build/bin/Release，ABI1.79/state45保持；真实冷盘、复杂变换与实体输入未结项。

### 液化历史单份候选（2026-10-22）

跨多步恢复不再逐条复制完整字段/瓦片表和更新dirty；共享LocalStep恢复，所有读取校验成功后一次发布和移动游标。核心24/公开11/原生1、软件四项/D3D11五项、严格Clippy/fmt/头/完整Release/四ABI通过，新增实际CanvasItem六次跳转画面对比一致。2048键/32步稀疏字段六跳核心5.146→0.198ms，磁盘后备基本持平；详见长任务预算验收末节。H1冷IO/T2/P1与实体持续性能仍待，标准build/bin/Release更新，ABI1.79/state45保持。


### 2026-10-22 三工具恒等覆盖蒙版预览

T2/M1/L1继续缩小回退范围：空蒙版和opacity=0蒙版共用常驻源判断，涵盖自身/固定/可消去祖先及选区。72核心组合三图可读、最终像素/历史与CPU一致，取消不改文档；有效覆盖、隐藏有内容及fill=0继续保守回退。新增私有快照过滤，修复首次硬件回归发现的无owner空蒙版问题。软件和D3D11各24行实际工作流、共享核心31/公开18/原生5、四ABI/严格Clippy/fmt/头/完整Release通过，build/bin/Release更新。详见[验收](tools.md#2026-10-22-空蒙版及零不透明度蒙版共用预览)。不将此项记为复杂蒙版、首次资产、冷盘或实体输入全结项，ABI/state保持。


### 2026-10-22 复杂变换CPU采样热点

T2共享SourceSampler使用64固定轮换槽与上次瓦片直接寻址，缺失瓦片保留逐点隐式底色，保持原私有副本预算与页释放。独立像素/淘汰/读取失败/单页驻留三项及相关核心24/公开7/原生4通过；同一1024px两次更新核心耗时减少38.8–56.2%，四种结果摘要相同，非UI时延。软件和D3D11各22行实际工作流（含新增4K有效固定自身/祖先蒙版回退）、四ABI/严格Clippy/fmt/头/完整Release通过，标准build/bin/Release更新。详见[验收](tools.md#2026-10-22-复杂变换cpu采样瓦片寻址)。有效蒙版仍CPU物化，T2与M1/P1/H1/实体输入未全结项，ABI/state保持。


### 2026-10-22 移动清晰纹理与工具/目标预热

M1撤销 `e5b8f19` 的512px三纹理降级，`image/below/above` 恢复按视口物理密度稀疏采样、最高2048px，空切片允许1×1；CPU复杂回退同样移除512px上限。切换移动工具或目标图层后，ABI1.80后台准备不可变源与三图包，结果按request ID、generation、revision和目标图层ID失效。预排完成后首拖只改四顶点并复用同源纹理；未完成时保留完整帧并立即接收输入，不显示模糊移动纹理，也不阻塞GUI。

原生资产中心像素、目标集合/revision失效和BEGIN同源消费通过；软件、D3D11完整变换套件各69/69、D3D11 2倍DPI首拖及四ABI通过。真实Qt覆盖选择工具后直接拖动、预排未完成首拖、取消、预热后首拖、组/链接蒙版/连续多选、上传计数、同源cacheKey、最终完整视口、单历史/undo。严格Clippy/fmt/生成头/完整Release输出build/bin/Release通过；预热/抓图计时均不是实体端到端输入延迟。ABI1.80/state45/VBR保持，无新增GPU计算；M1冷页、任意深组及持续体验仍待。


## <a id="2026-10-20-bugfix-validation"></a>2026-10-20 分项修复验收

对应[问题清单与设计](../planning/2026-10-20-bugfix-design.md)。在 master 按项提交并推送；以下只记录实际完成的项。

### 追加：编辑结束后的快捷键焦点

CanvasPane 在自身液化/变换状态关闭后延后一轮恢复可见、启用、活动窗口内画布焦点，避免被隐藏的选项栏按钮继续持有焦点。会话仍开启时不触发，未主动激活其他窗口。

- `qt_transform_tests::finishingEditRestoresCanvasShortcutsWithoutAClick`：主窗口实际装配，液化/变换各确认和取消四种路径，先让选项栏按钮持有焦点再真实点击，结束后不点画布，E/B 和方括号快捷键均通过。
- `emptyTransformAndCancelPublishClosedState`：空内容开始失败、取消与 Esc 旧回归通过。
- Windows 软件后端两项通过；`drawverse`、变换/选区/工作流测试目标 Release 构建通过、生成头检查通过。构建其他测试目标不代表运行其全部测试。产物 `build/qt/bin/Release`。
- 无 ABI、文件格式或计算路径变化；未跑全量、跨平台、实体输入和多浮窗持续交互测试。

### 严重 1：自由变换退出

- 修复 Qt 漏发 active 关闭与 busy 结束通知；空图层开始失败后也恢复界面。
- 回归：qt_transform_tests::emptyTransformAndCancelPublishClosedState，覆盖空图层、取消、实际 Escape、QML 覆盖层和历史不增长。
- Windows Release 输出：build/qt/bin/Release。
- 不代表全量、跨平台或实体连续拖动验收。

### 普通 1：初始背景乱码

- 白色新文档的背景名称从错误编码字面量恢复为“背景”。不改用户已有文档名称。
- paint-core masks 的 initial_white_background_has_readable_name_without_allocating_pixels 通过；验证 4096×2160 名称、白底、零瓦片和零修订。
- Release 随本批验收构建更新到指定目录。

### 普通 18：变换交叉/退化拖动

- Qt 仅静默处理原生校验返回的交叉/退化 UPDATE，不采用无效控制点，其他错误保留。
- Windows Release Qt：invalidIntermediateTransformKeepsLastGeometryAndRecovers 通过；退化、交叉两种输入后控制点不变且无错误通知，后续有效移动和取消正常。
- 同跑 emptyTransformAndCancelPublishClosedState 通过，保留会话期间修订通知。

### 普通 20：微小套索

- 有限的重复/共线路径在 Qt 提交前成为无操作，保留既有选区、修订与历史，不弹错误。
- Windows Release Qt：degenerateLassoIsANoopAndSelfIntersectionStillWorks 通过，覆盖自由/多边形套索各三种退化路径，并验证零有向面积的自交套索仍可正常提交。

### 普通 14：变换紧凑菜单

- 右键菜单切换为项目共用 GlassMenu / GlassMenuItem。
- Windows Release Qt：emptyTransformAndCancelPublishClosedState 通过；实际取消菜单行高度不超过 32、padding 为 6，触发菜单取消及 Escape 均关闭覆盖层。

### 性能 3–5，第一步：导航不重建复杂选区

- 画布向 SelectionOverlay 提供明确文档尺寸；缩放与平移只更新显示，不重建布尔路径。
- Windows Release qt_selection_tests 六项（含初始化/清理）通过。4096×2160、48 条纵横交织矩形选区，100 次 zoom/rect 更新约 0.013ms，pathChanged 为零、路径保持，文档尺寸改变后才重新裁剪。此数值只含属性和几何更新，不含窗口渲染延迟。
- 原灰度边缘/对角岛/四组合、复杂蒙版边界、4096 点套索和裁剪回归通过。
- 复杂蚂蚁线逐帧绘制、AA 判断和实体导航体验仍待后续专项，不将本项扩大为所有选区性能已解决。

### 普通 7：大目录多选保持

- 只在原生目录同步路径保留仍存在的笔刷/组选择；常规文件 restore 仍恢复活动预设。
- Windows Release qt_workflow_tests::nativeCatalogRefreshPreservesLargeLibraryMultiSelection 通过；400 个合法预设加组，参数同步后两笔刷和一组仍被选中、活动 ID 正确、保持多选禁画；普通 restore 回到单选。
- 使用小型 workflow Qt 测试目标验证工作流，避免每次编译整个大型 UI 测试源文件。

### 普通 9：桶与涂抹同排滑条

- 两工具使用“标题、常驻整数滑条、百分比输入”的顺序，保留已有数值编辑。
- Windows Release qt_workflow_tests::toolPercentSlidersAndInputsStaySynchronized 通过；滑条 75% 更新工具参数及文本、输入 40% 更新滑条，并确认画笔不透明度未被修改。

### 普通 4：图层组行

- 组行改为 24px，取消组总预览请求和显示；像素层仍为 34px 并保留缩略图。
- Windows Release qt_workflow_tests::groupRowsAreCompactAndHaveNoAggregateThumbnail 通过，实际 QML 展开组与子层的行高和缩略图可见性符合要求。

### 普通 5：图层和组原位改名

- ABI 1.65，现有 group request 增补改名操作，结构历史只保存元数据并复用像素。首次单击的异步选层会临时置忙，双击改名等待其完成后再开启输入框，避免双击无效。
- Rust 核心 layer_and_group_rename_are_atomic_undoable_and_do_not_copy_pixels 通过：中文、像素层/组、undo/redo、同名无修订、非法名称拒绝、4K 零瓦片白底保持。
- 原生 layer_rename_abi_copies_utf8_and_preserves_undo 通过：返回前复制 UTF-8，调用者随后覆写源字节不影响结果；撤销重做保持。
- Windows Release Qt layerAndGroupNamesEditInlineAndEscapePreservesHistory 通过：真实双击、Enter 保存、Esc 放弃和图层/组历史恢复。
- 四个 C/C++ 静态/动态 ABI 消费者通过；生成头检查通过，DTO 布局保持。

### 普通 8：整数参数编辑

- 笔刷设置统一整数显示精度、整数输入校验与滑动提交；半径/归一化内部值仍按显示单位换算，曲线不变。
- Windows Release qt_workflow_tests::brushScalarControlsCommitIntegerDisplayUnits 通过：37.6 滑动提交 38，小数文本拒绝、整数接受，13 个分类内超过 40 个标量控件均为整数精度。
- 原双笔刷与起收笔 UI 用例的显示/赋值预期同步为整数；完整测试源重新编译后的相关用例继续补验。

### 普通 3：笔刷组闪烁

- 显示列表按稳定身份增删/移动行，展开与折叠不再替换整个模型和全部预览。
- Windows Release qt_workflow_tests::brushGroupCollapseKeepsUnchangedDelegates 通过；三轮展开/折叠的行数正确，未变化的笔刷 delegate 指针始终保持，没有 QML 警告。

### 普通 2：资源缩略图闪烁

- 可见项保留内容身份对应的不可变缩略图；全局缓存淘汰不再清空图片或重复排队，切换资源身份才请求新图。
- Windows Release qt_workflow_tests::visibleResourceThumbnailSurvivesSharedCacheEviction 通过；70 次全局完成信号及缓存淘汰后原图片保持、零重复请求，更换身份后只请求一次并正确采用新图。
- Release 程序已重建到 build/qt/bin/Release。测试覆盖缓存生命周期，实体滚动视觉仍需用户复核。

### 普通 6，第一步：笔刷组创建与原位改名

- 创建组直接分组所选笔刷，自动使用未占用的“笔刷组N”；根目录投放提示已移除。组名单击只选择，三角按钮折叠，双击名称原位编辑。
- Windows Release Qt brushGroupsCreateDirectlyAndRenameInline 与 brushGroupCollapseKeepsUnchangedDelegates 通过；验证两个自动名称、单笔刷归组、仅三角折叠、真实双击/Enter 保存/Esc 放弃，以及三轮折叠保持其他预览。折叠后输入测试等待真实 frameSwapped，避免在布局尚未呈现时使用旧位置。
- Release 已重建到 build/qt/bin/Release。多选拖动另列下一项。

### 普通 6，第二步：多选拖放

- 多选拖动复用现有 MIME，一次组织事务移动全部最高层选择，按树顺序保留排列；选中组与其后代不重复移动，自身/子组环与不存在目标均原子拒绝。
- Windows Release Qt multiBrushMoveIsAtomicOrderedAndRejectsCycles、multiBrushDropMovesEntireSelectionIntoGroup、brushGroupsCreateDirectlyAndRenameInline 通过。覆盖一次变更通知、同父重排、循环拒绝后字节保持、保存重开及窗口实际 MIME drop 将两个笔刷一起放入组。
- Release 已重建到 build/qt/bin/Release；真实跨窗口鼠标拖动未自动化。

### 整数参数与分组共享 UI 补验

- 完整 qt_ui_tests 源重新编译后，existingSecondaryPickerPreviewPixelsFreshStoreAndReopen、dualRatioControlsPreviewExchangeAndReopen、taperControlsCaptureWhitePreviewPixelsVbrAndReopen 两模式均通过，包含实际像素、预览、VBR 与重开。
- 三项旧分组用例改为等待实际 delegate 创建完成，brushGroupsAppearInLibraryTreeAndSearchKeepsParent、brushLibraryShiftControlSelectionAndRootReorder、expandedGroupLowerDropInsertsFirstForBrushesAndLayers 全部通过；覆盖搜索保留父组、Ctrl/Shift 选择、根目录重排及笔刷/图层展开组下半部投放。

### 普通 17：涂抹独立采样

- 主笔采用按笔尖尺寸/短轴决定的 0.25–2px 有界密集步长，第二笔尖配对采样，均忽略预设间距；仍使用 CPU 位移取样与原分页算子。普通画笔、橡皮间距不变。
- Rust 33 项通过：涂抹 4、步长边界 1、双笔刷 11、独立路径 7、湿混涂抹 6、双色工具策略 3、输入分页 1。新回归比较三种主间距与三种副间距，像素完全相同，程序/图片笔尖仍有不同形状，撤销重做、取样、锁和取消保持。
- paint-core / paint-ffi 严格 Clippy、格式及生成头检查通过；完整 drawverse Release 构建通过并输出到 build/qt/bin/Release。未做连续实体输入/大尺寸性能验收，不将更密集采样宣称为性能提升或 GPU 加速。

### 普通 12，第一步：建路径与独立纹理入口

- 既有算法显示为“建路径”。主纹理为空且整笔描边已开启时，仍可进入纹理选择、展开资源库并直接导入描边纹理；等待选择时只改变界面，不发布缺资源的启用配置。
- 后台复用 PNG 资源导入，role=3 应用到开始导入时的目标预设，保留主笔纹理和既有描边纹理参数。切换笔刷后导入完成不会污染新笔刷。
- Windows Release qt_workflow_tests 全部 13 项（含初始化/清理）通过，新用例 outlineTextureCanBeChosenWithoutMainTextureAndImportKeepsTarget 覆盖待选入口、直接导入、目标切换、主纹理不变、资源重新选择及状态重开。Release 已重建到 build/qt/bin/Release。
- SDF 算法与自身描边独立纹理扩展未在本项完成，未新增 GPU 算子。

### 性能 3，第二步：重复魔棒不增加步骤

- 同一连续 Add/max 或 Intersect/min 段的相同形状复用原选区身份；完整比较几何及灰度 alpha，保留跨操作次序和重复减法语义。
- 核心幂等单元 1 与 wand 集成 3 通过；Add/Intersect 各重复 100 次，步骤数、修订、历史及像素不变，灰度减法仍逐次累积。
- Windows Release Qt repeatedWandClicksDoNotGrowSelectionOrPublishNewGeometry 通过；真实客户端/原生队列重复点击 16 次后仍两步、零 selectionChanged，无多余历史与错误。
- paint-core / paint-ffi 严格 Clippy、格式与生成头检查通过，Release 已重建到 build/qt/bin/Release。独立复杂蚂蚁线绘制与 AA 专项仍待后续。

### 涂抹与描边共享 UI 补验

- 完整 Qt UI 目标重新编译、链接后，wetSmudgeUsesOwnToolStrengthAndFingerPolicyWithUndo、smudgeSharedBrushParametersInputAndDelayedHelp、strokeOutlineQtPreviewPixelsExchangeAndReopen、strokeOutlineResourcesExchangeToFreshStore 均通过；覆盖真实涂抹/撤销和描边预览、像素、资源交换及重开。

### 性能 4–5：GPU 常驻蚂蚁线

- 4096×2160 交织选区在真实 D3D11 的 12 次已呈现导航中，静态遮罩只栅格化一次；动画不再周期性重描整个路径。软件/超大文档回退与几何回归通过，详情见[专项验收](tools.md#selection-resident-ants-validation)。
- Release 已重建到 build/qt/bin/Release。此项解决有界 GPU 画布的复杂选区显示，不宣称初始几何、全部 AA 场景或软件性能已经解决。

### 普通 15：完整图像翻转

- 图像菜单已接水平/垂直翻转，复用 transform 源取样与 LayerEdit 历史；整数镜像不做插值。所有图层/蒙版及选择一起翻转，隐式白底保留、画布外像素可恢复、置入图片源不变；含隐藏/锁定层，单次撤销。
- Rust 核心新 3 项通过：129×77 奇数尺寸、实心/半透明与透明白底覆盖、实际图层/组蒙版、负坐标隐藏层、灰度/羽化选择、双翻转与 undo/redo；源 Arc 保持、资源失败后修订/像素/选择/历史不变；与自由变换 nearest 镜像逐像素一致。
- 原生 full_image_flip_abi_pixels_single_history_and_descriptor_validation 通过：33×19 半透明实际像素、两轴、单历史/撤销重做、空指针描述符契约和未知 kind 拒绝。
- Windows Release Qt fullImageFlipClientRefreshesPixelsAndUndo 通过，实际异步客户端翻转/刷新与撤销；变换会话中拒绝翻转。共享 qt_transform_tests 全部 7 项通过（含初始化/清理），包括实际窗口强折叠不透明/半透明预览与完成零差异。
- ABI 1.66，DTO 布局不变；四个 C/C++ 静态/动态消费者、严格 Clippy、格式与生成头检查通过。Release 输出 build/qt/bin/Release。
- 仍受坐标、逻辑瓦片与暂存预算限制，失败保留文档；没有新增 GPU 算子，也尚未接长任务分步进度。未跑全量/跨平台/实体设备。

### 普通 16，第一步：多选图层移动

- 图层工具普通拖动提交当前多选，组/子节点重叠归并，绝对位移预览与取消覆盖全部目标；松手最终坐标一次生成历史。Ctrl 拾取仍为单目标。
- 核心 layer_move 5 项通过，覆盖两个独立根、组与蒙版重叠、锁拒绝原子性、取消、最终坐标、单历史与瓦片 Arc 保持。原生数组复制/参数校验 1 项与既有常驻移动屏障回归 1 项通过。
- Windows Release Qt multipleLayersMoveTogetherAndCancelRestoresAll 通过：两实际绘画图层的多选、实时位移、最终坐标、undo、取消与选择保持。四 ABI 消费者、严格 Clippy、格式与生成头检查通过，ABI1.67，Release 输出 build/qt/bin/Release。
- 多目标目前使用 CPU 像素回退，单目标常驻 GPU 保持；本项不宣称多目标或大画布首次移动性能达标，未跑全量/跨平台/实体连续输入。

### 普通 19：蒙版链接按钮

- 链条现在读取、修改核心真实链接状态；解除链接后所有者/组的移动与变换跳过蒙版，显式选中蒙版仍可单独移动。组蒙版同样显示可操作链条，支持撤销/重做及保存重开。修正蒙版变换中重复叠加所有者绝对位移的问题。
- 核心 layer_move 7 项、磁盘/内存链接历史 1 项、共享自由变换 7 项与组/图层/蒙版 21 项通过；包含实际半透明蒙版与非零独立坐标、单历史、锁拒绝、取消、复制粘贴、原始瓦片身份及逐像素变换对照。
- ORA 蒙版 4 项通过，覆盖原版本4/5、新版本6/7、普通/置入源、链接开关、像素保持与非法标志拒绝。链接默认开启，旧链接文档仍用原版本；解除链接才升级扩展，避免旧读入静默丢失状态。
- 原生新链接 1 项与旧蒙版 1 项通过；查询准确 publication、失败输出、非法描述符、同值无历史、实际移动、undo/redo 与 modified 发布均验证。
- Windows Release Qt maskLinkButtonMovesIndependentlyAndPersistsWithUndo 通过：真实鼠标点击、独立移动、撤销重做、保存/重开、重新链接和组蒙版；重开按蒙版/所有者关系重新定位（ORA 导入会重分配节点 ID）。多选移动共享 Qt 回归通过。
- ABI1.68，已有 DTO 布局不变；四 C/C++ 消费者、严格 Clippy、格式、生成头与 Release 通过，产物 build/qt/bin/Release。未跑全量/跨平台/实体连续输入。

### 性能 2，第一步：CPU 选区变换有界物化

- 选区边界与源覆盖使用扫描行算子，64 个源瓦片缓存已乘覆盖率的像素；原图边界仅在开始会话时计算。符合条件的普通栅格复用未修改瓦片和隐式白底，只物化源选区与变换目标的包围框；选区 mask 仅存目标在画布内的范围。位移图层、画布外源等保留全图回退。
- 同机 Release 固定 4096×2160 白底、约256px套索、六次仿射输入/三轮中位数 1444.145→157.085ms，最终全图像素摘要均 a3f1645cf488e376，保留瓦片2176→12。示例命令为 `cargo run --release --manifest-path core/Cargo.toml -p paint-core --example transform_performance -- 4096 pixel affine selection`。计时不含开始会话、界面和显示，也不代表大面积选区或任意硬件。
- 核心私有变换10项、公开变换7项、原生变换2项通过；新对照用例比较旧全图算法与有界路径，覆盖六种插值×仿射/Warp×白底羽化/透明AA/位移回退共36组，负坐标与边缘、半透明、未修改瓦片Arc、单历史与撤销；裁剪选区逐像素等价，完全越界仍为空遮罩。
- Windows Release Qt selected4kWhiteTransformRetainsOutsidePixelsAndCompactSelection 通过，实际客户端连续六次更新、透明洞、目标和画布其他位置、紧凑mask、完成/撤销/重做/取消均验证。真实D3D11共享变换5项（不含初始化/清理）通过，四ABI消费者、严格Clippy、格式与生成头检查通过。Release输出 build/qt/bin/Release，ABI1.68不变。
- 此步仍是CPU计算，未接选区常驻GPU预览，未做实体连续输入或全量/跨平台验收；选区很大时工作范围仍可能接近全图。

### 普通 11：笔刷系统隔离

- 设置→偏好→笔刷系统隔离已提供三档：默认不隔离；按预设隔离大小/不透明度/流量；完整隔离参数、当前笔刷和混合模式。切换级别以当前配置初始化，停用后共用当前配置。目录名称、组、导入来源和重置基线共用；删除笔刷不会被旧工具配置复活。
- 工具切换通过PaintCoreClient，涂抹直接进入自身上下文，导航/选区不先切回画笔。配置只在Qt偏好中增加独立version1字段，核心state/VBR/ABI1.68保持；每套验证≤1024预设/2MiB，总偏好输入限制12MiB。复用原预设校验并禁止配置嵌套，失败不改变当前状态；后台规范化只更新活动执行参数。
- 新增Qt3项通过：三档数值与共享参数、完整当前笔刷/混合、目录名称组织与删除、快照/旧配置/非法配置原子性、原生目录同步、相同预览保留，以及真实偏好入口、画笔/橡皮像素和关机重启后恢复画笔/橡皮/涂抹参数。UI精度允许原生f32规范化的等价值。
- qt_workflow_tests整组23通过、1项因软件后端跳过（GPU蚂蚁线），无失败；旧共享行为4项通过，覆盖默认橡皮选择预设大小、湿混涂抹、普通涂抹输入与颜色/CapsLock轮廓。完整Release和QtUI目标重建通过，输出build/qt/bin/Release。未跑全量/跨平台/实体设备/GPU专项。

### 普通 10：八个最近画笔参数快照

- 搜索框下四个固定尺寸已替换为八格最近快照，笔尖缩略图下显示实际直径；没有使用记录时为空。记录起笔时完整预设、双笔刷来源编辑信息和混合模式，同笔不同尺寸分别保留；按完整参数（f32等价、名称除外）去重，最近优先最多8项。点击恢复参数，不回滚目录/组/颜色；原笔刷删除时新建副本，不复活旧ID。
- ABI1.69新增准确publication的成功End序列增量查询，原生持有最多4096条共享回执；实际像素与历史成功后才记录，失败/取消/无变更及撤销重做不产生记录。Qt按End序列匹配起笔快照，待确认最多4096项/16MiB；已存每项≤2MiB，完整UI偏好输入上限32MiB，单执行目录仍≤2MiB、VBR/state与DTO布局保持。最近记录保留执行目录缓存，不再次准备相同参数。
- 原生1项与分页Actor6项通过：十二笔顺序、增量游标、无变更/取消/失败、Undo/Redo、旧publication、空指针、容量不足不部分写入；实际分页尾部和历史完成前无回执，资源失败无回执。
- Qt新增5项通过：十二笔快速输入只留8项、起笔后改参数保持原快照、取消/零不透明度不记录、实际八格点击恢复与重启、目录/删除/非法状态原子性，以及真实导入图片笔尖与state41描边参数往返。图片光标关闭仍显示实际资源；等待Image Ready与已呈现帧，检查缩略图实际亮像素，并查看 artifacts/recent-brushes-image.png。
- 两项跨文档验证包含真实DocumentManager：每条最近记录在35ms偏好保存前即时传播，接收方不再请求广播；共享偏好保持每个文档的实际画笔/橡皮/涂抹上下文，不启动持久化反馈。多客户端按实际产品路径共用BrushCatalogConnection。
- 工作流整组28通过、软件后端GPU专项1跳过；旧颜色持久化/橡皮/湿混涂抹/普通涂抹4项通过。四C/C++ ABI消费者、严格Clippy、格式、生成头与完整Release/QtUI重建通过；输出build/qt/bin/Release。未新增笔刷像素GPU计算，未跑全量/跨平台/实体连续输入。

### 普通 13，第一步：SDF 与遮罩算子

- 已完成可复用CPU距离场、等距线弧长采样、max印章与灰度遮罩布尔；旧建路径复用平方距离变换。详见[SDF算子验收](brush/core.md#brush-sdf-outline-validation)。新增算子10/旧核心13/原生2/旧Qt3通过，Clippy/格式/生成头及完整Release通过，输出build/qt/bin/Release。
- 新SDF设置与实际笔触、灰度形状缓存、独立自身纹理尚未接入，本项仍在进行，没有新增GPU计算。保留此边界以免把算子测试当成用户功能完成。

### 普通 13，第二步：自身描边独立纹理

- 自身来源可单独选择/导入描边纹理，并调整空间/深度、禁用/移除；主纹理保持独立。state42、VBR1.0/behavior34及`outline-self-texture`完整往返，原state41/behavior33保持。ABI1.70，原DTO及入口保持。
- IO4（含新增1和旧资源用例扩展）、新Qt2与旧纹理入口1、原生描边2、严格Clippy通过；新用例检查实际预览/主红笔与蓝描边差异、单历史、资源进入新目录、最近快照与重启、非法状态原子性、异步捕获来源/目标及原有资源重选。
- SDF实际笔触、缓存和算法选择仍未接入，普通13整体仍在进行。详见[SDF及独立纹理验收](brush/core.md#brush-sdf-outline-validation)。
- 工作流整组30通过、软件后端GPU专项1跳过；四ABI消费者、格式/生成头与完整Release通过，输出build/qt/bin/Release。未跑全量/跨平台/实体连续输入。

### 普通13：SDF实际笔触与完整接入

分项证据见[SDF接入验收](brush/core.md#brush-sdf-outline-validation)。核心实际笔触/缓存、设置、预览、交换、最近快照/重启与独立自身纹理完成；新模型state43/behavior35及ABI1.71。核心描边15及内部3项、IO5/原生2、工作流31通过（软件GPU专项1跳过）、D3D11 SDF1及旧Qt3、四ABI/Clippy/格式/生成头/Release通过。用户产物`build/qt/bin/Release`。GPU覆盖及代码入口已补齐，无新增wgpu笔刷计算；持续性能、极细内等距线与资源预算限制保留，不宣称全量/跨平台/实体输入验收。


### 追加：删除历史笔刷

- 已移除搜索下八格、恢复 API、记录实现、完整参数快照和最近笔刷跨文档广播；旧 recentBrushes 偏好读取时忽略，下次保存删除。保留 ABI1.69 成功 End 增量回执，仅用有界序列/颜色队列记录真实成功且改变像素的最近颜色。
- Windows Release 工作流专项 7 行通过（另含初始化/清理）：旧偏好迁移/实际面板缺少八格/成功与取消及零不透明度颜色；跨文档偏好无反馈、三档工具隔离/原生同步/持久化，以及自身独立纹理 path/sdf 两行。
- Release 应用、变换/选区/工作流目标构建通过。ABI1.71、state43/behavior35/VBR1.0 保持。未跑全量、跨平台和实体设备。
- 补充：qt_ui_tests 重建通过，activeAndRecentColorsPersistAcrossRestartAndStayOutOfPresets 通过；扩展 canvasZoomKeysAndGlobalColorsWorkAcrossDocumentsAndFloatingWindows 在相同 #ff2ea99d/#80336699 断言失败，与导航专项改动前/后已记录的既有失败一致，见 [导航验收](interface.md#canvas-navigation-adaptive-cursor-validation)。不宣称全量 UI 通过。


### 追加：双重笔刷公共来源/组合与继承纹理

- 来源和覆盖组合置顶并共用；已有来源隐藏独立资源选择，复制来源纹理与资源身份到第二笔尖，主体纹理保持，来源删除后可继续执行。CPU SecondaryTip / TextureDab 共用形状、文档/笔尖坐标与采样算子；未增加GPU计算。
- state44 / behavior36 / dual-tip-texture；旧字段缺失的编码与像素保持，旧state携带新字段拒绝。ABI1.72 新 bit60，无DTO/签名变化，Qt最低72；生成头检查通过。资源和mip按身份缓存、有界计费，完整包导出包含第二纹理。
- 核心19项（含新纹理算子对照与两种间距、两种坐标、深度、撤销/重做及旧双笔刷路径）通过；IO5项含新state44/VBR真实像素往返、关闭值保留、缺失/错误资源和低预算拒绝及目录原子性，旧state12全组合保持。原生既有描边公开入口2项及新feature断言、四C/C++静态/动态ABI消费者、严格Clippy通过。
- Windows软件Qt5行通过：纯参数来源快照/删除/重置；真实shape与shape-and-texture两行（实际PNG、预览、像素、全新资源库VBR、undo/redo、重启保持）；资源布局、旧双笔刷尺寸版本回归。测试按原生f32精度构造深度以比较持久化字节；预览请求遗漏state44在测试中发现并修复。
- Release应用与QtUI及四ABI目标构建通过，输出 build/qt/bin/Release。没有跑全量、跨平台或实体持续输入；历史跳转/新描边方案等其他待办仍保留。


### 追加：直接历史跳转

- 移除历史面板20ms逐步undo/redo；一次异步请求指定深度，文档私有应用命令后一次发布，变换仅计算最终几何，液化恢复保存场和瓦片。保留redo；文档和液化中途读取错误完整回滚。参考PhotoCraft本地d95fdf3181c01ad41e95456091a394b105a9afb2的history_select_cmds.rs。
- ABI1.73 / bit61，新增32字节PaintHistorySelect与复制请求入口，actor校验generation/revision/scope；state44/behavior36/VBR1.0和磁盘历史编码不变。Qt当前忙状态禁止重复提交。
- 核心4项通过：普通及强制编码历史跨笔触/选区/组/蒙版/删除层的逐步结果对照、redo/分支/范围/单修订，文档中途编码损坏回滚，变换最终几何及像素，液化场/像素与中途损坏回滚。原生1项覆盖24步跳转、单修订、重复旧请求/旧文档/错误域/越界/指针与reserved校验。
- 软件Qt工作流1项覆盖文档/变换/液化三个历史域；真实主窗口Qt2项覆盖直接点击、无中间深度、文本空格、真实历史标签/裁剪边界与redo。D3D11配置下真实主窗口直接点击1项通过；会话结束快捷键回归1项通过。
- 初次UI测试误监听目录historyChanged（撤销游标不改变目录），已改监听stateChanged；长列表在默认紧凑窗口不可见目标行，改为扩大真实窗口并等待列表布局后滚动定位，复测通过。四ABI消费者顺序运行通过（并发运行曾冲突共享存储样本，改顺序复测）；严格Clippy、格式、生成头检查及Release应用/QtUI/工作流/变换/四ABI目标构建通过。产物build/qt/bin/Release。
- 消除中间发布/合成及重复变换物化，不保证压缩/磁盘历史恒定耗时；未跑全量、跨平台或实体大文档持续性能。


### 追加：移动完整组/链接蒙版/连续多选常驻源

完整根子树首次合成后复用四顶点预览，不再每次位移回退重算。核心新2+旧7、共享液化3/变换6、原生1，真实D3D11新3行/共享2行与软件新3行/共享2行、四ABI/Clippy/Release通过；详见[移动专项验收](tools.md#layer-move-preview-validation)。ABI1.73保持，产物build/qt/bin/Release。首次源构建、组内单层/固定蒙版/非连续及复杂组合仍待，不宣称4K连续实机性能通过。


### 追加：长任务真实进度

三类完成任务接入可独立读取的实际瓦片进度、默认1000ms/可配置0–10000ms延迟与各文档界面归属。核心1项覆盖三类像素/历史及资源失败，原生1+actor回归1、软件Qt2/D3D11 Qt2、四ABI/Clippy/Release通过；详见[专项验收](tools.md#long-task-progress-validation)。ABI1.74，产物build/qt/bin/Release；其他新描边、选区/复杂目标常驻和实体持续性能待办保持。


### 追加：完整链接子树变换常驻预览

自身链接蒙版、完整根组、连续根多选复用不可变预合成源与CPU网格，确认逐层原图重采样。核心变换8/移动2/蒙版1/共享1/进度1、原生1、软件Qt5/D3D11 Qt5、四ABI/Clippy/Release通过；2000px固定双蒙版组Warp六输入核心中位8625.200→5.633ms，非UI时延。见[专项验收](tools.md#transform-resident-preview-validation)。ABI1.74保持，产物build/qt/bin/Release；组内单层、固定蒙版、非连续/选区、首次资产及实体持续时延仍待。


## <a id="brush-feedback-execution-validation"></a>用户反馈分步执行记录

2026-10-18，Windows。对应[执行设计](../planning/brush-feedback-execution-design.md)。

### 步骤 0：分析与排序

- 读取用户反馈、仓库约束、当前契约和源码职责，工作区初始无修改。
- 已确认：基础参数更新无条件清除预览；画笔列表在预览更新时重新查询整个预设数组；设置面板一次实例化所有分类；相对双笔刷为像素偏移语义。
- 文档最小验证：相对链接存在、`git diff --check`；不代表功能修复已完成。

后续步骤在实际测试完成后追加结果，未执行项保留为待办。

### 步骤 11a：整笔描边配置与距离带（2026-10-19）

- 用户要求继续前先构建Release：Windows应用／许可Release及生成头检查通过，路径`build/bin/Release/drawverse.exe`。
- [设计](../brush/core/brush-stroke-outline-design.md)／[验收](brush/core.md#brush-stroke-outline-validation)：独立配置支持外／中／内、保留绝对和相对宽度、第二颜色选项与已有笔刷不可变快照／纹理来源。两次线性距离变换构造整个覆盖并集的描边带，8Mi像素预检和分配失败明确报错。
- 核心四项测试、540组独立最近邻参考、严格Clippy、格式和diff检查通过。尚未接Document、IO、原生和Qt，不宣称整笔描边用户功能完成。

### 步骤 11b：自身／纹理描边的实际绘画（2026-10-19）

- 显式Rust入口捕获整笔独立几何及第二颜色，按主／双笔刷和纹理覆盖记录，起收笔回放同步恢复；保留画布外采样余量，额外采样计入输入访问预算。
- 三位置／亚像素宽度、同色绘画、文档外轮廓、文档／局部纹理、起收笔普通／分页、选区／偏移／透明度锁，以及取消、单历史撤销重做、瓦片和包围区域超限整笔回滚七项集成通过；起收笔一遍最终距离参考单元通过。旧起收笔／湿混／分页相关13项内部回归、严格Clippy、格式与diff检查通过。
- 当前结束笔触时生成描边，活动预览、已有笔刷来源、保存／原生／Qt尚待；该显式入口暂要求干画笔普通像素层，不宣称整项反馈完成。

### 步骤 11c：已有笔刷与活动预览

- 已接已有笔刷快照的轮廓排布、图片笔尖、间距和散布，并加入活动描边的移除／重绘及分页完成前禁止发布。
- 既有Document七项、已有笔刷快照一项和活动预览一项共九项最小测试通过；严格Clippy和格式检查通过。资源限制测试按起笔或后续预览的首个失败验证整笔回滚，不要求延迟到结束。
- 保存交换、ABI和Qt部分仍待后续步骤。

### 步骤 11d：描边保存交换

- state41、VBR 1.0、behavior33和`stroke-outline`能力接入完整描边对象；默认旧版本/字节保持，关闭的非默认值与全部来源资源往返。
- 新增3项交换测试通过，相关旧回归38项通过，全部paint-io测试目标编译通过；严格Clippy与格式检查通过。
- ABI和Qt仍待后续步骤。

### 步骤 11e：描边原生入口

- ABI1.60新增显式state41准备及VBR描边包读写；旧普通/wet/taper/wet-dual入口继续拒绝，Groups完整入口接受描边。
- FFI内部66项、描边公开入口2项、生成头、全部FFI测试目标编译、严格Clippy和格式检查通过。
- Qt镜像、预览与设置仍待后续步骤。

### 步骤 1：标准预览缓存与逐行通知

- 标准预览固定半径24、流量1、不透明度1，真实绘画仍使用用户参数；调整这三个基础参数不清空缓存或丢弃在途预览，原生浮点往返保持同一预览身份。
- 预览完成使用单行通知，预设名称/预览查询改为目录缓存，避免每张图片完成时通知全库、每行重复从Qt构造全库数组。
- 构建与真实QML回归暴露既有空剪贴板解引用：`canPasteLayers()`未判断`mimeData()`为空。通过Release链接映射定位并补空值保护，真实窗口回归不再崩溃；不是笔刷引擎或GPU崩溃。
- Windows Release `qt_ui_tests` 构建及生成头检查通过；`standardBrushPreviewKeepsBaseEditsAndUpdatesOnlyItsRow`、`combinedBrushFeaturesPreviewSurvivesStateRoundtrip`、`allAutomaticBrushPreviewsStayWhiteWithExactAlphaAndColorIndependentCache`、`brushGroupsAppearInLibraryTreeAndSearchKeepsParent`四项通过（另含初始化/清理）。记录：`artifacts/feedback-step1-tests.txt`。
- 未完成：大ABR实际导入耗时和滑动帧耗时量化；本步消除已定位的目录刷新放大，不宣称所有导入卡顿已解决。未跑全量/硬件/跨平台/GPU。

### 步骤 2：设置分类按需创建与控件整理

- 12个分类改为仅实例化当前分类，切换时销毁隐藏分类的曲线/控件；编辑值仍保存在BrushLibrary，导入解释选项移到面板状态，文件对话框不依赖已销毁控件。
- 为原本仅靠提示说明的选择框增加短标题；来源选择采用上下布局；光标图片不透明度改用通用CompactSlider；相对双笔刷隐藏独立直径，标称直径显示保留一位小数。
- Windows Release构建通过；新增实际分类实例化/切换/值保留/控件显隐用例，以及双尺寸、起收笔、动态来源三项既有Qt真实预览/交换用例通过。记录：`artifacts/feedback-step2-tests.txt`。
- 本步保持旧相对像素偏移语义；百分比与新持久化语义仍待步骤7。未量化所有硬件上的设置打开时延，未跑全量/跨平台/设备/GPU。

### 步骤 3a：曲线拖动抓取

- 压力与设备曲线编辑器阻止父滚动视图抢走鼠标；内部节点快速越过邻点时钳制在合法区间，移出图表再移回仍连续更新，松开后停止更新。
- Windows Release构建通过；`curvePointKeepsGrabOutsideGraph`的pressure/speed两组真实鼠标按下、越界、返回、释放用例通过。记录：`artifacts/feedback-step3-tests.txt`。
- Ctrl点击单节点切换插值仍待3b：当前核心仅支持整条曲线线性/PCHIP，不能只改界面标记，也不能把整曲线开关冒充节点开关。

### 步骤 4：画布边缘与目录交互

- 鼠标/笔在画布控件内部、文档外侧可开始普通绘画，核心继续按真实坐标裁剪；选区、移动、填充、吸色和液化保留原工具起点约束。
- 画笔拖动期间禁用源行DropArea；图层拖动屏蔽全部拖动项，同时客户端拒绝包含目标自身的层拖放。
- 双击画笔弹出改名框，按捕获的预设ID应用，复用已有名称验证，不改变预设资源身份。
- Windows Release构建通过；`brushCanStartOutsideDocumentAndPaintEdge`鼠标/合成笔两组从文档外开始、进入文档、单历史与撤销，以及`libraryDoubleClickRenameAndSelfDropFiltering`、既有展开组落点用例通过。记录：`artifacts/feedback-step4-tests.txt`。
- 画布用例使用实际Main.qml实例及其生命周期；不代表实体数位板或所有鼠标跨窗口拖放已验收。未跑全量/跨平台/GPU。

### 步骤 5：光标细线与有界轮廓

- [设计](../brush/ui/brush-cursor-bounded-outline-design.md)：默认线宽0，表示单条1界面像素细线；简化模式始终单线，使用外轮廓颜色的HSB亮度生成灰色，B滑条复用现有颜色偏好持久化。
- 显示轮廓最多2048段。复杂/大资源保守降采样并校正到原长宽比；核心原精确轮廓API、源覆盖、实际绘画像素和PNG图片光标保持。
- Rust `paint-core --test brush_outline`5项、`paint-io --test brush_resource`9项通过；新测试包含高频512方图、4096×1极薄图、闭合与源数据保持。两crate的lib严格Clippy、格式及Windows Release构建通过。
- Qt新增零宽/简化亮度/保存与非法值测试，既有全局偏好、图片偏好、真实图片光标轮廓与屏幕宽度三项通过。记录：`artifacts/feedback-step5-tests.txt`。
- 不保证保留低于简化采样分辨率的孔洞和纹理细节；这些细节仍保存在实际笔尖。未跑全量/实体设备/跨平台/GPU。

### 步骤 6a：2000px 主副笔尖范围

- [设计](../brush/core/brush-size-limit-design.md)：主/第二笔尖、工具栏/设置/快捷键、ABR执行值、光标姿态与湿混载色入口统一直径1–2000px；共享Rust半径常量1000。载色网格仍最多64边，输入/印章预算不扩大。
- 核心真实边缘像素/单历史/撤销重做及光标边界4项、双尺寸4项、湿混载色/双载色/配置/工具22项通过。IO state6/VBR5/ABR35/双笔刷交换4项通过；历史schema保留原文件，测试明确旧范围仍接受并单独验证当前范围。
- 公开湿混API3项、三crate lib严格Clippy/格式、Windows Release/生成头检查通过。Qt最大尺寸编辑/工具栏范围/实际原生绘画/姿态/保存重开、既有双尺寸往返和快捷键三项通过。记录：`artifacts/feedback-step6a-tests.txt`。
- VBR仍为1.0，无ABI布局变化；新导入ABR允许1003px等原尺寸，超2000px才钳制报告，既有来源基线不重写。扁平图片间距仍待6b；本步不声明2000px所有组合的性能或硬件/跨平台/GPU验收。

### 步骤 6b：扁平图片笔尖间距

- [设计](../brush/core/brush-image-spacing-design.md)：不可变资源构造时缓存非零覆盖包围盒，主/第二图片笔尖按有效短边与静态圆度修正排布步长；文档起笔/续段/收尾与分页统一使用同一编译结果。程序笔尖和覆盖占满正方形的默认图保持原步长。
- 核心图片6项（新增矩形/透明边方图×主副笔尖×0/90度×分段/分页像素与历史）、旧双笔刷11项、实际Document分页13项通过。IO图片VBR13/双笔刷IO3项及lib严格Clippy/格式通过。
- Windows Release/生成头检查通过；Qt图片导入预览捕获与新目录VBR原图移除后实际执行两项通过，记录：`artifacts/feedback-step6b-tests.txt`。
- 参数/资源哈希/state/VBR/ABI不变。薄图更密且可能耗时增加，仍受原分页和总预算限制；未宣称任意有孔图片完全连续、实体设备/跨平台/GPU通过。

### 步骤 7a：双笔刷比例模型与Qt入口

- [设计](../brush/dual/brush-dual-ratio-design.md)：新增relative-ratio-v1/diameterRatio，state38/VBR1.0/behavior30/dual-size-ratio；旧relative-size-v1像素偏移保留，界面明确列为旧版模式。新启用无尺寸模型的双笔刷按当前主副名义尺寸初始化比例，比例/独立切换保留参数。
- 主副姿态、名义尺寸、压感耦合、预览临时状态和新目录交换接通。修复通用缺项补全向比例模型混入旧diameterOffset的问题，按模型补全；state仍严格拒绝降级、混合字段和非法值。
- 核心双尺寸5项（含边界比例/压感/配对与路径对照实际像素）、IO尺寸交换4/边界1项、原生准确准备/捕获/包写入口（旧偏移和新比例×开关）通过。三crate lib严格Clippy/格式及Windows Release/生成头检查通过。
- Qt新增比例控件/显隐/异步真实预览/实际绘画/新目录VBR像素一致/重开，以及旧偏移和分类按需创建两项通过，记录：`artifacts/feedback-step7-tests.txt`。
- ABR自动比例换算另列7b，尚未完成；不把新模型入口通过解释为所有ABR或实体设备验收。

### 步骤 7b：ABR双笔刷自动比例

- ABR转换器14/交接13按实际执行主副直径生成比例；完整原来源、导入基线与传递抖动保留，拒绝来源/交接降级。修正来源报告的第二笔尖直径和间距字段路径。
- Rust ABR转换35项、导入12项（含保存来源、拒绝降级、主尺寸变化带动第二尺寸）、IO lib严格Clippy和格式通过；Windows Release/生成头检查通过。
- Qt交接13/拒绝12/重置基线、旧计算双笔刷、实际许可ABR整包及新目录VBR源和像素交换、比例控件往返四项通过。记录：`artifacts/feedback-step7b-tests.txt`。实际包为仓库许可样本约901KB/148笔刷，不等同用户34MB/485笔刷大包；未跑全量/设备/跨平台/GPU。

### 步骤 8：起收笔相对长度与端部透明

- [设计](../brush/wet/brush-taper-relative-length-design.md)：每端独立选择px或笔刷直径百分比，保留两组值并仅显示当前模式输入；相对长度在起笔捕获实际直径，单端上限仍4096px。端部透明复用不透明度minimum，关闭为1、开启为0，尺寸渐细独立保留。
- 新字段写state39/VBR1.0/behavior31/taper-relative-length，关闭值往返，旧像素对象不迁移。核心编译和尾部缓冲显式要求直径，避免遗漏相对换算。
- 核心起收笔11项、实际文档/湿混起收笔筛选13项、分页筛选18项通过（部分重叠）；IO起收笔8项含相对/独立×关闭/开启×三个临时直径的真实像素对照、新目录交换与非法/降级拒绝通过。三crate lib严格Clippy、格式、Windows Release/生成头检查通过。
- Qt起收笔真实控件/异步预览/绘画/单历史/VBR新目录/重开两组（独立与相对），旧模型关闭值/重置、双笔刷比例四项通过。记录：`artifacts/feedback-step8-tests.txt`。未跑全量/实体设备/跨平台/GPU。

### 步骤 9a：后台覆盖资源清单

- [设计](../brush/library/brush-resource-picker-design.md)：覆盖库只读枚举普通PNG身份，包含未引用资源，排序并限制4096项；不解码/保留整库图片。ABI1.58/bit53后台资源JSON入口支持容量探测和错误清零，state/VBR不变。
- IO资源10项（新增排序/过滤/未引用与损坏文件/重开/零常驻/取消/上限），公开资源ABI4项（新增容量、哨兵、错误与修订保持）通过；修正既有图片光标测试将ABI次版本固定为53的过时断言，保持最低53能力要求。
- IO/FFI lib严格Clippy、格式、生成头及Windows Release四种C11/C++20静态/动态ABI消费者通过。Qt缩略图和选择器待9b，本步不宣称用户入口已完成；未跑全量/实体设备/跨平台/GPU。

### 步骤 9b：缩略图与已有资源选择

- 主笔尖/纹理/第二笔尖导入按钮旁显示覆盖缩略图，下拉提供整个已导入资源清单，菜单中的缩略图按需加载。后台验证后采用捕获的目标预设，切换不重新导入文件；失败保持原引用。GUI最多32个待处理缩略图、64项图片缓存，当前分类按需创建。
- 新Qt真实Main/QML用例覆盖未引用资源复用、菜单展开与缩略图实际Ready、三角色切换、损坏资源失败保持、原图删除、真实中心空洞像素、新目录VBR像素与资源一致、保存重开；既有图片捕获/持久化、纹理真实交换和图片新目录交换三项通过。记录：`artifacts/feedback-step9b-tests.txt`。Windows Release Qt/生成头检查通过。
- 资源选择沿用现有state/VBR引用字段，不增加持久化版本；显示的是图片基础覆盖，不预演纹理调制/随机动态。未量化用户34MB大包所有滚动场景，未跑全量/设备/跨平台/GPU。

### 步骤 10：第二笔刷选取已有预设

- [设计](../brush/dual/brush-dual-existing-preset-design.md)：启用复选框下新增自定义/现有；选取时复制支持的主笔尖参数，独立路径间距从原UI半径单位换算为直径单位。现有模式仅显示大小、间距、散布开关/幅度、双轴和数量，隐藏其他页；小数输入保留两位显示。
- 执行快照使用原state/VBR字段，无格式变化或循环引用。Qt根级dualEditors仅保存编辑偏好和来源显示名，复制/重置/重开保持；交换文件只包含可执行快照，目标库无来源仍能执行，导入后以自定义编辑。
- Qt新模型用例覆盖形状/流量/压力/设备/散布继承、源修改/改名/删除、自选不递归、复制与重置基线、非法偏好拒绝及VBR参数保持；真实Main用例覆盖控件显隐、小数编辑、图片源删除、异步预览、原生实际笔触/单历史/撤销重做、新目录VBR像素和保存重开。既有比例与资源菜单两项回归通过，记录：`artifacts/feedback-step10-tests.txt`。
- Windows Release Qt/生成头检查通过。首轮发现并修正新增QML信号处理块后的分号语法错误，复测四项全部通过；未跑全量/实体设备/跨平台/GPU。

### 步骤 3b1：曲线节点模式核心与保存

- [设计](../brush/dynamics/brush-curve-node-modes-design.md)：每个节点独立选择PCHIP切线或区间割线，两端直线严格沿用旧线性计算。普通压力、第二笔尖压力、七类动态与起收笔采用同一执行模型；旧对象缺省保持原插值。
- 新可选nodeModes严格验证布尔/数量/插值标记，关闭配置完整保存，state40拒绝降级，VBR1.0按实际字段补齐behavior32和curve-node-modes。
- 核心压力9项（新增16种节点组合范围/旧采样完全一致/仅相邻区间变化及真实像素/撤销重做），IO压力8项和起收笔8项通过；两crate lib严格Clippy、格式和diff检查通过。原生采样与Qt入口待下一步，本步不宣称Ctrl交互完成。

### 步骤 3b2：Ctrl单节点切换与原生采样

- ABI1.59/bit54在既有采样入口增加model2严格节点对象，原model0/1保持；UI图形使用同一核心采样。Ctrl只切换所点节点，圆点/方点区分模式；移动和最低比例保持模式，新增默认平滑、删除同步移除模式。设备动态、第二笔刷、起收笔共用该行为。
- Qt保存/预览/包导入按实际节点字段提升state40，导出behavior32与能力；旧state降级拒绝。补齐六类动态的QML只读完整对象属性，渐隐复用已有属性。
- 原生采样2项（同核心逐样本一致、非法字段/模型和输出清零），IO/FFI lib严格Clippy、格式和生成头检查通过。Windows应用/Qt/许可Release完整构建与四种C11/C++20静态/动态ABI消费者通过。
- Qt压力/速度Ctrl真实鼠标两项覆盖按住Ctrl后移动不拖点、往返切换、增删移动/最低比例保留、异步预览、实际压力像素/撤销、VBR新目录像素一致与重开；真实Main适配器一项覆盖七动态/主副压力/起收笔；旧越界拖动两项与分类创建一项通过。记录：`artifacts/feedback-step3b-tests.txt`。首轮速度测试暴露未发布QML属性，修复后最终六项全部通过；未跑全量/实体设备/跨平台/GPU。

### 追加：开发者控制台（2026-10-19）

- [设计](../platform/developer-console-design.md)：Windows主程序明确GUI子系统，首选项→界面增加默认关闭的“开发者控制台”，立即切换并独立保存，重置布局不清除该设置。只释放应用自行创建的控制台，保留启动者的终端；连接stdout/stderr并禁用控制台标题栏关闭命令，避免误关整个应用。
- Windows应用/Qt/许可Release构建与生成头检查通过。Qt默认关闭/重复设置/布局重置/重开/实际QML鼠标关闭通过，记录`artifacts/feedback-console-tests.txt`。PE检查确认子系统2（Windows GUI）。独立Windows GUI测试进程验证默认无控制台、保留已有终端、两次创建/错误流写入/关闭成功，退出码0。未跑全量/跨平台/硬件。
- 后续补验发现启动早期已有Qt日志时，单纯重绑stderr不能保证Qt日志进入后开的窗口；已在自建控制台存在期间转发格式化Qt日志，关闭时恢复原处理器。独立GUI进程实际读取控制台字符，验证两次开关均收到Qt警告、原处理器恢复，退出码0；控制台统一UTF-8输出。最终Qt默认值/控件/保存重开和应用/Qt/许可Release再次通过。

### 步骤 1c-1：滚动预览限于可见行（2026-10-19）

- [设计](../brush/performance/brush-library-import-scroll-design.md)：停止滚动75ms后只生成可见行预览；缓存图片照常显示，离屏待执行任务按token撤销，选中笔刷预览保留。旧token回调不再采用，不清空已有缓存，不改变预览像素或画布参数。
- 真实Main窗口导入仓库许可ABR三次共448项：同样两轮各80次滚动，新预览请求从433项降至9项（滚动中1项、停下后9项）；同时存活委托11项，滚动中没有整库通知。修改前两轮耗时1527/1519ms、GUI心跳最大14/16ms；最终修改后1509/1510ms、最大13/12ms。这是任务积压收敛，不代表该样本已复现用户的严重滚动卡顿或硬件帧率改善。
- 四项Qt通过：实际导入/滚动、撤销token与缓存/选中项保护、旧标准预览、画笔/图层拖动中滚轮。记录`artifacts/feedback-scroll-before.txt` / `artifacts/feedback-scroll-after.txt`；Windows应用/Qt/许可Release及生成头检查通过。该样本导入仍出现约1.9秒GUI停顿，继续定位；尚未取得用户34MB/485项/304资源包，未跑全量/硬件/跨平台/GPU。

### 步骤 1c-2：消除QML序列反复构建整库（2026-10-19）

- 分段计时确认第三次导入448项：数据校验约22ms，settings通知结束约177ms，presets通知结束约1861ms。不是把导入解码耗时直接当成界面瓶颈；临时计时代码已移除。
- QML通过presetRows()一次取得值序列，查找表/分组/搜索/签名复用同一份JS数据；删除按钮只查选中项，已有笔刷下拉在结构变化时显式刷新值序列。没有改预设、格式、来源、校验或真实预览像素。
- 同机最终Release，仍为许可样本三次/448项：导入总耗时4752→1786ms，GUI最大心跳间隔1989→61ms；两轮滚动1519/1513ms，心跳最大均13ms，停止后9个预览请求和11个存活委托。总耗时包含异步转换/资源及测试等待，不当作纯解码成绩。记录`artifacts/feedback-import-profile-signals.txt` / `artifacts/feedback-import-value-sequence.txt` / `artifacts/feedback-import-final.txt`。
- Qt大包基准（增加GUI间隔<500ms保护）、参数改动保持行/即时绘画、分组搜索保留父组、已有笔刷真实预览/绘画/新目录往返、许可ABR完整来源与像素交换均通过；Windows应用/Qt/许可Release及生成头检查通过。用户34MB/485项/304资源包和实体滚动帧率仍待复核，不宣称所有大包性能完成，未跑全量/硬件/跨平台/GPU。

### 步骤 12：大尺寸液化同瓦片采样（2026-10-19）

- [设计](../tools/liquify-large-brush-performance-design.md) / [专项验收](tools.md#liquify-large-brush-performance-validation)：原图和位移场的四个采样点位于同瓦片时复用缓存索引，并缓存缺失原图瓦片；保持浮点混合顺序、跨瓦片读取和固定256页上限。
- 两工具/三半径/六输入/各三次的Release基准，六组RGBA位摘要完全一致，中位耗时降低11.3%–45.6%，最大半径两工具分别降低29.4%/22.6%。核心4项单元/11项集成、严格Clippy/格式和Qt最大2000px入口/历史/像素及旧Main液化两项通过；应用/Qt/许可Release及生成头检查通过。
- 无ABI/格式变化，未跑全量/实体设备/跨平台/GPU。该结果不等同所有文档、持续输入或硬件手感验收。整笔描边仍待实现。

### 大包性能反馈澄清（2026-10-19）

- 用户确认：“导入成功笔刷栏几乎滑不动”指性能导致的滚动严重卡顿。该反馈包含导入时卡顿与导入后滚动卡顿两个阶段，均需独立测量和优化。
- 状态仍为待完成。步骤1/1b的预览通知及参数批处理测试不等同大包导入/滚动性能验收；后续需分别记录首次滚动和缓存后的滚动帧耗时，并覆盖复杂资源笔刷。

### 步骤 1b：大目录参数通知与保存合并（2026-10-19）

- [设计](../brush/performance/brush-library-parameter-batching-design.md)：参数即时生效，仅发送目标行通知；整库通知限于组织/增删/改名。QML查找表逐行更新，异步图片到达后新建滚动行也可读到缓存。普通参数变化不在settingsChanged中构建全库快照，catalogSnapshot直接生成执行对象，f32等价的原生回调不重建目录。
- 连续写入35ms合并保存；起笔、湿混、共享目录、新建/切换/关闭文档和退出前冲刷最后编辑。等待期间忽略旧准备回调，防止覆盖较新的参数；关闭多文档前先把活动文档的最后状态交给唯一保存者。
- 同机Release、512项合成目录、连续60次基本参数写入：修改前1,762,866μs、60次整库通知/保存请求；修改后2,602μs、批次内0次整库通知/保存请求，立即关闭时1次保存。计时仅覆盖连续写入，最终快照/准备和磁盘完成另行执行；不将此数字外推为整个ABR导入或实体滚动总耗时。
- Qt六项通过：512项批次与立即关闭重开、真实Main行对象/其他缓存保持与立即起笔像素、活动第二/第三文档立即新建/退出后的最终参数、旧标准预览、跨文档湿混和许可ABR全包/新目录像素交换。记录：`artifacts/feedback-catalog-before.txt` / `artifacts/feedback-catalog-after.txt`。Windows应用/Qt/许可Release构建与生成头检查通过；无ABI/格式变化。用户34MB包未取得，未跑全量/设备/跨平台/GPU。


### 步骤 11f及本轮界面反馈（2026-10-19）

- 先复核已有核心/IO/ABI提交；依赖升级导致ZIP名称Result及XML属性类型编译失败，修正后核心描边13项、IO描边3项及相关往返、公开ABI2项通过。提交`9c382d4`。
- [整笔描边Qt](brush/ui.md#brush-stroke-outline-ui-validation)完整配置、白色预览、真实两色像素/单历史、三来源资源与VBR新目录往返/保存重开三项通过，提交`c131148`。核心受限组合仍拒绝，详见专项设计。
- [公共参数行/置顶资源方阵/面板旁弹窗](brush/ui.md#brush-settings-resource-layout-validation)八项Qt通过，提交`c6e8382`。
- [大目录切换/起笔](brush/performance.md#brush-library-switch-latency-validation)缓存和不可变预设复用，448项样本同步起笔最长24ms降至13–14ms；Qt7项/原生67项通过，提交`90a056d`。用户约32MB原包强卡顿尚未复现，不能宣称完全解决。

### 步骤 12b：液化有界并行（2026-10-19）

- [专项验收](tools.md#liquify-bounded-parallel-validation)：用户再次指出2000px仍慢，独立前后Release计时最大直径推移6输入1.49s降至0.77s，旋转1.79s降至0.87s，六组像素位摘要保持。
- 四工具/偏移/白底/历史/失败原子性的串行并行对照及旧液化通过，最终完整Release/四ABI/格式/Clippy和Qt液化两项、新布局一项、描边三项复核通过。全部为本轮最小专项，未跑全量check、实体设备、跨平台或GPU；持续输入手感仍需用户复核。


## <a id="brush-system-validation"></a>统一笔刷系统验收计划

2026-10-18逐印章双色：[验收](brush/dual.md#brush-dual-stamp-validation)。`interleaved-stamp-v1`核心/state22/VBR1.28/behavior17/ABI1.56及Qt入口完成；核心逐印章顺序、分页/拆分/撤销、配对边界、橡皮/普通涂抹忽略颜色与手指绘画涂抹双色，IO旧版本拒绝，Qt真实预览/像素/state22持久化及Windows Release构建通过。第二色固定背景且无UI开关；独立路径拒绝，湿混下的涂抹/橡皮不处理。没有运行全量tools/check.py或跨平台验收。

2026-10-18时间喷枪：[验收](brush/wet.md#brush-airbrush-validation)。预设`time-interval-v1`核心定时沉积、state23/VBR1.29/behavior18/ABI1.57及Qt计时器完成；低不透明度逐tick加深、单历史、旧版本拒绝和Windows Release构建通过。仅支持干画笔/橡皮；普通涂抹/湿混不启用。没有运行全量tools/check.py或跨平台验收。

2026-10-18画笔组拖放：[验收](brush/library.md#brush-groups-drag-validation)。Qt 预设/组按位置移动、同父索引修正、根目录放入和环拒绝通过，画笔库面板真实加载无 QML 警告；state20/VBR1.24/ABI1.55不变。未自动化真实鼠标跨行拖放，未运行全量tools/check.py或跨平台验收。

2026-10-18完整范围导出：[验收](brush/library.md#brush-groups-export-validation)。全部预设/组 ordered-package-v1、内置 UUID 映射、组织投影和真实 ABI1.55 写入通过；Qt 分组包副本树导入仍待接，无全量tools/check.py或跨平台验收。

2026-10-18分组包导入：[验收](brush/library.md#brush-groups-import-validation)。VBR 分组读入口、Qt 整树副本合并、同名/空组、重复导入和平包资源执行通过；六次重复稳定，无全量tools/check.py或跨平台验收。

2026-10-16湿混双色保存交换：[验收](brush/wet.md#brush-wet-dual-io-validation)。显式独立载色策略、完整关闭值、state19/VBR1.23/behavior16和能力标记已实现；真实两笔/完整双载色、主/第二/纹理图片与原来源新目录往返，6项新IO及三旧入口保护/16项旧回归、Schema和Windows Release/ABI/Qt通过。原生新入口及Qt组合仍待接；前述Qt偶发参数输入问题没有据此宣称修复。

2026-10-16湿混双色 Engine：[验收](brush/wet.md#brush-wet-dual-engine-validation)。完整载色捕获和历史成功后整对采用、共享租约/取消/失败/stop及无像素拾色通过，6项新Actor与11项旧原生回归、Release/ABI通过。Qt参数输入首轮偶发失败、单项复核通过，保留日志且根因未定位；Qt涂抹通过。保存/原生准备和Qt组合入口仍待接，不能据此宣布公开组合或整体完成。

2026-10-16湿混双色实际绘画：[验收](brush/wet.md#brush-wet-dual-document-validation)。明确Rust Document入口与完整WetInk结束、四场隔离/共用27模式/饱和混色、分页起收笔双载色和实际网格预算/失败回滚通过；10项新函数（含216组常量对照及8组回放参考）/39项旧回归，Windows Release/ABI/Qt通过。Engine完整归还、IO/ABI准备及Qt组合仍待接，当前用户入口仍拒绝，不宣称整个系统完成。

2026-10-16湿混双载色状态：[验收](brush/wet.md#brush-wet-pair-validation)。主/第二二维载体按角色配置/清洗载色、工具独占整对租约与原子采用已实现；5项新数值和21项既有回归、Windows Release/ABI/Qt通过。Document双色贡献、Engine完整返回、起收笔检查点及IO/Qt组合尚待接，仍不开放湿混双色，不将本阶段当作用户功能完成。

2026-10-16起收笔 Qt：[验收](brush/wet.md#brush-taper-ui-validation)。完整 state18/关闭值/重置基准、ABI1.51入口和真实白色预览、在途捕获、像素历史/VBR1.22及重开均已接通，设置页提供距离和独立尺寸/opacity平滑曲线；Windows最小五项Qt通过。起收笔不再属于缺少用户入口的范围；其余湿混双色/橡皮、非分隔双笔刷、完整ABR/16位及VBR分组等不据此宣称完成。

2026-10-16工具栏参数追加：画笔/橡皮的流量、不透明度与各自压感复用当前预设，涂抹下拉改细分隔线；Windows Release 和最小三项 Qt 通过，见[验收](brush/ui.md#brush-toolbar-transfer-validation)。

2026-10-16用户范围修订：删除试画功能，保留自动预览；所有笔刷自动预览固定白色，不随双色、颜色动态、湿混、当前颜色或工具混合模式变色。下文历史试画/有色预览项以此为准，不再作为未完成门槛；实际绘画像素颜色与湿混载色仍独立验证。见[设计](../brush/ui/brush-white-preview-design.md)。

2026-10-15追加：双色重算由整瓦片改为确切变化像素，工作预算同步实际区域，1%密集输入与私有/共享身份回归及648组真实瓦片历史参考通过，见[双色性能](brush/dual.md#brush-dual-color-performance-validation)。固定CPU基准4.48–35.58倍，不代表Qt/设备总体手感。双色原生Qt入口和自动描边/复合光标仍待实施。

2026-10-15追加：双色配置state16/VBR1.14/behavior13、关闭配置/27模式、相对尺寸/平滑/PCHIP两笔真实像素及共享图片/原始来源交换已验证，见[双色IO](brush/dual.md#brush-dual-color-io-validation)。ABI1.47/Qt色彩入口暂拒，下一步重算范围优化及完整入口；不代表双色用户功能或整个系统完成。

2026-10-15追加：双色双笔刷separated-stroke-v1核心已有真实像素、独立/配对路径、溢出/顺序/半透明/一次整笔opacity、分页及失败原子回滚验收，见[双色核心](brush/dual.md#brush-dual-color-core-validation)。31项对应和旧覆盖回归通过；旧IO明确拒绝新非默认配置，格式/原生Qt/自动描边与复合光标尚未接入，不代表整体笔刷系统完成。

2026-10-15追加：第二笔尖相对尺寸的内核、state15/VBR1.13及ABI1.47原生Qt入口已接通，见[尺寸内核](brush/dual.md#brush-dual-size-validation)、[尺寸IO](brush/dual.md#brush-dual-size-io-validation)、[尺寸入口](brush/ui.md#brush-dual-size-ui-validation)。DPR1/2真实控件/预览/在途像素、关闭重开/基准重置、VBR与ABI验证通过；仍只执行灰度覆盖，双色叠放/溢出/自动描边未完成。该阶段不能替代收尖、湿混、完整ABR与整体设备/跨平台验收。

状态：2026-10-13，分阶段实施。程序笔尖验收见 [阶段结果](brush/core.md#brush-tip-validation)；VBR 程序子集结果见 [阶段结果](brush/vbr.md#vbr-procedural-validation)。以下为完整系统的验收计划，不能以局部结果代替全部通过。

设计：[brush-system-design.md](../planning/brush-system-design.md)；格式：[vbr-format-design.md](../brush/vbr/vbr-format-design.md)。各实施阶段在本文件追加真实结果、命令、环境和限制，不把计划改写成“已通过”。

双笔刷准备桥见 [brush-dual-bridge-validation.md](brush/dual.md#brush-dual-bridge-validation)：第二资源准确采用、在途保持、闲置释放/重建已补。IO见 [brush-dual-io-validation.md](brush/dual.md#brush-dual-io-validation)，路径见 [brush-dual-path-validation.md](brush/dual.md#brush-dual-path-validation)，覆盖核心见 [brush-dual-validation.md](brush/dual.md#brush-dual-validation)。原生Qt和资源导出已接，见 [brush-dual-ui-validation.md](brush/ui.md#brush-dual-ui-validation)；组合轮廓/PS核验与完整系统范围仍待后续。

纹理原生Qt结果见 [brush-texture-ui-validation.md](brush/ui.md#brush-texture-ui-validation)：ABI1.42/纹理分类、捕获目标资源导入、真实像素历史、state11/VBR1.9与来源并集已完成。准备生命周期见 [brush-texture-bridge-validation.md](brush/texture.md#brush-texture-bridge-validation)。双笔刷、平滑、湿混、完整ABR映射、VBR扩展和总体性能验收仍待后续，不代表整体完成。

### 1. 定义、迁移与资源

- Rust：定义范围、非法浮点、资源缺失、曲线非法点、能力/profile/版本拒绝；快照在预设切换/资源删除后仍供已开始的笔触使用；预算与缓存失效。
- 旧预设迁移：活动预设、每支笔刷独立大小、间距与不透明度保持（最新用户要求覆盖旧共享尺寸断言）；坏数据不覆盖原库；旧圆笔覆盖与历史语义保持；普通绘画/擦除按最新整笔透明度上限验收。
- FFI：新导出的参数复制、句柄归属/生命周期、销毁时的在途任务、大小/reserved 校验、错误码、旧 DTO 及旧导出兼容；cbindgen 头严格字节检查。
- IO：VBR 往返定义、共享资源、顺序和版本；规范化保存幂等；失败/取消无半成品；未知字段有界保留。
- 非法包：路径穿越/别名/大小写冲突、重复条目、符号链接、错误哈希、解压/图片/JSON/计数上限、截断及缺失资源；拒绝前不进行超预算分配。

### 2. 真实笔触与手感

建立固定轨迹集：慢速圆弧、快速折线、压力渐变、压力尖峰、停顿、轻压起笔、抬笔收尖、倾斜侧锋、旋转跨角度边界。

- 关闭时间动态时，同一路径的不同事件分段应产生相同印章；启用时间模式后按时间积分验证，不以设备事件频率改变流量。
- 压力/位置平滑、收尖、曲线、散布及固定随机种子分别验证；鼠标缺失通道有明确回退。
- 绘画、擦除、涂抹同一笔尖覆盖；图片笔尖孔洞、纹理相位、双笔尖、流量与整笔透明度以真实像素断言验证。
- 选区 AA/羽化、偏移图层、蒙版目标、透明锁/完全锁/祖先锁、剪贴和组穿透不被新执行路径破坏。
- 每笔只有一条历史；取消、资源/磁盘失败、退出中止恢复真实像素；撤销/重做不依赖预设当前状态或重新随机采样。

原生硬件验收记录设备、驱动、报告能力、显示刷新率、DPR、平滑设置及引擎参数。模拟轨迹不能代替真实数位笔手感验收；没有相应设备的平台标为未验证。

### 3. 湿混与 ABR

- 湿混：载色消耗、清洗/重新载色、多色拾取、二维载色、透明底、边界、跨瓦片、合成取样只写目标层。验证每印章“先读后写”、后续印章可读取之前结果。
- 工具：涂抹保持独立 R 工具和既有参数；选预设不切换工具；同笔内参数修改不改变已捕获定义。
- ABR：按实际文件版本和能力建立合法样本库，涵盖程序/图片笔尖、动态、纹理、双笔刷及混合的支持边界；记录样本来源与可使用授权。
- 每个 ABR 样本检查真实笔尖资源、转换后的参数及引擎笔触；不以缩略图存在或解析成功作为绘画兼容通过。
- 不支持与近似项报告完整，保存 VBR 后资源独立；不支持的启用能力不能静默替换成普通圆笔。

### 4. 设置界面与预览

原生 Qt 覆盖停靠、普通浮窗、图标展开及至少 DPR 1/2：

- 左侧分类、独立功能开关、右侧参数与曲线、固定底部预览；关闭模块保留编辑值，不影响绘画。
- 笔刷库、设置页、工具详情栏及多个面板实例同步同一状态；切换笔刷不串参数或改变工具。
- 真实点击搜索/数值/曲线，工具/快捷键恢复；原生窗口切换后仍可输入，不能用强制焦点调用掩盖问题。
- 悬停提示延迟 1000ms；右侧滚动、窄宽度替代布局、分类/滚动/尺寸持久化。
- 后台真实预览覆盖线条、模拟压力、双色/颜色动态/湿混，所有输出固定白色并保留alpha；过期 token 不覆盖新结果；主文档 revision、dirty、历史不变。
- 产品界面仅出现已实施参数；没有“可点击但不执行”的功能入口。

### 5. 笔刷描边光标

- 圆、椭圆、旋转图片笔尖及带孔洞/多个连通区域的轮廓；鼠标标称尺寸、数位笔已知倾斜/旋转和落笔压力。
- 黑白双线/自定义线宽、中心十字、图片透明预览、仅悬停/绘画显示开关及全局设置恢复；VBR 不包含这些偏好。
- 缩放、平移、DPR、跨屏、浮动画布以及选预设后的轮廓同步；描边屏幕宽度不随文档缩放改变。
- 缓存命中时移动不重复提取轮廓；资源变更失效；缓存与简化误差有界。
- Alt、Ctrl、空格、Caps Lock、液化/自由变换接管；移出/失活隐藏；预览不进入任何导出/图层/缩略图或历史。

### 6. 性能与后端

普通圆笔、1% 间距线稿笔、巨大笔尖、复杂纹理、散布/双笔刷、湿混分别测量。记录输入到可见帧延迟、GUI tick p50/p95/p99、印章吞吐、瓦片驻留与历史暂存、轮廓/资源缓存峰值、长笔触稳定性。不能把 GUI tick 当成完整笔触延迟。

实施开始前保存同机同图同轨迹基线；不同配置结果不能直接比较。普通圆笔快路径要求无明显回退，具体量化门槛与高级笔刷预算在取得基线后固定并写入阶段记录。性能验证不能通过降低质量、静默增加间距、丢失输入或关闭选区通过。

后续 GPU 以相同 DabCommand、资源和取样顺序对比 CPU；记录容差，验证湿混顺序、取消、失败回退、读回提交及跨后端撤销的精确像素恢复。后端切换不得中途改变已开始笔触的语义。

### 7. 阶段结果记录模板

每阶段写明：完成能力/未完成能力、行为版本和 ABI 变化、相关 Rust/IO/FFI/Qt 测试命令与结果、原生截图/真实笔触与性能证据、跨平台/硬件限制、迁移及回退情况。沿用 `python tools/check.py` 作为仓库统一入口；用户要求最小测试时运行实际相关测试，并明确未运行全量，不能宣称完整通过。尚未存在的 Python 层不添加虚假 pytest。

本轮仅完成设计文档与上下文路由，功能实施尚未开始。

散布原生Qt阶段：ABI1.39/state8/VBR1.6/behavior5，见 [设计](../brush/ui/brush-scatter-ui-design.md) / [验收](brush/ui.md#brush-scatter-ui-validation)。分类参数、准确捕获、图片/来源交换、DPR1/2与ABI已验证。实体数位板、跨平台、其他动态与湿混仍未验收；不是完整系统通过。

形状抖动内核阶段：见 [设计](../brush/dynamics/brush-shape-jitter-design.md) / [验收](brush/dynamics.md#brush-shape-jitter-validation)。独立随机域/大小角度圆度/图片和四类写入/确定性真实像素已验证；保存/VBR/Qt入口尚未接，旧入口拒绝新配置，完整系统继续后续。

形状抖动IO阶段：state9/VBR1.7/behavior6，见 [验收](brush/dynamics.md#brush-shape-jitter-io-validation)。完整种子、关闭配置、组合两笔真实像素和来源保持已验证；原生Qt待接，旧包入口暂拒绝新对象，完整系统继续后续。

形状抖动原生Qt阶段：ABI1.40/state9/VBR1.7，见 [验收](brush/ui.md#brush-shape-jitter-ui-validation)。子页/实际输入与预览/捕获笔触、完整种子和最高目录版本、图片来源交换、DPR1/2与ABI已验证；其他动态/纹理/双笔刷/湿混及完整ABR仍待后续。

颜色动态内核阶段：见 [设计](../brush/dynamics/brush-color-dynamics-design.md) / [验收](brush/dynamics.md#brush-color-dynamics-validation)。两色/HSV和真实多色覆盖/压力上限/分页/历史已验证，状态/VBR/用户背景原生传入/Qt尚未接，完整系统继续后续。

颜色动态IO阶段：state10/VBR1.8/behavior7，见 [验收](brush/core.md#brush-color-io-validation)。模型/完整seed/关闭频率、真实两笔与图片来源还原已验证；原生背景与Qt待接，旧package暂拒绝新字段；完整系统继续后续。

颜色动态原生Qt阶段：ABI1.41、state10/VBR1.8，见 [验收](brush/ui.md#brush-color-ui-validation)。真实两色捕获/预览/绘画与关闭可编辑、保存交换/图片来源/DPR1/2/ABI已验证；模型语义明确，PS真实颜色兼容、纹理/双笔刷/湿混及其他全系统范围继续后续。

纹理内核阶段：见 [设计](../brush/texture/brush-texture-design.md) / [验收](brush/texture.md#brush-texture-validation)。文档纸纹/局部纹理、真实四类覆盖/周期边界/资源预算/历史已验证；资源IO/VBR/原生Qt尚未接、其余纹理组合/双笔刷/湿混与完整系统继续后续。

纹理IO阶段：state11/VBR1.9，见 [验收](brush/texture.md#brush-texture-io-validation)。资源共享/周期mip预算、真实恢复/完整来源及6145条目边界已验证；原生Qt待接，完整系统继续后续。

双笔刷原生Qt阶段：ABI1.43/state12/VBR1.10，见 [设计](../brush/ui/brush-dual-ui-design.md) / [验收](brush/ui.md#brush-dual-ui-validation)。四子页/完整第二配置与捕获导入、实际尺寸比例预览、真实像素/历史和新目录资源交换已验证，库包临时拒绝解除；组合光标、平滑、湿混与ABR完整映射继续后续。

双色复合/自动描边扩展已获用户确认，设计见 [brush-dual-color-extension-design.md](../brush/dual/brush-dual-color-extension-design.md)。第二颜色、相对尺寸/溢出/正常合成/前后顺序、整笔贡献与两种压感边宽均纳入后续验收；交叉和回笔不能出现后印章描边盖进主线，整笔透明度只应用一次。现未实现、未验证，等待用户再次发令。

时间平滑内核阶段：见 [验收](brush/dynamics.md#brush-smoothing-validation)，固定网格和实际共用写入/预算/取消/分页历史已验证，状态与原生Qt入口及起收笔待接；非默认旧保存明确拒绝。完整系统范围继续后续。

重置预设阶段：设置按钮及完整独立基准/真实持久化重开/资源恢复与捕获笔触已验证，见 [验收](brush/ui.md#brush-reset-validation)。双色新配置仍待实现，完整系统继续后续。

画笔颜色混合内核阶段：27种目标颜色写入/整笔限制/蒙版与透明锁/复杂组合及分页历史已验证，见 [验收](brush/core.md#brush-blend-validation)。原生Qt工具状态/菜单/预览仍待接入，不代表普通画笔混合完整用户功能或双色系统已完成。

画笔混合原生入口阶段：ABI1.44、新模式捕获DTO/准确准备/两色复制与真实历史及旧入口兼容已验证，见 [验收](brush/core.md#brush-blend-abi-validation)。Qt工具栏/持久状态和有色底预览待接，完整系统继续后续。

当前追加阶段：画笔混合Qt工具状态/菜单/真实有色底预览已接入，见[验收](brush/ui.md#brush-blend-ui-validation)。自动平滑压感曲线ABI1.45/state13/VBR1.11/behavior10及统一原生采样已接入，见[验收](brush/dynamics.md#brush-pressure-smooth-validation)；编辑后自动平滑，旧未编辑模型保留。重置预设移至右侧参数末尾/固定预览上方。历史阶段的“待接”描述保留当时状态，以此最新条目为准。双色扩展、湿混和完整笔刷系统继续后续。

最新用户修正及混合性能阶段：工具下拉跨原生面板置顶；笔刷预览固定正常，不随工具混合切换。主/第二饱和覆盖跳过与圆尖平方距离快路径已验证，见[验收](brush/wet.md#brush-mix-performance-validation)。之前“有色底跟随模式”的预览设计被本轮用户要求取代。时间平滑IO/Qt、双色扩展、湿混和全系统范围继续后续。

时间平滑IO最新阶段：state14/VBR1.12/behavior11保存完整开关/参数，双流压感及来源图片真实笔触往返已验证，见[验收](brush/dynamics.md#brush-smoothing-io-validation)。旧ABI1.45/Qt暂拒新配置，下一阶段接完整原生桥和设置；收尖、双色与湿混等完整目标保持。

时间平滑原生Qt最新阶段：ABI1.46完整设置、关闭配置/基准、真实时间预览/在途捕获及VBR/保存重开已接，见[验收](brush/ui.md#brush-smoothing-ui-validation)。前阶段准备/库包临时拒绝已解除；收尖、双色复合、湿混与高级ABR等全系统范围继续后续。

双色原生Qt入口最新阶段：ABI1.48、完整state16/VBR1.14、五个双笔刷子页、主/第二27贡献模式、实际两色预览与捕获/独立客户端像素/历史/关闭重开，见[验收](brush/ui.md#brush-dual-color-ui-validation)。重置仅保留来源与兼容分类末尾。自动描边、复合光标、收尖、非分隔绘制、湿混及高级ABR等目标继续后续。

自动描边预设阶段：双色页创建跟随压感/固定边宽独立用户预设，复用已完成模型，不新增ABI或VBR字段；完整基准与1024上限、真实两种压力边宽/交叉/opacity/捕获/独立VBR像素/历史，见[验收](brush/ui.md#brush-auto-outline-validation)。复合光标、非分隔绘制、收尖、湿混与高级ABR继续后续。

复合笔尖原生几何阶段：ABI1.49新增非阻塞双姿态读取，主/第二压力设备、图片与有效溢出标志和准确修订寿命保持，见[验收](brush/input.md#brush-composite-pose-validation)。Qt当前仍走旧主姿态读取，双轮廓及第二图片轮廓待下一阶段；不视为完整复合光标完成。

可选基础复合光标Qt已接通，默认关闭、全局保存且不进VBR，第二动态/图片与在途捕获、DPR1/2及原单笔尖回归见[验收](brush/ui.md#brush-composite-cursor-ui-validation)。不含随机印章或整笔面积预演；非分隔、收尖、湿混和高级ABR等继续后续。

二维湿混数值载色组件已实现，7项Rust像素/数值回归及clippy通过，见[验收](brush/wet.md#brush-wet-carrier-validation)。支持真实二维拾色/混合/沉积、透明底、距离消耗和清洗/重载，尚未接文档事务/历史、预算/图层取样、预设交换或Qt；不是可用湿混工具或完整系统通过。

湿混真实Document阶段已接通Rust专用起笔/结束和载色返回，12项真实文档用例、3项故障/预算用例及相关旧画笔/ABI/Qt回归通过，见[验收](brush/wet.md#brush-wet-document-validation)。取样源、选区/蒙版/锁、分页账本和历史已执行；尚无湿混参数IO/ABI/Qt入口，颜色动态/双色组合仍暂拒，完整目标继续后续。

湿混颜色动态阶段：真实沉积后复用linear-hsv-v1，保持alpha与工具载体隔离；35项相关Rust用例、Debug/Release旧算法位级参考及Release/ABI/Qt回归通过，见[验收](brush/wet.md#brush-wet-color-validation)。解除上一阶段颜色动态临时拒绝，双色湿混及完整IO/ABI/Qt和自动清洗重载仍待完成。

湿混统一设置与载色策略阶段：Rust预设/定义/编译快照和配置起笔已接autoClean/autoLoad/allLayers及WetMix，真实两笔保色/重采样/捕获与回滚，47项相关Rust及Release/ABI/Qt回归通过，见[验收](brush/wet.md#brush-wet-settings-validation)。旧IO明确拒绝非默认湿混防丢值；完整交换、桥/Qt、工具持有与手动载色操作仍需继续。

湿混保存交换阶段：state17/VBR1.15/behavior14完整wetMix、关闭值与策略、真实跨笔载色/像素/历史和图片/ABR来源保持，29项相关Rust、Schema解释器及Release/ABI/Qt回归通过，见[验收](brush/wet.md#brush-wet-io-validation)。原生准备与包入口暂拒新配置防旧Qt丢值，完整执行桥/设置/预览/基准与工具所有权继续下一阶段。

湿混共享工具与原生会话阶段：WetTool/WetLease隔离预设、文档历史和工具载色，原生Engine配置起笔并仅成功结束后采用；23项相关Rust、Release/ABI/Qt普通绘画回归通过，见[验收](brush/wet.md#brush-wet-owner-validation)。当前无新C ABI，准备/包临时拒绝仍有效，外部共享工具句柄、资源桥与完整Qt湿混入口继续后续。

湿混原生ABI阶段：ABI1.50/WET_BRUSH共享工具create/destroy/状态/清洗/准备装载与会话绑定、新湿混state/库包入口，10项相关Rust、生成头/Release/C/C++及Qt普通笔刷回归通过，见[验收](brush/wet.md#brush-wet-abi-validation)。旧入口保留Unsupported保护；下一阶段完整Qt参数、基准/关闭值保存、跨文档工具寿命及实际有色预览，用户湿混界面尚未完成。

湿混Qt阶段：ABI1.50完整state17镜像/关闭值/基准/VBR，湿混分类/六比例/策略与手动动作、跨文档共享和独立真实有色预览已接；6项相关Qt功能回归、DPI2重复交互及Release/ABI通过，见[验收](brush/wet.md#brush-wet-qt-validation)。新版准备/包入口已使用，旧接口保护保留；湿混双色/Erase/Smudge、收尖、非分隔及高级ABR与整体验收继续后续，完整目标未完成。

二维湿混涂抹阶段：独立R工具复用二维载体、笔尖动态/纹理/灰度双路径与原生租约，工具强度压感/取样及手指策略、透明搬运/选区/蒙版/锁/历史已执行，见[验收](brush/wet.md#brush-wet-smudge-validation)。关闭湿混保留旧涂抹，无ABI/格式变化；湿混双色/橡皮、收尖、非分隔、高级ABR和整体验收仍待后续。

湿混涂抹高DPI复查：已记录原生鼠标事件与QtTest输入交错的证据，仅对既有悬停计时测试做局部输入隔离，产品代码不变；环境缩放倍率2的原生窗口2项功能用例连续3次通过，倍率1的3项相关用例通过。此前待查结果及追加证据见[湿混涂抹验收](brush/wet.md#原生高-dpi-悬停复查)，不把配置倍率混称硬件DPR；完整笔刷系统剩余范围不变。

ABR整笔不透明度阶段：基础转换器v2执行非100% Opct并标明来源版本，保持v1不可变记录/基准/报告；VBR1.16新旧来源混合/最高版本与降级拒绝、真实密集往返像素/历史及Qt导入/重置/全新库交换已验证，见[验收](brush/abr.md#abr-opacity-validation)。未使用新行为保持原转换器/包需求，无ABI/state变化；完整ABR动态/16位、湿混双色/橡皮、收尖/非分隔等仍未完成。

ABR笔压动态阶段：转换器v3执行尺寸/流量/opacity笔压与独立最低比例，来源record1/交接JSON2/VBR1.17及旧来源字节保持、三代混合最高版本/降级拒绝、Qt真实低压力像素/历史/重置与新库交换和重开已验证，见[验收](brush/abr.md#abr-pressure-validation)。35项相关IO、12项FFI、4项Qt功能、Schema及Release/C/C++通过；无新C ABI/state，完整ABR动态/16位、湿混双色/橡皮、收尖/非分隔和整体验收仍待后续，目标未完成。

真实ABR语料/分节对齐阶段：修复真实Photoshop文件节间/末尾填充，加入CC0 Myer148与两个MIT自作者PS探针，全部150项原覆盖/来源身份保持、代表笔尖真实绘画/历史，公开FFI148整包与Qt用户入口/新库VBR像素一致通过，见[验收](brush/abr.md#abr-real-corpus-validation)。原外部诊断更新并运行新压感路径。许可真实8位语料已有常规回归；16位调查发现上游字节序分歧，仍明确未支持，不能推定16位或PS完整笔触等效已完成。其他完整目标范围继续后续。

### 当前平台验收顺序（2026-10-15用户确认）

当前主要针对Windows平台完成实现与阶段验收，相关最小测试通过后提交/推送并更新Windows开发版。macOS/Linux及跨平台一致性验收后置，不作为当前阶段提交门槛；其结果仍明确标为待验收，不凭Windows通过推定其他平台已通过。

ABR散布导入阶段：converter4/record1/交接JSON3/VBR1.18，单/双轴、数量及抖动、完整关闭配置、压力与图片组合真实两笔及历史，旧三代基准/报告和四代交换字节保持，Qt导入/重置/保存与新库逐像素回归通过，见[验收](brush/abr.md#abr-scatter-conversion-validation)。Windows相关IO42项、FFI5项、外部诊断/Schema、Qt3功能与Release/ABI通过；PS随机分布标近似，设备散布控制与完整高级ABR/16位、湿混双色/橡皮、收尖/非分隔等继续后续。跨平台验收按用户要求后置，不作为当前阶段门槛。

ABR颜色动态阶段：converter5/record1/交接JSON4/VBR1.19，前景背景/HSV与逐笔逐印章、完整关闭配置、五代来源字节/最高版本与降级拒绝，Qt真实两色导入/编辑重置/新库像素及重开已验证，见[验收](brush/abr.md#abr-color-conversion-validation)。Windows相关IO46项、FFI6项、Qt3功能与Release/ABI/Schema通过；纯度/设备颜色控制和完整PS视觉核对仍待后续。

ABR形状抖动阶段：converter6/record1/交接JSON5/VBR1.20，尺寸/角度/圆度随机及最低比例、关闭和缺省配置、压力散布颜色组合真实两笔、六代来源字节/最高版本/降级和Qt新库像素已验证，见[验收](brush/abr.md#abr-shape-conversion-validation)。Windows相关IO51项、FFI7项、Qt3功能、Release/ABI/Schema/外部基础诊断通过；随机/下限叠加标近似，设备形状控制和完整ABR/16位、湿混双色/橡皮、收尖/非分隔等继续后续。跨平台验收后置，完整目标未完成。

2026-10-16 Windows输入修复：针对用户Windows Ink入点后悬停轮廓回跳/双光标，以及鼠标和笔点击模式菜单却落笔，补充笔输入所有权、Quick帧同步Hover隔离、原生光标先捕获后切换、菜单窗口坐标路由/透明模态屏障及不激活的兼容宿主。Release/生成头与环境倍率1/2相关Qt验收通过（13/9 passed），见[验收](brush/input.md#windows-input-menu-validation)。实体驱动与实际Qt6.5未认证，跨平台后置，无ABI或格式变化；完整笔刷系统其余范围继续后续。

ABR设备形状阶段：converter7/record1/交接JSON6/VBR1.21，方向/笔旋转/倾斜角度与圆度映射既有TipDynamics，独立压力/随机/散布/颜色组合、旧六代来源字节和七代最高版本/降级、Qt编辑重置/新库真实设备像素及重开已验证，见[验收](brush/abr.md#abr-device-conversion-validation)。Windows相关IO56项、FFI8项、Qt3功能与Release/ABI/Schema通过；PS设备公式与下限换算标近似，关闭设备只保留原来源，完整ABR/16位和其他高级动态、湿混双色/橡皮、收尖/非分隔、VBR分组及整体验收继续后续。完整目标未完成，跨平台后置。

2026-10-16用户平滑收尾修订：保留拖绳距离，抬笔停在当前笔画末端，不补线；删除旧512步追赶/原始终点强连，不自动补压力。同步Ctrl++/Ctrl+-主窗/浮窗/文本保护、前景/背景及历史色正常关闭重启保存、多文档单写入者同步。Rust8、IO4、Qt6功能及Release/Clippy/ABI通过，见[验收](brush/ui.md#brush-follow-color-zoom-validation)。无ABI或格式版本变化，其他完整目标范围继续后续。

2026-10-16自动预览修订：程序/图片/颜色动态/双色/湿混均固定白色并保留真实alpha，当前两色不再使缓存失效；五类配置实际工作区逐像素、五项相关既有功能、Release/生成头/ABI通过，见[验收](brush/ui.md#brush-white-preview-validation)。用户取消试画，未接入代码和入口已删除并从目标移除；真实绘画颜色、载色、历史及全局颜色保存保持。其他完整系统范围继续后续。

2026-10-16起收笔数值/调度阶段：独立尺寸与opacity曲线、最低值/重叠、双流全局弧长、只保留活动笔尾的事务准备/采用已实现，10项相关Rust测试与Clippy通过，见[验收](brush/wet.md#brush-taper-kernel-validation)。这是待接入的执行内核，不是用户可用的起收笔功能；Document实际像素回算/检查点/历史、持久化/原生/Qt仍待完成，无ABI或格式变化。其余完整系统范围保持，跨平台后置。

2026-10-16起收笔实际绘画阶段：Rust明确入口、有界活动笔尾图层/两份贡献场及执行检查点、随机/单双流/双色/湿混涂抹、原子单历史和失败整笔回滚已接，见[验收](brush/wet.md#brush-taper-document-validation)。10项新用例含40组一次性参考像素与载色，8项平滑、52项相关集成及Windows Release/Clippy/ABI/Qt通过。起收笔预设/基准/state/VBR、原生及Qt参数仍待接，不宣称界面功能已完成，无ABI或格式变化；完整ABR/16位、湿混双色/橡皮、非分隔和VBR分组等完整范围保持。

2026-10-16起收笔保存阶段：不可变预设/state18/VBR1.22/behavior15、启用/关闭完整曲线与舍入前严格验证、默认旧版本和混包最高需求、真实两笔/载色/来源与新资源目录交换已接，见[验收](brush/wet.md#brush-taper-io-validation)。新增6项IO、相关旧回归12项、新增原生保护1项、Schema及Windows Release/Clippy/ABI/Qt通过。ABI1.50和旧Qt入口暂拒新配置；明确支持的新原生准备/包接口、Qt镜像/重置基准/设置与白色预览继续后续，尚无起收笔界面入口。完整目标其余范围保持。

2026-10-16起收笔原生阶段：ABI1.51/STROKE_TAPER、显式state18准备和VBR1.22包读写、准确票据/旧图片修订重建与真实异步两笔/湿混载色/历史已接，见[验收](brush/wet.md#brush-taper-abi-validation)。6项公开API（新3/旧湿混3）、2项旧入口保护及Windows Release/Clippy/C/C++/Qt相关回归通过。旧入口保护继续保留；Qt镜像/关闭值/重置基准、设置与白色预览参数尚待接，仍无起收笔界面入口；完整系统其余范围不变。

2026-10-16湿混双色原生阶段：ABI1.52/WET_DUAL_COLOR，完整state19准备/VBR1.23包、双角色原子状态及手动装载、准确图片修订重建与真实两笔像素/载色/历史已接，见[设计](../brush/wet/brush-wet-dual-abi-design.md)与[验收](brush/wet.md#brush-wet-dual-abi-validation)。新3旧6公开API、10核心/7原生及Windows Release/Clippy/4ABI/Qt通过；旧入口保护保留，Qt镜像/关闭值/基准/白色预览及组合入口仍待接，不宣称用户界面已支持。其余完整范围保持，跨平台后置。

2026-10-16湿混双色Qt阶段：完整state19镜像/关闭配置/复制和resetState、新ABI1.52准备及VBR1.23包、两色手动装载和隔离白色预览已接通，真实绘画/历史/图片三资源用途与新目录导入重开像素验证见[验收](brush/wet.md#brush-wet-dual-ui-validation)。Windows新3旧6Qt、环境倍率2/Release/ABI通过；旧入口拒绝保护保留。大跨度密集图片输入仍会触发预算回滚，分块调度未实现；原参数输入偶发问题未定位。完整剩余范围见[功能清单](../planning/brush-system-remaining.md)，用户要求本阶段完成后等待指示。

2026-10-16输入分页数值/预算阶段：原始段的主副有序印章、弧长/设备插值与间距余量、只读准备/成功采用的有界事件页已实现；Document预算提取共用权重而保持旧限制。9项新测试（含14400组旧预算分类）及相关真实湿混/起收笔旧回归、Windows Release/Clippy/ABI通过，见[设计](../brush/input/brush-input-paging-design.md)及[验收](brush/input.md#brush-input-paging-kernel-validation)。尚未接Document像素/笔尾和Actor调度，不宣称画布64px密集输入已修复；用户已恢复推进，整体Windows设备手感由用户自行验收。

2026-10-17输入分页Document阶段：明确Rust输入/继续/结束入口、真实主副写入与活动尾有界重放、一次滤波、完整载色及单历史/失败回滚已实现，13项新Document、10调度及相关旧核心/原生、Windows Release/Clippy/ABI通过，见[设计](../brush/input/brush-input-paging-document-design.md)和[验收](brush/input.md#brush-input-paging-document-validation)。原64px在新Rust入口完成并对照一次性参考；Actor与公开Qt尚未接，不宣称用户画布问题已修复。无ABI/格式变化；整体设备手感由用户验收。

2026-10-17输入分页Actor阶段：实际Move/End接通Document有界页，完成水位/笔尾发布/单历史与双载色采用保持，邮箱及暂存共同限额、页间取消/重建/stop和屏障顺序已接。原64px单输入经公开API和Qt新目录交换重开对照通过；任务8项、新Actor6项及相关原生/公开回归、Windows Release/Clippy/4 ABI/Qt通过，见[设计](../brush/input/brush-input-paging-actor-design.md)及[验收](brush/input.md#brush-input-paging-actor-validation)。无ABI/格式变化；大笔刷性能并非全部完成，单印章及总输入预算保持，整体设备手感由用户验收。

2026-10-17湿混双色贡献场性能：主/第二几何与RGBA场合并覆盖遍历、零覆盖跳过无效颜色采样，保留独立日记/COW及饱和后继续混色。162组原两遍路径逐场/像素/载色对照、起收笔分页及相关回归通过；8组固定Release基准摘要相同，耗时减少4.1%至29.5%，不能外推所有场景。见[设计](../brush/wet/brush-wet-field-performance-design.md)及[验收](brush/wet.md#brush-wet-field-performance-validation)。无ABI/格式变化，单印章和总工作预算保持。

2026-10-17图片光标原生阶段：实际覆盖的白色/alpha图、双线性面积积分及8项有界PNG资源缓存、ABI1.53查询与容量/生命周期已实现。新内核5项、资源9项/公开3项及旧轮廓4项、相关Clippy通过，见[设计](../brush/ui/brush-cursor-image-design.md)及[验收](brush/ui.md#brush-cursor-image-validation)。无state/VBR变化；Qt显示开关、透明度全局保存及在途身份消费尚未接，不宣称用户入口已完成。

2026-10-17图片光标Qt阶段：ABI1.53白色PNG后台消费、默认关闭/25%可调全局偏好、当前与在途主副最多4身份、工具/简化/仅悬停及独立轮廓显示已接；主副捕获/重开恢复、失败合法状态回退、多文档同步和重启保存、实际窗口像素叠加通过。见[设计](../brush/ui/brush-cursor-image-ui-design.md)及[验收](brush/ui.md#brush-cursor-image-ui-validation)。Windows新2旧4 Qt、环境倍率2新2、Release/4 ABI通过，无ABI/格式变化；随机/纸纹/最终混色预演不属于基础图片模式，其他完整目标继续。

2026-10-17笔刷分组Rust目录阶段：不可变稳定ID组织/有序根及子项/DFS投影、原子建组改名移动/解组及受保护级联删除、同组复制导入与捕获保持已接；新6集成+1修订边界/旧5目录、IO5/原生2及Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-design.md)及[验收](brush/library.md#brush-groups-kernel-validation)。旧状态编码有组时明确拒绝，未接分组保存交换/原生及Qt，不宣称用户入口完成；无ABI/state/VBR版本变化。

2026-10-17分组状态阶段：有界ordered-tree-v1 DTO/state20已实现，空组/显式顺序/关闭参数及真实三图片用途/ABR来源跨新目录两笔像素载色历史往返；最终IO20项、新旧原生四入口保护1项及Schema/Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-state-design.md)及[验收](brush/library.md#brush-groups-state-validation)。平目录旧字节保持；旧原生有组明确拒绝。无ABI或VBR版本变化，VBR分组清单/整树映射/原生和Qt仍待接，不宣称用户分组完成。

2026-10-17分组VBR阶段：VBR1.24组织清单/空组与顺序、原子整树副本ID映射已接，三图片用途/ABR来源及真实两笔像素载色历史保持；IO33项、新四类旧读写保护1项、Schema/Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-vbr-design.md)及[验收](brush/library.md#brush-groups-vbr-validation)。平包旧字节保持，无ABI/state变化；目标库原子合并/完整原生交接/Qt仍待接，不宣称分组用户入口完成。

2026-10-17分组目标目录合并阶段：Core支持完整有序子树在根/指定组位置原子合并、跨角色身份/合并深度容量与资源预算预检、单修订及失败保持；VBR真实资源和来源内存桥已接，两笔像素/双载色/历史保持。新核心4/旧11/修订1、IO21及Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-merge-design.md)及[验收](brush/library.md#brush-groups-merge-validation)。无ABI/state/VBR变化；资源文件耐久事务、完整原生交接/Qt仍待接，不宣称分组用户入口完成。

2026-10-17分组资源发布阶段：候选目录先完整合并预检、包内PNG与来源先落盘后采用；故障保留原目录/共享文件，真实新目录state/组织与两笔像素载色历史恢复通过。IO40、Clippy/Windows Release/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-persist-design.md)及[验收](brush/library.md#brush-groups-persist-validation)。无ABI/state/VBR变化；失败可能保留合法未引用公共缓存，不声称多文件整体回滚/GC。完整原生交接/Qt及重置基准全链仍待接。

2026-10-17分组状态原生阶段：ABI1.54/GROUP_STATE及显式state20准备入口、完整关闭配置/准确票据/图片来源和冷重建、mutate采用及真实两笔/载色/历史通过。公开新2/原生1/旧保护5/旧公开3及Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-abi-design.md)及[验收](brush/library.md#brush-groups-abi-validation)。state/VBR不变；旧四准备/包保护保留，分组包专用原生交接/组织命令/Qt及重置基准仍待接。ABR纹理执行映射仍未支持，兼容报告与来源保留不等于已执行。

2026-10-17分组包原生阶段：ABI1.55/GROUP_PACKAGE及ordered-package-v1完整交接、2MiB与投影验证、容量探测无资源安装、实际图片/ABR来源读写与原子保存、state20专用准备串联已接。IO33/新原生1/旧保护5/旧公开3/Schema及Windows Release/Clippy/4 ABI/旧Qt2通过，见[设计](../brush/library/brush-groups-package-design.md)及[验收](brush/library.md#brush-groups-package-validation)。state20/VBR1.24不变；旧四包保护保持，Qt副本树合并/完整镜像/重置基准及分组管理仍待接，不宣称用户分组已完成。

2026-10-18 ABR纹理阶段：本地有界`patt` 8/16位raw/RLE解码、`Txtr`参数与预设索引关联、八种已支持覆盖模式（含VBR1.25 `CBrn`颜色加深）、VBR1.26亮度/对比度、VBR1.27纹理来源version2/逐印章深度动态与Qt来源恢复、纹理资源持久化、converterVersion8与handoff v7、Qt state11/21导入已接；真实图案像素/历史、公开ABI、旧ABR回归、Windows Qt与严格Clippy通过，见[设计](../brush/abr/abr-texture-design.md)及[验收](brush/abr.md#abr-texture-validation)。其余未定义模式仍未执行，16位笔尖仍拒绝；完整PS对照继续后续。
2026-10-17分组Qt状态阶段：ABI1.54 state20 在 BrushLibrary、PaintCoreClient 和持久化回写之间完整镜像，严格错误保持、空组/顺序、复制删除、平包与 ABR 根追加、重置基准和重启恢复通过；画笔库面板的只读组树、层级缩进及搜索父组保留已接，Release 构建及四项 Qt 最小测试通过，见[设计](../brush/library/brush-groups-qt-state-design.md)及[验收](brush/library.md#brush-groups-qt-state-validation)。建组/改名/拖动/解组、Qt 分组包整树副本合并/范围导出仍待接。ABR 纹理资源导入和来源保留不代表内部纹理执行映射已完成。
2026-10-17纹理混合模式阶段：核心和 Qt 新增 `normal`、`multiply`、`darken`、`lighten`、`subtract`、`difference`、`screen`，旧 state/VBR 缺省规范化为 normal；核心纹理、真实 state/VBR 资源交换、Qt 导入/预览/绘画/导出回归及 Release 通过，见[设计](../brush/texture/brush-texture-mode-design.md)及[验收](brush/texture.md#brush-texture-mode-validation)。模式作用于笔尖覆盖率组合，不直接替代最终画布混合；ABR 内部纹理字段映射仍待接。

2026-10-18速度动态阶段：state24/VBR1.30/behavior19新增`enabled/maxSpeed/size/flow/opacity`，速度由输入段文档距离和时间计算，尺寸同时作用于主笔尖与配对第二笔尖，流量和不透明度按同一冻结曲线执行。`paint-core brush_speed` 4项、`brush_dual` 9项、`brush_dual_color` 13项及`paint-io`速度/state/VBR最小回归通过；严格Clippy、格式检查和Windows Release Qt构建通过。Qt模型保存重开与“传递”页开关/上限交互通过，见[设计](../brush/dynamics/brush-speed-design.md)及[验收](brush/dynamics.md#brush-speed-validation)。未运行全量`tools/check.py`，ABR速度来源、任意动态矩阵、实体设备/跨平台和GPU仍未完成。

2026-10-18切向压力动态阶段：state25/VBR1.31/behavior20新增`tangent-v1`，对-1..1设备范围归一化后驱动尺寸、流量和整笔不透明度；`paint-core brush_tangent` 4项、速度/双笔尖回归、`paint-io brush_tangent_exchange` 1项、state/VBR回归通过，格式检查与严格Clippy、Windows Release Qt构建通过。Qt模型保存重开、QML开关/曲线和速度四项组合测试通过，见[设计](../brush/dynamics/brush-tangent-design.md)及[验收](brush/dynamics.md#brush-tangent-validation)。未运行全量`tools/check.py`，实体设备非零切向压力、ABR来源和跨平台仍未完成。

2026-10-18笔触距离动态阶段：state26/VBR1.32/behavior21新增`distance-v1`，按活动笔触累计文档距离驱动尺寸、流量和整笔不透明度；`paint-core brush_distance` 4项、速度/切向/双笔尖回归、`paint-io brush_distance_exchange` 1项、state/VBR回归通过，格式检查、严格Clippy和Windows Release Qt构建通过。Qt模型保存重开、QML开关/距离上限/曲线及六项动态组合测试通过，见[设计](../brush/dynamics/brush-distance-design.md)及[验收](brush/dynamics.md#brush-distance-validation)。未运行全量`tools/check.py`，ABR距离来源、实体设备和跨平台仍未完成。

2026-10-18大笔刷密集笔触性能阶段：普通不透明画笔、100%硬橡皮、纹理、图片笔尖和灰度双笔刷在普通混合、无动态颜色/彩色双笔刷/湿混/涂抹/蒙版/起收笔路径使用活动coverage账本跳过已完全覆盖像素。固定2048×2048、半径128、1%间距、240个8px输入基准前后RGBA摘要一致，优化前中位约1.33s、优化后约0.37s（另一次约0.34s）；`brush_opaque_repeat` 3项画笔/橡皮/纹理等价、`brush_texture`、`brush_opacity`、`document`、`paging`、`brush_dual`及动态回归通过，格式/Clippy通过。见[设计](../brush/performance/brush-large-dense-performance-design.md)及[验收](brush/performance.md#brush-large-dense-performance-validation)。该倍率不外推实体输入、彩色双笔刷/湿混或GPU；未运行全量`tools/check.py`。

2026-10-18倾斜幅度动态阶段：state27/VBR1.33/behavior22新增`tilt-v1`，以设备倾斜二维长度归一化驱动尺寸、流量和整笔不透明度；`paint-core brush_tilt` 3项、切向/距离/双笔尖回归、`paint-io brush_tilt_exchange` 1项、state/VBR回归通过，格式检查、严格Clippy和Windows Release Qt构建通过。Qt模型保存重开、QML开关/曲线及速度/切向/距离/倾斜共十项动态组合测试通过，见[设计](../brush/dynamics/brush-tilt-design.md)及[验收](brush/dynamics.md#brush-tilt-validation)。未运行全量`tools/check.py`，实体设备倾斜手感、ABR倾斜来源和跨平台仍未完成。

2026-10-18笔旋转动态阶段：state28/VBR1.34/behavior23新增`rotation-v1`，以设备旋转角整圈归一化驱动尺寸、流量和整笔不透明度；`paint-core brush_rotation` 3项、倾斜/距离/双笔尖回归、`paint-io brush_rotation_exchange` 1项、state/VBR回归通过，格式检查、严格Clippy和Windows Release Qt构建通过。Qt模型保存重开、QML开关/曲线及速度/切向/距离/倾斜/旋转共十二项动态组合测试通过，见[设计](../brush/dynamics/brush-rotation-design.md)及[验收](brush/dynamics.md#brush-rotation-validation)。未运行全量`tools/check.py`，实体设备旋转手感、ABR旋转来源和跨平台仍未完成。

2026-10-18笔触方向动态阶段：state29/VBR1.35/behavior24新增`direction-v1`，以输入段方向角整圈归一化驱动尺寸、流量和整笔不透明度；`paint-core brush_direction` 3项、旋转/倾斜/距离回归、`paint-io brush_direction_exchange` 1项、state/VBR回归通过，格式检查、严格Clippy和Windows Release Qt构建通过。Qt模型保存重开、QML开关/曲线及六类动态共十四项组合测试通过，见[设计](../brush/dynamics/brush-direction-design.md)及[验收](brush/dynamics.md#brush-direction-validation)。未运行全量`tools/check.py`，实体设备方向手感、ABR方向来源和跨平台仍未完成。

2026-10-18高级纹理模式阶段：核心新增八种覆盖率组合，总计16种；state30/VBR1.36门控，ABR `BlnM` 八类代码映射，真实ABR纹理导入测试扩展为八种模式，Qt下拉16项、状态重开及严格Clippy/格式检查通过。见[设计](../brush/texture/brush-texture-mode-design.md)及[验收](brush/texture.md#brush-texture-mode-validation)。未运行全量`tools/check.py`，未定义模式、16位笔尖和完整PS像素核对仍未完成。

2026-10-18纹理模式补全阶段：核心再增四种覆盖率组合，总计20种；state31/VBR1.37门控，`vividLight`/`linearLight`/`pinLight`/`divide`及ABR `BlnM` 映射，纹理/ABR/状态/VBR与Qt下拉20项测试通过。见[设计](../brush/texture/brush-texture-mode-design.md)及[验收](brush/texture.md#brush-texture-mode-validation)。未运行全量`tools/check.py`，Dissolve/Hue/Saturation/Color/Luminosity、16位笔尖和完整PS像素核对仍未完成。

2026-10-18动态来源矩阵阶段：核心新增三通道来源选择，默认`All`保持六来源相乘；state32/VBR1.38/behavior25与`dynamics-source-matrix`、Qt三个下拉和预览版本同步。`paint-core`单来源因子用例、`paint-io brush_source_matrix_exchange`、全目标`cargo check`、Windows Release Qt构建及保存重开/下拉两项Qt用例通过。见[设计](../brush/dynamics/brush-dynamics-matrix-design.md)及[验收](brush/dynamics.md#brush-dynamics-matrix-validation)。未运行全量测试，ABR动态来源、实体设备手感、跨平台和GPU仍未完成。

2026-10-18 ABR设备来源阶段：`bVTy=3/6/8`映射倾斜/方向/旋转并写入来源矩阵，converter9/handoff8及Qt恢复完成；`abr_conversion`30项、六类动态21项、源converter9基线和Windows Qt合成handoff测试通过。见[设计](../brush/abr/abr-device-source-design.md)及[验收](brush/abr.md#abr-device-source-validation)。未运行全量测试，ABR渐隐/抖动、16位笔尖、完整PS等价和跨平台仍未完成。

2026-10-18纹理溶解阶段：新增`dissolve`确定性覆盖率二值抖动，state33/VBR1.39及ABR `Dslv`/Qt 21项下拉接通；核心抖动、纹理交换15项和Windows Qt保存重开两项通过。见[设计](../brush/texture/brush-texture-dissolve-design.md)及[验收](brush/texture.md#brush-texture-dissolve-validation)。未运行全量测试，颜色空间Dissolve、Hue/Saturation/Color/Luminosity和完整PS像素等价仍未完成。

2026-10-18渐隐动态阶段：新增`fade-v1`印章步数渐隐，state34/VBR1.40/behavior26、ABR `bVTy=1`及Qt步数/曲线页接通；核心2项、交换2项、ABR映射、源converter10和Windows Qt三项通过。见[设计](../brush/dynamics/brush-fade-design.md)及[验收](brush/dynamics.md#brush-fade-validation)。散射/双笔尖步数和随机抖动仍未完成。

2026-10-18 ABR计算双笔刷阶段：computed/sampled双笔刷形状、间距、贡献模式、散布/数量、随机Flip和固定flipX/flipY接入converter11/handoff10及源version3/VBR1.41，Qt handoff10恢复state12；ABR转换新增用例、源基线和既有ABR/渐隐/矩阵回归通过。见[设计](../brush/abr/abr-dual-brush-design.md)及[验收](brush/abr.md#abr-dual-brush-validation)。设备散布控制仍未完成。

2026-10-18 散布设备控制阶段：主/第二笔尖 `ScatterDynamics` 增加幅度/数量的渐隐、压力、倾斜、方向、笔旋转控制，ABR `bVTy=1/2/3/6/8`/`Mnm`/`fStp` 主第二映射；state35/VBR1.42/behavior27与`scatter-controls`能力、Qt散布页和ABR handoff11接通。核心5项单元、8项主笔触、1项第二笔触、IO3项、VBR/state7项及ABR34项回归通过；Windows Qt 5项（含初始化/清理）通过，Release构建、workspace all-target check和格式检查通过。Hue/Saturation/Color/Luminosity、ABR随机抖动、16位及跨平台/硬件/GPU仍未完成。见[设计](../brush/dynamics/brush-scatter-device-design.md)及[验收](brush/dynamics.md#brush-scatter-device-validation)。

2026-10-18 双笔刷覆盖模式阶段：新增13种覆盖组合，总计19种；`DualMode`复用纹理公式并保留Subtract/主零覆盖语义，ABR `BlnM` 短码/名称、Qt下拉、state36/VBR1.43/behavior28及`dual-cover-extended`接通。核心11项、IO9项、ABR34项及Windows Qt 5项通过，Release/workspace check/Clippy/格式通过。Hue/Saturation/Color/Luminosity、ABR随机抖动、16位和实体设备/GPU仍未完成。见[设计](../brush/dual/brush-dual-coverage-modes-design.md)及[验收](brush/dual.md#brush-dual-coverage-modes-validation)。


## <a id="deepseek-recovery-validation"></a>遗留功能修复验收（2026-10-11）

范围和行为见 [设计](../planning/deepseek-recovery-design.md)。用户确认先交付修复，并追加工具栏吸色；GPU、液化、.vbr、图层复制/合并未在本轮实现。ABI 1.12、布局 v6 与 20ms 逐条历史回放保持。

### 失败基线与根因

- 完整统一入口首先失败于 FFI 的超大 capacity 检查：删除 isize 限制后，64 位平台接受了 u64::MAX。恢复边界并验证失败不写像素。
- 下一轮暴露 ORA v2 兼容测试的错误构造：夹具只删旧选择文本 `1|0`，真实空选择已使用 v2 编码。按实际序列化值移除 v2 不支持的属性；保留旧格式加载断言。
- B/E/V 快捷键只改单个布尔标志，造成旧选框/移动状态残留；选框图标又只读取活动状态。所有入口恢复互斥，形状记忆独立保存。
- 缩略图完成时强制 `m_publication=0`，重新遍历全部 ABI 元数据并重建 QML ListView；重建的行再次请求预览，造成循环开销。独立 thumbnailReady / layerThumbnailsChanged 通知保留行对象，后台 PNG 编码和 48px 输出不变。
- 剪贴修复只识别孤立链，未识别无声更换为另一基底；按重排前后基底 ID 比较释放受影响链。新层插入现有链时继承剪贴，结构变化和修复仍是一条可撤销历史。
- 关闭停靠组后纵向比例重铺剩余空间；保存剩余组实时高度，剩余部分显示背板，工具列仍占满整列。可选 retainedHeights 随布局 v6 保存，拖动取消也还原。
- Alt 取色原来仅切系统光标，不渲染跟随数位笔的十字；共享 CanvasPane 现在绘制黑白十字，独立工具栏吸色也使用同一输入和显示路径。
- 两倍 DPI 用例暴露吸色坐标直接把文档坐标当输出像素：按实际视口区域和输出宽高换算，覆盖缩放、LOD、分数原点与 i64 极值；输出仍是当前合成显示帧。
- 最大化恢复后鼠标抓取丢失，第二次移动不再跟随；恢复拖动由全局 WindowDrag 接管，释放/取消清理按键状态，已释放的延迟拖动立即结束。
- 折叠栏测试在 showNormal 后尚未完成布局/输入更新就按旧命中树发送事件；等待恢复后的界面派发，再断言实际按钮 pressed 与真实浮窗拖动。

### 验证证据

首轮完整 tools/check.py 全通过：C11/C++20 静态/共享 ABI 四项、普通 Qt 与两倍 DPI Qt 共 6 个 CTest（74.13s）；Qt 普通 76 项、DPI 46 项均含初始化/清理。随后补齐全局拖动释放状态回归，再跑完整入口作为最终验收，结果见下方最终记录。

新增/扩展回归覆盖：

- Rust 剪贴链插层、另一基底仍存在时移走原基底、剪贴层换基底、跨父级与撤销/重做。
- FFI 指针长度、分数/缩放视口采样与极端坐标；生成头严格字节检查不变。
- Qt 真实 B/E/V/I 和工具栏输入、椭圆槽位记忆、独立/Alt 吸色不产生历史、黑白十字真实像素、鼠标/数位板悬停、数位板 Space 平移。
- Qt 普通/两倍 DPI 缩略图通知不触发结构通知、不销毁原行、8 层缓存和面板重开（小于 1s 阈值）、新文档清空缓存。
- Qt 普通/两倍 DPI 关闭组后剩余高度、工具列全高、底部背板真实像素与布局恢复。
- Qt 自动释放剪贴历史显示真实名称/图标，并在释放后继续更新元数据、新建层与撤销/重做。

日志位于 artifacts/deepseek-recovery-check.log、artifacts/deepseek-recovery-final-check.log 和最终原生专项日志。Qt 6.8.3 / Windows 11 / MSVC；数位板覆盖为 Qt 事件接入回归，真实设备体验由用户复测。

### 最终记录

- `python tools/check.py`：通过。Rust fmt/clippy、全部 Rust 测试、cbindgen 严格字节检查、Python 工具真实 Git 检出测试、C11/C++20 静态/共享 ABI 与两个 Qt CTest 均完成；6/6 CTest 通过（74.25s）。普通 Qt 76/76（46.295s）、两倍 DPI 46/46（26.649s），含初始化/清理，无失败或跳过。
- Windows 原生专项：9 个测试槽加初始化/清理共 11/11，通过（9.650s）。覆盖真实最大化/还原/鼠标抓取、按住折叠栏拖动、原生菜单层序、吸色鼠标/数位板路径、面板高度/缩略图和跨原生窗口停靠。跨窗拖动产生两条目标窗口外鼠标坐标的 Qt Test 提示，断言和 QML 警告检查均通过。
- 最终日志：`artifacts/deepseek-recovery-final-check.log`、`artifacts/deepseek-recovery-native.txt`；未把构建产物或工具链加入版本控制。

- `cmake --build build/qt --config Release --target deploy_qt`：通过，应用和 Qt 测试先重编、再部署。当前可执行文件为 `build/qt/bin/Release/drawverse.exe`；构建日志 `artifacts/deepseek-recovery-final-deploy.log`。
- 原生界面截图专项 `referenceWorkspaceDockingAndColorPicker`：3/3 含初始化/清理通过（3.756s）；已检查主窗和浮动面板截图，吸色图标显示完整、顶部/正文和折叠列均正常。截图位于 `artifacts/deepseek-recovery-ui.*.png`。此用例另有一条对不接焦点 flyout 调用 requestActivate 的 Qt 平台提示，无 QML 警告。

- 正式 build/qt 全量构建再次通过，并同步最新 paint_ffi.dll，避免交付目录残留旧共享库；日志 `artifacts/deepseek-recovery-delivery-build.log`。部署后的 drawverse.exe 使用临时偏好运行 `--preview`，真实 ABI 画三条压感笔触、渲染截图并异步关闭，退出码 0；截图 `artifacts/deepseek-recovery-delivery.png`。


## <a id="validation"></a>第一轮验证记录

日期：2026-10-08（用户时区 Asia/Shanghai）。范围：架构 + paint-core 最小内核。

### 实际运行结果

| 验证 | 结果 |
|---|---|
| cargo fmt --all -- --check | 通过 |
| cargo clippy --workspace --all-targets --locked -- -D warnings | 通过，无警告 |
| cargo test --workspace --all-targets --locked | 2 个单元测试 + 27 个集成测试通过，0 失败/忽略 |
| cargo test --workspace --doc --locked | 通过，当前无 doctest，不计入 29 项测试 |
| cargo build --workspace --release --locked | 通过 |
| 顶层 CMake 配置 + Release 构建 | 通过（Ninja） |
| CTest implemented_modules | 通过；重用 tools/check.py |
| stroke_preview release 运行 | 通过，512×320，31 个实际瓦片 |
| 示例 undo/redo 的逐像素校验 | 完全相同 |
| 预览视觉检查 | 三条不同颜色压力笔触，半径和透明度变化正常 |

测试覆盖：超大空白画布零分配、跨瓦片绘制、常压采样密度稳定、压感/橡皮擦、图层组合与历史、取消、redo 分支、非法数值、时间戳与数位板属性、首点/中途/末端资源失败整笔回滚、大图层删除失败无修改、历史淘汰、只读快照、脏区域和边缘裁剪。

环境：Windows x64，Rust 1.99.0 / Cargo 1.99.0，MSVC 14.51 x64 与 Windows SDK，CMake 4.3.1，Python 3.10.6。仅使用本机已有工具，不修改全局 PATH、不安装依赖。声明的最低 Rust 1.85 尚未单独验证，后续 CI 补 MSRV 作业。

本机复现（PowerShell；绝对路径仅记录本机环境，不参与项目构建配置）：

```powershell
# 导入当前进程的 MSVC 工具链环境
$taskVcOutput = & $env:ComSpec /d /s /c '"D:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" >nul && set'
if ($LASTEXITCODE -ne 0) { throw 'MSVC environment initialization failed' }
foreach ($taskLine in $taskVcOutput) {
    if ($taskLine -match '^([^=]+)=(.*)$') {
        [Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process')
    }
}
$env:PATH = 'D:\Rust\1.99.0\rustup\toolchains\1.99.0-x86_64-pc-windows-msvc\bin;D:\CLion 2026.2.1\bin\cmake\win\x64\bin;D:\CLion 2026.2.1\bin\ninja\win\x64;' + $env:PATH

python tools/check.py
cmake -S . -B build -G Ninja
cmake --build build --config Release
ctest --test-dir build -C Release --output-on-failure
cargo run --manifest-path core/Cargo.toml -p paint-core --example stroke_preview --release -- artifacts/stroke-preview.ppm
```

预览 PNG 由标准库脚本将示例 PPM 转为展示副本并实际查看；它不代表 paint-io 已实现 PNG 编码。输出位于 `artifacts/stroke-preview.ppm` / `artifacts/stroke-preview.png`，构建文件与预览均被 .gitignore 排除。

### 验证边界

未运行 macOS/Linux、Qt Test、pytest、实际数位板测试或 GPU/ICC/文件格式测试，因为对应模块尚未实施。没有证明 <8ms 延迟、60–120fps、PSD 完整兼容或操作系统沙箱。历史预算约束模型保留的像素快照，不覆盖调用者长期保留的外部快照、分配器/元数据开销或整个进程的 RSS。

C ABI 目前为草案，没有实现/生成正式头/跨语言链接；静态/动态 FFI 库于下一模块交付。当前 release 输出为 Rust rlib。
