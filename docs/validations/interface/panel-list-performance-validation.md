# 画笔与图层面板响应验收

基线为 73e37bb。Windows 11、Qt 6.8.3，Release 使用标准 build/bin/Release。保留原深色主题、行高、列表虚拟化、键盘返回画布及核心编辑契约。没有 ABI、存档或 Rust 修改。

## 性能口径

独立 QQmlEngine 以同步调用外部高精度计时。每组首轮预热，表中为后续轮次中位数。使用相同构造输入，未计入委托布局、合成、屏幕、文件和驱动开销。

| 操作 | 之前 ms | 之后 ms |
| --- | ---: | ---: |
| 100 组移动目标判断 | 102.5607 | 0.0895 |
| 300 组移动目标判断 | 3445.5491 | 0.3420 |
| 500 组移动目标判断 | 15699.9355 | 0.7110 |
| 1000 行筛到末 10 行再恢复，画笔旧同步循环与共享模型 | 38.203 | 8.120 |
| 同一组行数据，图层旧同步循环与共享模型 | 15.648 | 8.120 |

移动目标判断复现方法：N 个组按 g0 至 g(N-1) 排列，g0 包含 g1 至 g(N/2-1)，其余无子项。目录先加载，每轮先清空上下文，再计时设置 g0 和遍历每个候选的可见条件，验证恰有 N/2 个可用。旧版逐候选递归 groupContains，每次递归重建全组索引。新版目录变化建一次 Map，上下文变化遍历一次子树，各项查 Set。500 组旧版三次为 15889.5016、15699.9355、12429.1997 ms，初版每次重建一次 Map 为 1.7642、1.1553、1.2382 ms，最终复用目录索引为 0.7110、0.7058、0.7795 ms。这个极端形状下的局部比值不代表菜单展开、常见小库或整机速度。

行同步取相同的 kind=preset、id=p0…p999、depth=0、parent 为空、index=序号的 JS 行，动态 ListModel，分别执行旧两处同步循环及 PanelRowModel.synchronize 五次往返。没有计入构造搜索结果和旧画笔签名序列化。新模型连续删、插各一个通知，等值刷新零写入。额外固定种子 42 的 500 轮随机增删、交换、同 ID 异类型、字段变化逐行核对一致。任意大规模逆序仍可能需要多次移动，未声称任意重排线性。

## 功能及边界

- qt_workflow_tests 覆盖 panelRowsPreserveIdentityAndViewport、打包字节码与来源、画笔面板载入、跨隔离档选择。单独的面板夹具使用模拟发布与预览请求，产品交互另跑 qt_ui_tests。
- 基线原 QML 源码加载与原 UI 测试加观察日志，软件后端复现三项旧失败。展开后列表计数先于委托，原立即查找失败，现等待同一 ID。首支画笔默认已选，两次 Ctrl 点击观察为 1→0→1，现先断言取消后再验证原双选。分离面板时存在隐藏的 selectionEditWindow 和 adjustmentWindow，现仅排除这两个具名隐藏窗，仍检查异常窗口及归位。
- 初次夹具重复声明 Item.stateChanged，删除重复信号。搜索框清空焦点曾失败，补充弹窗关闭、实际点击搜索框、清空后文本与焦点检查，清空和按下用同一窗口激活路径。
- 两项蒙版像素测试在默认 D3D11 等待 CPU frameRevision 失败。显式 DRAWVERSE_GPU_COMPOSITION=0 后通过，保持 D3D11 并设 DRAWVERSE_CPU_DISPLAY_REFERENCE=1 后也通过。未改产品默认策略或像素断言。

## 最终复验

标准 Release 应用、qt_ui_tests、qt_workflow_tests、生成头和嵌入 shader 校验成功。Qt 6.8.3 打包字节码和源码 73 对。排除 init/cleanup 后，软件 offscreen 工作流 4、UI 8 通过（插件提示不支持抓键盘和 raise）；原生默认 D3D11 工作流 4、UI 6 通过，另两项 D3D11 显式 CPU 参考帧通过。初次默认 D3D11 的两项 CPU 帧等待失败仍保留。未运行全仓 check、实体笔或整机延迟测试。

UI 复验用例为 brushGroupsAppearInLibraryTreeAndSearchKeepsParent、brushLibraryShiftControlSelectionAndRootReorder、expandedGroupLowerDropInsertsFirstForBrushesAndLayers、brushAndLayerListsWheelScrollWhileDragging、layerContextClipboardFocusShortcutsAndLowerEdgeDrop、groupsCollapseMoveUndoAndSaveWorkAcrossFloatingPanels，另两项为 masksDefaultsDepthAndDragDropWorkAcrossFloatingPanels、inlineMasksClippingAltClicksAndOpaquePreviewsWorkInFloatingPanels。
