# 磁带专辑助手（tape-album-assistant）

将手中的专辑素材加工为可收藏、可打印的磁带（卡带）风格作品的桌面应用：

1. **歌曲列表识别**：导入专辑音频（整轨 WAV + CUE / 多文件 / 仅整轨），识别曲目列表与时长。
2. **磁带封面设计**：基于封面图与标准 J 卡模板排版，导出可打印的 PDF / PNG / JPG。

大模型（OpenAI 兼容接口）仅作为可选辅助；未配置时核心功能完整可用。

## 技术栈

- 应用框架：Tauri 2（Rust 后端 + Web 前端）
- 前端：React 18 + TypeScript + Vite（HashRouter）
- 设计文档：`docs/需求文档.md`、`docs/架构设计文档.md`、`docs/开发计划.md`
- 界面原型：`prototype/`（高保真 HTML 原型）

## 环境要求

- Rust stable（1.77+，本机 1.95）
- Node.js 22+
- macOS 构建需 Xcode 命令行工具（`xcode-select --install`）

## 快速开始

```bash
# 1. 安装依赖（根目录 + frontend 工作区）
npm install

# 2. 启动开发模式（自动起 Vite + Tauri 窗口）
npx tauri dev

# 3. 生产构建
npx tauri build
```

仅构建前端（CI 式检查）：

```bash
npm run build        # tsc + vite build
cd src-tauri && cargo check && cargo test
```

## 目录结构

```
├── frontend/            # React + TS + Vite 前端
│   └── src/{pages,components,styles}/
├── src-tauri/           # Rust 后端（Tauri 2）
│   └── src/
│       ├── commands.rs  # IPC 命令入口
│       └── {importer,audio,album,llm,cover,export,config}/
├── docs/                # 需求 / 架构 / 开发计划
├── prototype/           # 高保真原型（界面参考）
└── audios/              # 验收素材（WAV 已 gitignore）
```

## 开发进度

- [x] Phase 0 脚手架与基础设施（T0.1–T0.3）
- [x] Phase 1 核心主链路 MVP（T1.1–T1.7）：导入 → CUE 歌单 → 核对编辑 → J 卡封面 → 导出 PDF/PNG/JPG
- [x] Phase 2 扩展功能（T2.1–T2.5）：静音分轨、LLM 曲目推断/清理、A/B 面拆分与书脊建议（均可降级）
- [x] Phase 3 优化与收尾（T3.1–T3.4）：降级矩阵、导出打磨、459MB 性能基准（导入 2ms / 分轨 11s / 内存 12MB）、验收与打包

任务级明细与验证记录见 `AGENTS.md` §6 与 `docs/验收记录.md`。

## 发布构建（macOS）

```bash
npx tauri build
# 产物：
#   src-tauri/target/release/bundle/macos/磁带专辑助手.app
#   src-tauri/target/release/bundle/dmg/磁带专辑助手_<版本>_<arch>.dmg
```

未做代码签名/公证（个人使用可接受）；分发到其他 Mac 需处理 Gatekeeper（右键打开或自行签名）。

## 测试

```bash
# Rust 单元/集成测试（130+7 项）
cd src-tauri && cargo test
# 性能基准与验收（需验收素材在位，约 12s）
cargo test --test perf -- --ignored
cargo test --test acceptance -- --ignored
# 前端（构建即类型检查 + 纯逻辑测试）
npm run build && npm test
```
