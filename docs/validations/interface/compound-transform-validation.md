# 组内变换与调整定向验收

develop，Windows Qt 6.8.3 Release，D3D11。qt_gpu_composition_tests 的 nonNormalTransformUsesCpuFrame 四行最终通过，覆盖根混合、整组后备、组内固定蒙版及网格。首次连跑 child-warp 未采用 GPU，单跑通过，改为开始时读取当前设备精度后四行一起通过，未确定首次失败的唯一原因。qt_adjustment_tests 的 residentCanvas 两行 resident-2-topology-1 和 resident-2-topology-3 首次环境未指定 rhi 跳过，显式指定后通过。标准 Release 已链接。未量测帧时间、实际闪烁、高节点数或低显存压力，未跑全套。可见且有内容的联动自身蒙版与整组变换仍保留核心后备。
后续单子层文件夹与延迟同步修订覆盖上述单子层组后备结论。D3D11 四行重跑通过，group-closure 和 child-warp 在节点采用后检查核心 revision 未变，再检查同步、窗口像素和确认撤销。多子层整组仍后备。

## 多目标修订

替代前述多子层和联动蒙版后备结论。Windows D3D11 Release，nonNormalTransformUsesCpuFrame 七行通过。新增 linked、multi、multi-warp，后两行包含两张栅格和一张已绘制联动蒙版，第二次输入验证节点采用、geometryReuses 增长、核心 revision 不变。检查点后窗口对照误差不超过 1，源上传计数不变，确认单历史、撤销恢复。首次多选未等待 layerEditBusy 结束，两行建组失败，补等待后通过。未测选区、大图显存压力、实体帧率或所有透视参数。

## 选区和显存预算

Windows D3D11 Release 定向七行最终通过。组内固定蒙版及特殊混合的矩形、羽化套索、羽化 Warp 检查合成包、窗口对照、源瓦片上传及确认撤销。预算测试为独立白底文档，2048²/64 MiB 计账 17301504 字节，2049²/16 MiB 计账 11742208 字节，128²/64 MiB 计账 9142272 字节，2050²/1 MiB 验证预算提示及当前 CPU 帧。初次 1 MiB 原因检查失败，补充非零计账后三条 GPU 行也失败，前序对照用例留下禁用环境，已恢复并增加非零请求检查。中间符号类型构建错误已修正。ABI 1.98 头生成检查和 Release 构建通过。没有实测物理显存耗尽、紧预算与复杂选区组合、帧率、全量或跨后端。
