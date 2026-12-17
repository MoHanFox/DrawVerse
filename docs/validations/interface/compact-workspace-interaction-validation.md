# 紧凑工作区交互验收

Windows 11、Qt 6.8.3 Release，软件离屏和 Windows D3D11 各运行 13 个工作流用例、9 个 UI 用例，均通过。Qt Test 含初始化和清理的汇总分别为 15 和 11。离屏插件报告键盘抓取和窗口抬升不支持。未运行完整 tools/check.py、实体笔、多屏或性能基准。

- brushPanelAdaptsWithoutLosingCategory 实测 170、320、135 逻辑像素，检查笔尖圆盘边界、鼠标点分类、改变宽度后保留分类、菜单 Home 返回和滚动位置 60 → 0 → 60。初版测试在 Loader 卸载后沿用旧圆盘指针导致访问异常，已重新查找。
- pixelSlidersMapSignedRangesAndKeepExactEdits 验证方向键、Shift 十步、Home/End、Esc、再次输入负值及按钮增量。初版 Esc 使用随输入变化的 displayText，现按已提交值格式化并恢复绑定。
- 回归 QML 字节码与源码、列表身份、大小和百分比、主副笔尖、资源滚动与缩略图、笔刷搜索多选、图层拖放和滚轮、剪贴板焦点、Ctrl 拾取、历史跳转及分类按需创建。
- 资源复用测试初次在两后端均因拒绝角色 4 的旧断言失败。PaintCoreClient 和描边选择器已使用 4 表示自身笔刷纹理，补测有效纹理与模型、缺失资源、越界角色 5，保留损坏文件、重开和跨库像素检查。未改核心或 ABI。
- 原进程占用 drawverse.exe，标准链接报 LNK1104。通过本地 Ninja 构建清单副本更改输出名为 drawverse-style.exe，保持 Release 参数，生成头检查通过。D3D11 --preview 临时配置截图确认默认笔尖页文字及圆盘完整、活动工具和图层标记可见。抓图时底部预览仍在生成，另有实际预览就绪测试。
