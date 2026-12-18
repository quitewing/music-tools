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

- [x] T0.1 项目脚手架与应用壳
- [ ] T0.2 共享类型与 IPC/事件通道骨架
- [ ] T0.3 配置与密钥管理（设置页）
- [ ] Phase 1–3 详见 `docs/开发计划.md`
