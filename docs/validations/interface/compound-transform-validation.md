# 组内变换与调整定向验收

develop，Windows Qt 6.8.3 Release，D3D11。qt_gpu_composition_tests 的 nonNormalTransformUsesCpuFrame 四行最终通过，覆盖根混合、整组后备、组内固定蒙版及网格。首次连跑 child-warp 未采用 GPU，单跑通过，改为开始时读取当前设备精度后四行一起通过，未确定首次失败的唯一原因。qt_adjustment_tests 的 residentCanvas 两行 resident-2-topology-1 和 resident-2-topology-3 首次环境未指定 rhi 跳过，显式指定后通过。标准 Release 已链接。未量测帧时间、实际闪烁、高节点数或低显存压力，未跑全套。可见且有内容的联动自身蒙版与整组变换仍保留核心后备。
后续单子层文件夹与延迟同步修订覆盖上述单子层组后备结论。D3D11 四行重跑通过，group-closure 和 child-warp 在节点采用后检查核心 revision 未变，再检查同步、窗口像素和确认撤销。多子层整组仍后备。
