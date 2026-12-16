# LFVM — 基于 Tauri 的本地文件版本管理与可视化系统

《软件工程方法与实践》第三组（周瀚文、张瀚文、戴烨铭、邓皓云）。需求依据：《系统需求规格说明书》V2.1（LFVM-SRS-0001）。

## 本地插件仓库

从首页或项目侧栏进入「插件仓库」，可管理内置 Word 和 TSV 插件，导入、更新及卸载第三方 WebAssembly 格式插件。可直接试用[INI 示例包和开发模板](plugins/README.md)。详见[插件 API v1 与接入方法](docs/format-plugins.md)。

## Word 文档预览与比较

在时间地图打开历史版本的 DOCX，或选择两个版本比较正文段落和普通表格行。支持只看改动和切换两侧原文。详见[支持范围与扩展设计](docs/format-plugins.md)。

## 目录结构

```
crates/lfvm-platform/   平台差异层：链接/云占位识别、原子替换、大小写探测、文件名规则（Windows/macOS/Linux）
crates/lfvm-core/       业务核心，不依赖 Tauri；全部功能与测试都在这里
  migrations/           SQLite 结构（对应 SRS 第 4 章）
tools/lfvm-tools/       测试工具：生成数据集、性能测试、稳定性测试（不需要界面）
docs/                   验收测试对照、可用性测试方案、性能测试记录
apps/desktop/           桌面程序
  src-tauri/            Rust 外壳：界面命令、对话框、窗口
  src/                  React + Ant Design 前端
    bindings.ts         由 Rust 自动生成的命令与类型，勿手改
    locales/zh-CN.ts    全部界面文字（用语检查见 terms.test.ts）
.github/workflows/      三平台 CI；打 v* 标签自动出安装包
```

## 开发环境

- Rust stable、Node 24、pnpm
- Linux 需要：`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev`
- macOS 需要：`xcode-select --install`；Windows 需要：WebView2（Win10/11 自带）与 MSVC 生成工具

## 常用命令

```bash
# 核心库测试（最常用，不需要界面）
cargo test -p lfvm-core -p lfvm-platform

# 更新前端类型 bindings.ts（修改了命令或对外数据结构后执行）
cargo test -p lfvm-desktop

# 启动桌面程序（开发模式，前端热更新）
cd apps/desktop && pnpm install && pnpm tauri dev

# 前端检查
cd apps/desktop && pnpm lint && pnpm typecheck && pnpm test

# 打安装包（当前平台）
cd apps/desktop && pnpm tauri build
```

## 导出版本与并排展开

- **导出版本**：在时间地图选择一个版本，或在方案管理选择默认历史、任一方案的最新版本，导出到独立的普通文件夹。
- **并排展开**：在方案管理选择两条路线（可含默认历史），分别输出到两个不同名称的文件夹。每个结果独立报告。
- 两种操作都只读取已保存的内容，不改变当前项目文件或所在方案。旧版的展开操作记录仍可查看。

## 功能验收演示

在仓库根目录运行（只需要 Rust，不需要安装前端依赖或启动桌面程序）：

```bash
cargo run --locked -p lfvm-tools -- demo
```

答辩时可以让每步结果停留 800 毫秒、输出 Markdown 报告，并保留演示文件供检查：

```bash
cargo run --locked -p lfvm-tools -- demo --pace-ms 800 --keep --out LFVM-演示报告.md
```

- 脚本自行生成隔离的课程设计样例及 SQLite 历史库，不读取或改动真实项目和桌面程序的数据。默认删除本次临时目录；`--keep` 会打印保留位置，里面有样例项目、找回文件、两个展开副本及 V1 导出副本。
- 报告路径须不存在，避免覆盖旧报告。逐步打印预期验证后的实际结果；失败时停止后续依赖步骤、写出报告（如指定）并返回非零状态。重复展示时换一个报告文件名即可。
- 演示覆盖：项目管理和排除项 → 扫描、保存 V1/V2 → 时间地图数据、历史清单与预览 → 双向比较 → 搜索、轨迹和缩略图 → 单文件/整版恢复与安全备份找回 → 创建和切换方案 → 导出版本与并排展开 → 受保护的存储清理 → 重开与重新关联。
- 这是用真实业务核心和文件系统跑的**命令行演示**，不操作 Tauri 窗口；缩放、拖放、系统对话框、安装卸载等仍按[验收测试对照](docs/验收测试对照.md)核验。正式性能与长时间稳定性测试用下方独立工具。

## 测试工具（SRS 第 5、6 章）

```bash
cargo build --release -p lfvm-tools
# 生成数据集 D1（1000 个文件，1 GiB；固定随机种子，可重复）
./target/release/lfvm-tools gen ./bench/D1
# 性能测试 P-05～P-09、P-11，每项 3 次，输出测试记录
./target/release/lfvm-tools bench ./bench/work ./bench/D1 --out 性能测试记录.md
# 稳定性测试 Q-06：标准为 8 轮、每 30 分钟一轮（快速检查可用 --rounds 2 --interval-secs 0）
./target/release/lfvm-tools stress ./bench/stress --out 稳定性测试记录.md
```

验收条件与测试的对应关系见 `docs/验收测试对照.md`，可用性测试见 `docs/可用性测试方案.md`。

## 安装与卸载（LFVM-O-04）

- Windows 安装包（NSIS）按当前用户安装，不需要管理员权限。
- 卸载时有“删除应用数据”复选框，**默认不勾选**；勾选后只删除历史存储
  （`%LOCALAPPDATA%\com.lfvm.desktop`），任何项目文件夹都不会被删除。

## 代码检查

CI 会运行 `cargo fmt --check` 和 `cargo clippy -- -D warnings`。本地的 Rust 若不带这两个工具，可用 rustup 安装后运行：

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
```

## 约定

- 业务逻辑只写在 `lfvm-core`；`src-tauri/src/commands.rs` 只做参数转换。
- 前端只调用 `bindings.ts` 中的固定命令，不传任意路径（LFVM-IF-05）。
- 界面文字只写在 `locales/zh-CN.ts`，不得出现 commit、branch、HEAD 等术语（表 8-2）。
- 错误统一为 `CoreError { code, message, path }`，新增错误码只在末尾追加。

## 里程碑

| 阶段 | 内容 | SRS |
|---|---|---|
| **M0** ✅ | 工程骨架、平台层、数据库结构、错误码、界面框架、CI | — |
| **M1** ✅ | 加入/打开/移除项目、排除项、扫描、内容对象库、保存版本 | 1.1–1.3 |
| **M2** ✅ | 时间地图、节点详情、历史文件树、预览、版本比较 | 2.1–2.3 |
| **M3** ✅ | 操作引擎：安全备份、单文件恢复、整版恢复、崩溃恢复、备份找回 | 2.4、2.5、3.1–3.3 |
| **M4** ✅ | 方案：创建、改名、切换，多方案时间地图 | 4.1、4.2 |
| **M5** ✅ | 搜索历史文件、缩略图、文件轨迹 | 3.4、3.5 |
| **M6** ✅ | 导出版本、并排展开、存储占用与清理 | 4.3、4.4、5.1 |
| **M7** ✅ | 代码检查、错误日志、规模提示、性能与稳定性测试工具、验收对照、可用性测试方案 | 第 5、6 章 |
