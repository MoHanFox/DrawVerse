# GPU 交接 · D3D11 笔刷材质共享

## 当前实现

- 在 `ui/src/canvas/CompositionNode.cpp` 中按适配器 LUID、笔尖与纸纹的身份和尺寸查找不可变材质。注册表只保存弱引用，活动窗口持有 Rust 材质租约，防止地址回收后错误复用。
- 生产设备初始化 R8 笔尖和 R32F 纸纹并发出 D3D11 fence。其他窗口仅在同一适配器、资源已就绪且能导入时读取。每个设备分别创建自己的 QRhi 纹理视图和着色器绑定。渲染线程不等待其他窗口。显存不足、设备能力不符或导入失败时沿用 QRhi 上传路径。
- 每个在途帧槽最多保持一套原生绑定，材质的 GPU 占用纳入进程预算。没有图片和纹理的笔触无需传递材质头和额外笔尖指令。
- `compositionStatistics()` 新增 `nativeInkUploads`、`nativeInkImports` 和 `nativeInkReuses`，分别统计创建材质、跨 D3D11 设备导入和同设备复用。用 `DV_DISABLE_SHARED_INK=1` 关闭原生路径。

## 验证

Release 的 drawverse_runtime 与 qt_gpu_composition_tests 构建成功。开启下方两个环境变量后，textureCoat、textureErase、longPressure、eraseOverPaint、softCore 五项 2000 px 连续绘制均通过，包含初始化和清理共 7 项。两项纹理测试各记录主设备上传一次，第二设备导入一次，第二设备上传零次，24 个材质图块参与重放。日志位于 .tools/tinterop2.txt 和 .tools/binterop2.log。

第二窗口在首批有效材质完成时捕获绘制包。若只在收笔后取得末帧，滚动日志可能已截掉首条笔触，空图集会直接使用像素恢复，此时材质导入计数为零。主窗口仍检查收笔后的最终结果。两窗口逐像素对照的通道误差阈值为 0.00002。

在已配置 Qt 和 MSVC 的 PowerShell 中执行以下命令。两项都是 2000 px 连续绘制。测试中的第二窗口消费同一不可变绘制包，并逐像素核对结果。

```powershell
$env:DV_TEST_SHARED_INK='1'
$env:DV_REQUIRE_SHARED_INK='1'
& build/bin/Release/qt_gpu_composition_tests.exe residentInk:textureCoat residentInk:textureErase
```

## 边界与下一步

此改动覆盖同一进程中 D3D11 合成设备之间的只读笔尖和纸纹。wgpu 在 Vulkan 或 DX12 上使用 storage buffer，Qt 以 D3D11 图集采样。二者之间依然传递笔触指令和必要的恢复数据。下一步须在计算设备创建时协商外部内存与同步原语、校验适配器 LUID、定义生产/消费帧版本与资源失效策略。切勿把 wgpu 借用的设备指针直接传给不同线程或 QRhi。

## D3D11 未完成材质的跨队列等待

生产端使用可共享 fence，先 Signal 和 Flush 再发布。消费端在注册表锁外检查，已完成直接导入，同设备依赖立即上下文顺序，其他同 LUID 设备可导入 fence 并提交 GPU Wait。临时 NT 句柄在 OpenSharedFence 后关闭。失败沿用本地上传。仅涉及只读笔尖与纸纹，不含 Vulkan / DX12 到 D3D11 的画布图块。
.tools/tinterop3.txt 两项 2000 px 纹理画笔与橡皮均通过，各一次上传、一次导入、镜像零上传。测试未强制触发 fence 未完成的时序。测试程序需使用最新 paint_ffi.dll，build/bin/Release 同名旧库会干扰运行。
