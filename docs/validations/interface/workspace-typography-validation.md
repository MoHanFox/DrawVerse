# 工作区字体验收

Windows 11、Qt 6.8.3 Release。D3D11 和软件离屏各通过 14 个工作流、11 个 UI 功能测试，含初始化和清理的 Qt 汇总分别为 16 和 13。离屏插件有既有键盘抓取和窗口抬升警告。

- workspaceTypography 读取实际 QML 标签字体的混排字形。英文 Segoe UI Variable，中文 Noto Sans SC，测例无缺字。Windows 原生后端英文样式为 Regular，离屏为 Regular Display。Cascadia Mono 数值框 1111 和 8888 等宽，2000 和 -180 宽度满足 66 像素控件。羽化输入框继承标签字体，1000 像素完整显示。早期使用 undefined 重置字体产生 QML 警告，改为绑定标签字体后消失。
- 复核窄栏、滚动、键盘输入、QML 打包、笔刷与图层、历史、选区选项和状态栏缩放。状态栏字号从 8 调至 9。实际 D3D11 临时预览确认纯数值框字体一致、笔尖页完整。
- 原程序占用标准文件，Release 输出另命名为 drawverse-type.exe。未安装或打包字体，缺失字体环境、其他平台、完整 tools/check.py 未实测。
