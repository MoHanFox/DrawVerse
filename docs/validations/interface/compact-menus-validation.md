# 紧凑菜单验收

Windows D3D11，QT_SCALE_FACTOR=0.85。Release 构建成功。首次下拉遮挡测试两种模式均因底色变化失败，恢复原主题 surface 后重跑。categorizedMenusHoverIntoCompactNativeSubmenus 和 toolComboDropdownStaysAboveNativePanels 各两种窗口模式通过，含初始化与清理共 6 项通过。截图核对编辑菜单、图像子菜单和工具下拉。未单独截图 GPU 设置页。