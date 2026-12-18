# DrawVerse

跨平台绘画应用：Rust 内核 → 稳定 C ABI → C++20 / Qt 6.5+ UI；Python 插件最后实施。

## 约束

- 约束：Rust 不依赖 Qt；UI 只经 PaintCoreClient 使用 C ABI；Python 不访问 Qt/UI 线程。
- 任何新模块先写设计与验收条件，再实现。禁止用空实现或假成功代替未支持的功能。
- 所有行为修改补对应层回归测试（Rust / Qt Test / pytest）；尚未存在的层不创建虚假测试。
- 仓库统一验证入口：`python tools/check.py`（默认含 Qt，--qt-prefix 可指定 SDK）；--core-only 仅表示核心部分验证，不允许跳过失败项后报告完整通过。
- ABI 破坏性修改升主版本；生成头由 cbindgen 管理，不手工修改生成物。
- 只有 paint-ffi 允许经过审查的 unsafe；caller-memory 读写集中在 pointers.rs，回调注明安全约束。
- 不要把开发机绝对路径写入构建配置；不要提交构建输出或工具链。

## 目录与入口

- 架构说明：`docs/platform/architecture.md`；源码布局：`docs/platform/source-layout-design.md`。
  - Rust 保留现有 crate 分工，内部按 `brushes` / `document` / `layers` / `history` / `pixels`、格式和 ABI 职责归档。
  - C++ 见 `ui/src/{app,documents,canvas,engine,brushes,workspace,platform,color}`，项目头使用相对 `ui/src` 的显式目录路径。
  - QML 按功能面板/应用装配/公共控件分组，跨目录显式 import，Theme 位于 `ui/qml/theme`，入口为 `qrc:/qml/app/Main.qml`，资源清单以 `ui/CMakeLists.txt` 为准。
- 当前契约入口：`contracts/README.md`，仅展示当前规范；开发迭代 schema 位于 `core/crates/paint-io/tests/fixtures/schema-history/`，仅供回归。当前笔刷文件为 VBR 1.0；VBR 读取按实际字段补全、校验和执行，不以 minor 判断功能，ABI/state/behavior 版本独立。
- 正式 C ABI：`core/crates/paint-ffi/src/abi/api.rs` / `ui/include/paint_api.h`；契约在 `contracts/ffi/abi.md`；FFI 方案见 `docs/platform/ffi-design.md`。
- 阶段与路线：`README.md`、`docs/planning/roadmap.md`。
- 文档总入口：`docs/README.md`。设计按领域放入 `docs/brush/{core,dynamics,dual,wet,abr,vbr,library,input,ui,texture,performance}`、`docs/tools`、`docs/layers`、`docs/document`、`docs/interface`、`docs/platform` 或 `docs/planning`，设计文件名保持 `*-design.md`；验收文档按领域合并，入口为 `docs/validations/README.md`，改动时同步更新相关相对链接。
- 检出/构建规则：`.gitattributes` / `docs/platform/build-reproducibility.md`；文本 LF，生成头严格字节检查，每个工作树独立 Cargo target，`tools/check.py` 包含真实 Git 检出测试。
- 许可：原创代码与文档采用根目录 `LICENSE` 的 CC BY-NC-SA 4.0（含非商业限制），第三方依赖遵循各自许可。
