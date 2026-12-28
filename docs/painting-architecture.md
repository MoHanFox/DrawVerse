# DrawVerse 绘制架构现状

代码基线为 `b3e701b`（develop）。本文记录这一版的实现。[下一阶段计划](gpu-residency-roadmap.md)单独维护。[早期卡顿报告](report1.txt)保留了最初的复现环境，报告中的排查状态只适用于当时的版本。

## 一笔画如何到达屏幕

```text
鼠标 / 数位笔 → Qt CanvasItem → PaintCoreClient → FFI 会话队列
                                                    ↓
                                      Rust Document · 采样、间距、压力曲线
                                         ↙                        ↘
                            CPU 分块计算                     wgpu 笔触计算
                                         ↘                ↙ 映射回读
                                  文档图块、笔前快照、整笔覆盖率
                                                    ↓
                                      合成计划 → Qt CompositionPacket
                                                    ↓
                           显存版本复用 / 落点重放 / 单通道或 RGBA 上传
                                                    ↓
                                    QRhi 图层合成 → Qt 窗口呈现
```

Windows 可以用 `DV_RAW_MOUSE=1` 启用独立鼠标输入队列。直接向客户端提交采样点的基准跳过了真实设备和窗口事件投递，不能据此判断 8000 Hz 鼠标或数位笔的端到端延迟。

### 文档与笔刷

- [笔触调度](../core/crates/paint-core/src/document/mod.rs)按落点计算压力响应、流量、间距及笔刷动态。流量控制一次落点增加多少覆盖率，透明度压感控制整笔在当前位置能达到的上限。对普通干笔，令已有覆盖率为 a、压力上限为 p、形状乘流量为 w，更新为 `a + w × max(p − a, 0)`。回压不会擦掉前面的笔迹。
- [笔刷程序](../core/crates/paint-core/src/brushes/model/brush_program.rs)可以为无压感、恒定满压的鼠标省略无效的透明度上限记录。数位笔即使第一点满压也保留压力变化能力。
- [绘制分派](../core/crates/paint-core/src/document/tools/round_paint.rs)以 64 × 64 像素图块工作。符合条件的大柔边圆笔由 CPU 并行更新单通道数据，并记录显示用落点。复杂笔尖、纹理等可进入 [wgpu 计算路径](../core/crates/paint-gpu/src/stamp.rs)。具体路径受笔刷模式、选区、混合、设备和内存预算影响。
- [图块存储](../core/crates/paint-core/src/pixels/tile.rs)支持完整像素、单色加覆盖率、笔前底色加覆盖率等表示。透明底满不透明度时，输出 Alpha 可以与压感记录共享同一图块。已有底色时保留笔前像素，避免把底图的 Alpha 当作笔触覆盖率。显存缓存失效后，仍能从文档恢复。

### 两套 GPU 资源的边界

| 位置 | 已复用的数据 | 仍需付出的成本 |
|---|---|---|
| Rust wgpu 计算 | 笔尖、纸纹、当前图块、笔前底色和压力记录的设备缓存 | [计算着色器](../core/crates/paint-gpu/src/stamp.wgsl)输出后，执行器仍复制结果到可映射缓冲并读取变化标志和图块数据 |
| 文档到 Qt | [FFI](../core/crates/paint-ffi/src/engine/composition_api.rs)提供落点、版本和只读数据引用，[合成包](../ui/src/engine/CompositionPacket.cpp)按内容身份复用数据 | 固定 CPU 内存引用只能减少主机复制，向显卡上传仍有成本 |
| Qt QRhi 显示 | [合成节点](../ui/src/canvas/CompositionNode.cpp)按版本复用显存图块，[片元着色器](../ui/shaders/ink.frag)重放压力变化 | 缺页、日志不完整或笔刷不支持重放时，需要单通道或 RGBA 数据恢复 |

显示端区分合成计划的内容 ID 与引擎图块版本 ID。每块最多保留 64 个显示落点。透明底可以从上一版 Alpha 继续计算。白底和已有笔迹使用整笔覆盖率的变化量叠加，已有底色需要可用的基底版本。日志超限时走恢复路径。这个上限不限制用户笔触长度。

复杂纹理的计算可以复用显存中的覆盖率，但显示端没有完整复刻所有纹理和双重笔刷规则。当前没有跨 wgpu 与 QRhi 的统一可写图块池。即使显示统计中没有测试回读，绘制后端也可能发生同步回读。

## 如何复现与判读

在仓库根目录运行 Release 版本。下面的示例在 8888 × 6666、四图层上用 2000px 零硬度笔刷快速画斜线。压力掩码 0 为全关、1 为透明度、2 为流量、3 为两者。设置掩码时固定笔刷大小。删除 `DV_PRESSURE_SWEEP` 可切回满压鼠标模拟。

```powershell
$env:DV_STROKE_LATENCY = '1'
$env:DV_STROKE_DIAGONAL = '1'
$env:DV_STROKE_INTERIOR = '1'
$env:DV_STROKE_INTERVAL_MS = '2'
$env:DV_STROKE_STEPS = '100'
$env:DV_STROKE_LAYERS = '4'
$env:DV_PRESSURE_SWEEP = '1'
foreach ($mask in 0, 1, 2, 3) {
    $env:DV_PRESSURE_MASK = "$mask"
    $report = Join-Path $env:TEMP "DrawVerse-pressure-$mask.json"
    Start-Process .\build\bin\Release\drawverse.exe -ArgumentList '--benchmark', ('"' + $report + '"') -Wait
    Get-Content -LiteralPath $report
}
```

在干净的终端中运行。不要同时设置 `DV_AIRBRUSH_DEMO`、`DV_CPU_INK_PREVIEW`、`DRAWVERSE_CPU_DISPLAY_REFERENCE` 或 `DV_VERIFY_GPU_INK`。这些变量按是否存在判断，设成 0 也可能启用。另有[气笔演示脚本](../tools/airbrush-demo.cmd)，用途是重复画线和撤销。

| 指标 | 解释 |
|---|---|
| input_ms、backend_after_release_ms | 输入持续时间和收笔后剩余的后端工作时间。输入变慢会让积压看起来更小 |
| input_ms + full_after_release_ms | 落笔至最终合成帧交换的总时间，包含输入过程 |
| gap_p95_ms、updates | 有新画面版本的帧间隔 P95 和更新次数。配合前后半程指标判断长笔触是否恶化 |
| pressureTiles、pressureContinued、planeTiles | 显示端压力重放、从已有版本续画和单通道上传的图块次数，均可重复计数 |

### 升级前参考记录

2000px 动态压感斜线在透明目标层上，三轮帧间隔 P95 的中位数为仅透明度 39 ms、两项同时开启 37 ms。另一次 48 步往返引擎测试中，图片笔尖叠加纹理及已有笔迹的 GPU 平均每步 5.03 ms，白底柔边笔叠加纹理为 20.23 ms。后两项不含窗口呈现时间，不能直接换算成帧率。后续比较应在同一台机器上重新采集基线。

对应入口为 [PaintingBenchmark](../ui/src/app/PaintingBenchmark.cpp)、[residentInk 像素对照](../ui/tests/gpu_composition_tests.cpp) 和 [textured_soft_tool_timing](../core/crates/paint-gpu/tests/brush.rs)。后者使用 `DV_TEST_PRESSURE_BASE=1`、`DV_TEST_LARGE_PAPER=1`、`DV_LONG=1`，两组分别增加 `DV_TEST_IMAGE_TIP=1` 或 `DV_TEST_WHITE=1`。
