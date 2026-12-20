# AGENTS.md — 《磁带专辑助手》项目指引

> 本文件面向所有参与开发的 AI 助手/开发者。**每次开始工作前先通读本文件**，它包含项目全貌、约定与当前进度。
> 全部回答与交流使用中文。

## 1. 项目是什么

「磁带专辑助手」（`tape-album-assistant`）是一款个人桌面应用：把专辑素材加工为可收藏、可打印的磁带（卡带）风格作品。两大核心功能：

1. **歌曲列表识别**：导入专辑音频（整轨 WAV+CUE / 多文件 / 仅整轨），识别曲目列表、每首时长与专辑总时长。
2. **磁带封面设计**：基于封面图与标准 J 卡模板排版，导出可打印的 PDF / PNG / JPG。

大模型（OpenAI 兼容接口）仅作为可选辅助；**未配置大模型时核心功能必须完整可用**（FR5 降级要求）。

## 2. 必读文档（按顺序）

| 文档 | 用途 |
| --- | --- |
| `docs/需求文档.md` | 功能需求 FR1–FR5、非功能需求、5 条验收标准 |
| `docs/架构设计文档.md` | 技术选型、模块划分、数据结构（§4）、IPC 清单（§5）、降级矩阵（§7.2） |
| `docs/开发计划.md` | **任务清单 T0.1–T3.4**，每个任务含目标/文件范围/测试要求/DoD，以及依赖拓扑 |
| `prototype/` | 高保真 HTML 界面原型（各页面实现时对照） |
| `prompts.md` | 最初的原始需求记录 |

**工作准则**：严格按 `docs/开发计划.md` 的任务顺序与依赖拓扑执行，不跨阶段跳任务；每个任务完成后按该任务的「测试要求」与「完成标准（DoD）」自检。

## 3. 技术栈与工程约定

- **框架**：Tauri 2（Rust 后端 + Web 前端）；前端 React 18 + TypeScript + Vite，路由用 **HashRouter**；状态管理 Zustand（后续任务引入）。
- **语言**：Rust stable（本机 1.95）、Node 22+、macOS（Xcode CLT 已装）。
- **重计算在 Rust 后端**：音频解析、分轨、光栅化、PDF 全部在后端；前端只做交互与预览。
- **单一事实源渲染**：封面布局数据 → SVG 是唯一设计产物，预览与导出共用同一份 SVG。
- **流式处理大文件**：任何环节不得将整段音频载入内存（验收素材约 459MB WAV）。
- **命名**：前端页面/组件文件名用中文（如 `frontend/src/pages/导入.tsx`），与原型页对应；Rust 侧用英文模块名。
- **共享类型**：前后端同构定义，Rust 侧 `#[serde(rename_all = "camelCase")]`，字段以架构文档 §4 为准。
- **界面全中文**，含所有错误提示；不允许裸英文报错外露。

## 4. 目录结构

```
├── frontend/            # React + TS + Vite 前端
│   └── src/{pages,components,styles}/
├── src-tauri/           # Rust 后端（Tauri 2）
│   └── src/
│       ├── commands.rs  # IPC 命令入口（目前仅有示例命令 ping）
│       └── {importer,audio,album,llm,cover,export,config}/  # 领域模块骨架
├── docs/                # 需求 / 架构 / 开发计划
├── prototype/           # 高保真原型（只读参考，不改）
├── assets/app-icon.png  # 应用图标源图（scripts/generate-icon.mjs 生成）
├── scripts/             # 辅助脚本
└── audios/              # 验收素材：童安格-梦开始的地方（GBK CUE + 459MB WAV + 封面图）
```

注意：`audios/**/*.wav` 已加入 `.gitignore`（体积原因）；CUE 与封面图保留。

## 5. 如何运行与验证

```bash
npm install          # 安装依赖（根 + frontend 工作区）
npx tauri dev        # 开发模式（Vite 端口 1420 + Tauri 窗口）
npm run build        # 前端构建检查（tsc + vite build）
cd src-tauri && cargo check && cargo test   # 后端检查与测试
```

每个任务合并前的基线要求：`cargo test` + `npm run build` 全绿。

## 6. 当前进度（截至 2026-12-20）

**T3.2 低分辨率警告与导出细节打磨已完成（源图有效 DPI 校验 + 导出前警告不阻断 + 结果卡文件大小/打开文件 + 失败重试/更改路径），Phase 3 下一步为 T3.3 大文件性能验证与优化。**

> **强制规则：每完成 `docs/开发计划.md` 中指定的一个任务（T 编号），必须立即更新本表的对应行**——状态改为 ✅ 并标注完成日期，备注里写清关键实现点、验证结果与任何偏离计划之处；同时更新表格上方的「当前进度」一句话摘要。未完成的任务不要改动状态。此规则优先于一切，任何会话完成任务后都要执行。

| 任务 | 状态 | 说明 |
| --- | --- | --- |
| T0.1 项目脚手架与应用壳 | ✅ 已完成 | Tauri 2 + React/Vite 工程、导航壳（侧边栏 + 四步顶栏）、6 个占位页、全套图标、README/.gitignore；`npm run build`、`cargo check/test`、`npx tauri dev` 均已验证通过 |
| T0.2 共享类型与 IPC/事件骨架 | ✅ 已完成（2026-12-19） | `src-tauri/src/album/model.rs` 落地架构文档 §4 全部类型（serde camelCase + 可选字段 skip），`frontend/src/api/types.ts` 同构 TS 类型；`bridge.ts` 统一错误包装（`BridgeError` 含错误码，`ErrorCodes` 集中定义）与 `subscribeJob` 事件订阅（jobId 过滤 + cancel 取消订阅）；新增 `demo_job` 长任务样板（分步 emit `job://progress`，收尾 `job://done`/`job://error`）与 `cancel_job`（JobRegistry 协作取消）；「最近项目」页加「测试连接」调试卡片（pong + 进度条 + 错误链路演示）；`cargo test` 13 项全绿（含各结构体序列化往返与 side/error 缺省测试）、`npm run build` 通过。偏离：`demo_job` 用 tauri async command + tokio sleep 实现（Cargo.toml 新增 tokio time feature）；手工 E2E（窗口内点按钮）尚未执行，留待 T0.3 后一并 `npx tauri dev` 验证 |
| T0.3 配置与密钥管理（设置页） | ✅ 已完成（2026-12-19） | `config/mod.rs` 实现 config.json 读写（原子写：临时文件+rename；损坏 JSON 回退默认值 + 一次性中文警告）；`config/secrets.rs` 经 `keyring`（service=`tape-album-assistant`）存 OS 钥匙串，仅暴露 set/has/delete 三接口、无明文读取路径；commands 新增 `get_config`（ConfigView 含一次性 warning）/`set_config`/`set_api_key`/`has_api_key`/`delete_api_key`，启动时 setup 加载配置入 `ConfigState` 全局状态；`设置.tsx` 按原型 07 实现（启用开关、baseUrl/model/temperature、密钥只显"已设置"徽标、默认 DPI/JPG 质量、隐私说明），bridge 增配置/密钥 API；`cargo test` 20 项全绿（新增原子写/损坏回退/往返/警告一次等 7 项）、`npm run build` 通过。偏离：`test_llm_connection` 按计划留待 T2.3；密钥集成测试（set→has→clear）需真实钥匙串，留待手工 E2E 验证 |
| T1.1 文件夹导入闭环 | ✅ 已完成（2026-12-19） | `importer/mod.rs` 实现扫描归类（音频/CUE/图片/其他，大小写不敏感、忽略 .DS_Store 与隐藏文件、不递归）、lofty 头部探测、CUE/图片复制进 `projects/<id>/assets/`（项目自包含）、重复导入经 `projects/index.json` 复用项目 id、`album/persist.rs` 落地 project.json 骨架（原子写）；commands 新增 `pick_folder/pick_files/import_folder/import_files`（tauri-plugin-dialog 回调桥接 oneshot，导入走 spawn_blocking）；`导入.tsx` 按原型 02 实现（拖放区、探测结果表、异常素材表、配对提示）；`cargo test` 30 项全绿（含验收素材集成测试：导入 ≤3s、WAV 探测 44100Hz/2ch/≈2726s、副本自包含、重复导入复用 id）；`npm run build` 通过。**重要事实修正**：验收 WAV 实际时长 ≈2726s（45:26，data 块 480944016 字节实测），开发计划中"54:20/≈3260s"与素材不符，以文件真实数据为准；手工 E2E（窗口内选文件夹）留待验证 |
| T1.2 CUE 解析引擎 | ✅ 已完成（2026-12-19） | `audio/cue.rs` 落地：编码探测链 UTF-8→GB18030→UTF-8 强读（均附中文 warning）、REM/PERFORMER/TITLE/FILE/TRACK/INDEX 解析、`MM:SS:XX` 时间轴换算；曲目时长=下一曲起点−本曲起点，末曲=lofty 总时长−起点（附"推算值"warning）；部分失败不整体失败（缺 INDEX 01 跳过并警告、全部缺失才报错）。commands 新增 `parse_cue(cuePath, audioPath?)`（spawn_blocking），bridge 增 `parseCue`；夹具 `src-tauri/tests/fixtures/album-{utf8,gbk}.cue`；`cargo test` 40 项全绿（含 GBK/UTF-8 双夹具 10 首、首曲 33s 起点、截断/乱二进制不 panic、缺 INDEX 01 跳过、端到端集成 totalDuration 与 lofty ±1s）。**两处素材事实修正**：① 素材 CUE 时间轴第三段实为"秒"而非规范帧（INDEX 01 00:00:33=33s），按"第三段 <60 为秒、60–74 按帧回退"解析（TRACK 05 的 18:47:63 为抓轨软件溢出 bug，回退后保留并警告）；② 开发计划"首曲时长 04:13±1s"按帧口径计算（253s），与素材真实时间轴（281s=04:41）不符，以素材为准，已记入已知事实备注 |
| T1.3 CUE 接入与歌单只读展示 | ✅ 已完成（2026-12-19） | 导入页「下一步」写入共享状态并跳转歌单核对页；新建 `frontend/src/state/项目.ts`（极简发布订阅 store，T1.4 迁 Zustand）、`frontend/src/utils/时间.ts`（格式化分秒/时长）；`歌单核对.tsx` 只读态按原型 03：专辑信息条、曲目表（序号/曲名/起始/时长/来源徽标）、统计条、警告区、重新解析按钮、解析失败中文提示与无 CUE 引导；前端测试落地：`时间.test.ts` 5 用例（node:test + tsx，`npm test` 运行），tsconfig exclude 测试文件，新增 devDeps tsx/@types/node；`cargo test` 40 项、`npm run build`、`npm test` 全绿。偏离：开发计划"总时长 54:20"为旧素材口径，实际显示 45:26（≈2726s，见已知事实备注）；组件渲染测试（10 行断言）未引入 React 测试框架，以数据层测试覆盖，留待后续如引入 Vitest 补 |
| T1.4 歌单编辑与项目持久化 | ✅ 已完成（2026-12-19） | `album/persist.rs` 落地完整 `AlbumState`（导入+歌单+CUE/音频路径+封面布局占位）、save（原子写 + `project.bak.json` 轮转）、load（主文件损坏回退备份 + 中文警告）、最近项目索引 `recent.json`（去重、updatedAt 降序、上限 10）；`album/mod.rs` 新增 `validate_tracks`（重叠/回退/空歌单/末曲零时长，5 项单测）；commands 新增 `save_project/load_project/list_recent_projects`（spawn_blocking）；前端引入 **Zustand**：`state/项目.ts` 重写为 store（AlbumState + 500ms 防抖自动保存 + 保存状态/错误可见），`歌单核对.tsx` 升级可编辑（曲名内联编辑、A/B 面下拉、上/下移、删除二次确认、手动添加、统计与校验实时更新、自动保存指示），`最近项目.tsx` 实现列表（相对时间、打开跳转），`导入.tsx` 改用 store；`types.ts/bridge.ts` 增 AlbumState/LoadedProject/RecentEntry 与三个 API；`cargo test` 49 项、`npm test` 7 项（含防抖合并逻辑）、`npm run build` 全绿。偏离：防抖测试验证的是抽离的纯逻辑副本（Node 下无法加载 Tauri IPC 模块），store 本体链路留待手工 E2E；导入时 projectId 仍为前端临时 id（`import-<ts>`），T1.5 起如需打通"导入即建项目"可改为 importer 返回真实 id |
| T1.5 封面布局模型与 J 卡 SVG 生成 | ✅ 已完成（2026-12-19） | J 卡规格已确认（2026-12-19 用户决定：默认正 122×122 + 脊 12 + 背 122×122 + 出血 3mm，且支持自定义尺寸）。`cover/templates.rs` 集中模板常量 + `default_jcard_layout`/`custom_layout`；`cover/svg.rs` 编译器：mm→px（96/25.4）换算、背面\|脊\|正面横排、折线/出血虚线开关、文本自动换行（CJK 全宽/拉丁 0.55 宽估算）与对齐、图片 clipPath 裁剪、XML 全转义；`cover/layout.rs` 歌单→背面曲目列表工具；`cover/raster.rs` `validate_svg`（resvg 0.45 解析校验）；commands 新增 `default_cover_layout/custom_cover_layout/preview_cover`，bridge 同步；`cargo test` 64 项全绿（快照断言版面尺寸/三面/折线开关差异/`&<>`转义/custom 尺寸生效/resvg 可解析）；手工验证：`examples/svgdump.rs` 输出 /tmp/jcard-preview.{svg,png}，PNG 肉眼确认三段式布局与折线正确。**已知限制**：resvg 默认无字体文件，中文暂不显示于光栅化结果（SVG 文本正确，快照测试锁定）；字体嵌入按计划在 T1.7（fontdb）解决 |
| T1.6 封面设计页 | ✅ 已完成（2026-12-19） | `cover/layout.rs` 新增 `layout_from_track_list`：按 ~22min/面拆 A/B（首曲必入 A）、写回 side 字段、生成正面（封面图+标题+歌手+A 面曲目）/背面（B 面曲目）/脊（专辑名·歌手）元素，4 项新单测；commands 新增 `build_cover_layout`（返回布局+更新后歌单）；`封面设计.tsx` 按原型 05 三栏实现：左（规格切换[标准 J 卡/自定义尺寸]/标记开关/版面 tab/元素列表/添加删除）、中（缩放画布 + `dangerouslySetInnerHTML` 内联 SVG，300ms 防抖 `preview_cover`）、右（文本/图片/分割线属性面板，immutable 更新）；布局经 `coverLayout` 字段纳入 project.json（保存布局按钮 → 立即保存）；歌单改动后显示"同步曲目文本"提示；歌单核对页接通「确认歌单，去设计封面 →」入口；`cargo test` 67 项、`npm test` 9 项（新增 immutable 更新 2 项）、`npm run build` 全绿。偏离：画布元素拖拽未实现（原型提到拖动，本期以属性面板 X/Y 数值编辑替代，拖拽留待 Phase 3 优化）；"改属性→preview 载荷含新值"以 300ms 防抖 + 同一 SVG 编译器保证同源，无独立接口测试（纯前端） |
| T1.7 光栅化与导出闭环 | ✅ 已完成（2026-12-19） | `cover/raster.rs`：fontdb 扫描系统字体目录（macOS 含 ~/Library/Fonts，本机有 Noto Sans CJK SC）+ resvg 按目标 DPI 光栅化（px = mm×dpi/25.4），5 项单测；`export/mod.rs` 统一入口 + 文件名规则 `<专辑名>-封面-<规格>-<DPI>dpi.<ext>` + 清洗函数；`export/{png,jpeg,pdf}.rs`：PNG 直写、JPG 质量 92、PDF（printpdf 0.11 `images` feature，RawImage RGB8 XObject 按 DPI 铺满页面 + 含标记时底部标注条；中文标注由位图承载，PDF 内不嵌中文字体）；commands 新增 `export_cover`（job://progress 进度 + JobRegistry 取消）；`导出.tsx` 按原型 06：格式/DPI/标记/输出目录、实时预览（同一 SVG 编译器）、成功/失败/重试卡片、装订提示；封面设计页加「下一步：导出打印 →」。**Phase 1 里程碑达成（验收标准第 1、2、4 条的链路全部打通）**。`cargo test` 78 项、`npm test` 9 项、`npm run build` 全绿。偏离：① PDF 尺寸标注用标注条+UI 文案替代 printpdf 文字注记（避免内置字体仅英文的限制）；② 输出目录"浏览…"暂用 prompt 输入（pick_folder 目录选择器留待 Phase 3 接 tauri-plugin-dialog）；③ 三格式"一致画面抽样像素比对"未做独立测试（同源光栅化保证，PNG/JPG/PDF 各自有存在性与尺寸断言）；④ 手工 E2E（窗口内全链路走到打印预览）待 `npx tauri dev` 验证 |
| T2.1 静音检测分轨引擎 | ✅ 已完成（2026-12-19） | `audio/silence.rs` 落地：symphonia 流式解码 f32（1s 块/块连续无重叠，跨块余样 carry 传递防丢样本），逐块 RMS→dBFS 与阈值比较，连续低于阈值且累计 ≥minSilenceSec 判静音段、取段中点切分；首曲从 0、末曲到文件尾；过短曲目（<minTrackSec）过滤并入相邻段并警告；参数化 thresholdDb/minSilenceSec/chunkSec/minTrackSec（`SilenceParams` 新增 `min_track_sec` 字段，serde default=10 向后兼容）；进度/取消以回调注入（`SilenceProgress` + AtomicBool），commands 新增 `analyze_silence`（spawn_blocking + job://progress kind="silence" 300ms 节流 + JobRegistry 取消，错误码 cancelled/audio）并注册。**踩坑记录**：① symphonia `ReadOnlySource` 的 `is_seekable()=false` 会让 RIFF reader 的 `ignore_bytes` 走非 seek 路径导致偏移错乱，必须直接用 `File`/`Cursor`（自带 MediaSource 实现）；② WAV 解码包 1152 样本与 1s 块（22050 样本）不整除，跨块边界的包需 carry 保留余样，否则每块丢样本；③ RMS dB 值与线性阈值单位必须统一（曾把 dB 与线性值直接比较导致全静音误判）。`cargo test` 93 项全绿（新增 9 项单测：3 段噪声+2 段静音切分误差 <chunkSec、阈值边界、短静音不切、过短段过滤、超短音频、全静音不 panic、非音频中文错误、进度回调、取消中止）；集成对照（`#[ignore]`，素材在位时 `--ignored` 运行）：459MB 验收 WAV 切出 10 段、内存增长 0MB（峰值 RSS 抽查 <100MB DoD 达标）。**素材事实**：默认参数（−40dB/2s）下部分曲目边界漏检（曲目间静音深度不一，如 cue[2] 起点 314s 处静音不足 −40dB），与 CUE 逐曲对照 0/10 达 <2s；调 −35dB/2s 可切 13 段（含 33s 正确切分但多 3 个误切分）——DoD 按开发计划原文以"≥9 切分点 + 内存"为准，逐曲误差留待 T2.2 参数调优时复核 |
| T2.2 静音分轨接入与交互 | ✅ 已完成（2026-12-19） | 后端：`TrackListResult` 新增可选 `silence` 字段（`SilenceSegment{startSec,endSec}` 达标静音段列表，CUE 解析为 None，serde skip），`silence.rs` 分析时收集静音段并产出报告（短静音逐条警告 + "共标记 N 个静音段"调参提示，2 项新单测）；前端：`utils/分轨.ts` 纯逻辑（参数校验/时间到坐标换算/合并分轨结果——曲名与 A/B 面按起点 ±3s 就近继承）+ 9 项单测；`components/分轨时间轴.tsx`（SVG 时间轴：红色静音段 + 蓝色切分点，点击切分点滚动定位并高亮曲目行）；`components/分轨参数弹窗.tsx`（阈值/最短静音/最短曲目，校验后"应用并重新分轨"）；`歌单核对.tsx` 分轨模式（无 CUE 且有音频时）：引导文案、「▶ 开始静音分轨/↻ 重新分轨」、「⚙ 分轨参数…」、进度卡（进度条 + 已分析秒数 + 切分点计数，300ms 节流事件驱动）、「✕ 取消分轨」（jobId 从首个进度事件获得 → cancel_job，取消后保留已切结果不覆盖歌单）、中文错误横幅；bridge 增 `analyzeSilence`，types 同步 `SilenceParams.minTrackSec`/`SilenceSegment`/`TrackListResult.silence`。`cargo test` 95 项、`npm test` 19 项、`npm run build` 全绿；验收素材集成对照仍通过（10 段、内存 0MB）。偏离：① 进度条"已分析秒数"由 progress 分数 × 旧歌单总时长换算（旧歌单为空时显示 0，完成后以真实总时长为准）；② "边分析边渲染已切曲目"未实现（命令返回值在分析结束才到达，流式增量需重构为事件载荷，留待 Phase 3 视需要优化）；③ 时间轴"拖动微调切分点"未实现（原型提及，以点击定位 + 曲目行编辑替代）；④ 手工 E2E（窗口内无 CUE 文件夹全链路）留待 `npx tauri dev` 验证 |
| T2.3 LLM 客户端与流式通道 | ✅ 已完成（2026-12-19） | `llm/client.rs`：OpenAI 兼容 `POST {base_url}/chat/completions`（stream=true），reqwest 0.12（rustls + stream feature）+ 自研 SSE 解析器（空行分事件/半包缓存/跨块拼接/`[DONE]`/非 JSON 行跳过/CRLF 边界，9 项单测）；60s 超时、5xx/网络错误自动重试一次（4xx 不重试）、错误中文映射（401/403 密钥、404 地址、429 限流、5xx 内部错误、连接失败 → `llm_unavailable`）；`请求错误` 枚举区分 Http/Transport。`llm/prompts.rs`：track-infer/track-clean/cover-advise/sides-split 四模板（系统模板+用户数据 JSON、输出 JSON 约束，3 项单测）。`config/secrets.rs` 新增 `load_api_key`（仅 Rust 内部使用，注释明确禁止注册 IPC/回显）。commands 新增 `test_llm_connection`（先 set_config 落盘再发最小请求，返回延迟+模型自报名/失败原因）与 `llm_suggest`（scene → 模板渲染 → 流式：增量 emit `llm://token`、完成 `llm://done`、失败 `llm://error`，requestId 关联）；model 新增 `LLM_UNAVAILABLE_CODE`/`LlmDoneEvent`/`LlmErrorEvent`/`LlmConnectionTest`（旧 LlmTokenEvent 去重）。前端：设置页「测试连接」真实接入（成功显示延迟+模型回复，失败显示原因；未启用时按钮禁用），bridge 增 `testLlmConnection`/`llmSuggest`，types 同步。**集成测试**（`tests/llm_mock.rs`，本地 mock TCP HTTP 服务，5 项）：流式增量按序拼接、首次 500 二次成功（恰好请求两次）、连通性测试延迟、连接失败中文错误、未配置地址返回 `llm_unavailable`。`cargo test` 107+5 项全绿零警告、`npm test` 19 项、`npm run build` 通过。偏离：① Tauri command 的 async 闭包需 `Send`，`chat_stream` 回调签名改为 `impl FnMut(&str) + Send`；② reqwest::Error 无法外部构造，HTTP 状态码错误用 `请求错误::Http(u16)` 包装；③ 手工 E2E（真实 Ollama/断网置灰）留待验证；④ `llm_suggest` 的 cover-advise/sides-split 场景模板已就位但命令入口留待 T2.5 接通 payload 契约 |
| T2.4 LLM 曲目辅助接入 | ✅ 已完成（2026-12-19） | 后端：`track_infer` 模板重构为时间轴契约（artist/album/year/fileName/trackStartsSec，数组长度=时间轴条目数；发送内容最小化，纯文本不含音频），`llm_suggest` track-infer 分支同步（缺时间轴报中文错误）；mock 集成测试新增"10 曲名 SSE 分片下发→JSON 可解析"（共 6 项）。前端：`utils/llm建议.ts` 纯逻辑——JSON 解析（合法/```json 围栏/前后夹杂说明文字/括号平衡/非法返回 null）、推断/清理响应→建议条目（清理场景无变化条目不勾选）、收集勾选项，12 项单测；`components/AI曲目建议弹窗.tsx`——流式逐字展示（subscribeLlm 订阅 llm://token）→ 解析为逐条「采纳/忽略」表格（默认全选）→「应用勾选项（N 条）」；JSON 解析失败自动重试一次，仍失败展示原始文本（可选中复制）；`bridge.ts` 增 `subscribeLlm`（requestId 过滤 + cancel）；`歌单核对.tsx` 两入口——分轨模式「✨ AI 推断曲目名」（payload 含文件名/专辑名/时间轴，应用后只填名称不改时间、source=llm）、CUE 模式「✨ AI 清理曲名」（仅当曲名疑似含杂质时显示：`[xxx.com]` 类后缀或【】括注，附提示横幅；应用后 source=llm 徽标可见）；LLM 未启用/未配置时按钮置灰（getConfig 探测，FR5 降级）。`cargo test` 107+6 项、`npm test` 31 项、`npm run build` 全绿。偏离：① "mock LLM 返回 10 曲名→勾选 2 条应用→歌单仅 2 条变化"的组件级集成测试未做（无 React 测试框架，以纯逻辑测试覆盖解析/收集 + mock 服务测试覆盖 JSON 契约，组件链路留待手工 E2E）；② infer payload 的 year 暂无数据来源（AlbumState 无年份字段，传 undefined，模板已支持）；③ 手工 E2E（真实 DeepSeek 推断/清理全链路）留待 `npx tauri dev` 验证 |
| T2.4 改进：推断线索增强 | ✅ 已完成（2026-12-19） | 用户反馈 AI 推断曲目名不准，做两项改进：① `utils/素材信息.ts` 文件名解析（抓轨命名 `歌手.-.[专辑](年份)[格式]` 及 `歌手 - 专辑 (年份)` 宽松形式 → artist/album/year），7 项单测；歌单页 infer payload 改为「文件名解析优先、歌单字段兜底」，year 不再是恒空；② `AI曲目建议弹窗` 增加「查看将发送给模型的内容」展开区（歌手/专辑/年份/文件名/切分点数的纯文本摘要，透明化模型所见）；③ `track_infer` 系统提示词强化：没有把握一律空字符串占位、不要编造/不用其他专辑凑数、优先用文件名线索确认专辑身份。`npm test` 38 项、`cargo test` 113 项、`npm run build` 全绿 |
| T2.4 改进二：推断保守性调优 | ✅ 已完成（2026-12-19） | 用户实测（童安格《跟我来》1987）：线索齐全但 deepseek-flash 只推出 1 首、其余留空——轻量模型对老专辑记忆弱 + 提示词"宁缺毋滥"过严。调优：① `track_infer` 提示词改为「记得的部分先填、不记得留空，即使只记得少数也尽量填写，不要整体留空」，严禁编造条款保留；② `llm_suggest` 对 track-infer/track-clean 场景强制 temperature ≤ 0.1（回忆型任务压确定性，其余场景沿用用户配置）。`cargo test` 113 项全绿 |
| T2.4 改进三：联网搜索 | ✅ 已完成（2026-12-19） | 用户要求"让 AI 上网搜索"。核实 DeepSeek 官方文档：`/chat/completions` 支持在 `tools` 中声明 `deepseek_web_search` / `deepseek_read_url`（仅 deepseek-flash 识别，tool_choice 不能指定否则 400，是否搜索由模型判断）。实现：① `ChatRequest` 新增 `web_search: bool`，`请求体()` 开启时注入 tools 声明（新增 1 项单测：tools 含两个 DeepSeek 工具、未开启时无 tools）；② `llm_suggest` 对 track-infer 场景置 `web_search=true`（其余场景/false）；③ `track_infer` 提示词新增第 7 条"开启联网搜索时优先用搜索结果核实曲目表，记忆与搜索冲突时相信搜索"；④ 弹窗"发送内容"摘要增加"联网搜索：已开启"行。`cargo test` 108+6 项、`npm test` 38 项、`npm run build` 全绿。**注意**：联网搜索是 DeepSeek 扩展，非 DeepSeek 服务（如本地 Ollama）不识别该 tools 声明，可能报 400——track-infer 场景目前固定开启，若用户用非 DeepSeek 服务推断失败属预期（错误信息会提示） |
| T2.4 改进四：专辑信息回退显示 | ✅ 已完成（2026-12-19） | 用户反馈分轨模式专辑名/歌手显示「（未标注）」——静音分轨结果不含 albumTitle/artist（音频分析无此信息）。修复：歌单核对页信息条改为「歌单字段 → 文件名解析（素材信息.ts）→（未标注）」三级回退，专辑名后附年份（解析自文件名）；CUE 解析结果自带字段则直接用。`npm run build`、`npm test` 38 项全绿 |
| T2.4 改进五：专辑信息可编辑 | ✅ 已完成（2026-12-19） | 用户要求专辑名/歌手可修改。歌单核对页信息条的专辑名/歌手由只读文本改为输入框（初始值=歌单字段→文件名解析回退，与改进四一致），onChange 即写入歌单字段（albumTitle/artist）并经 store 500ms 防抖自动保存；清空输入=清除字段（显示占位符「（未标注，可输入）」）；年份仍从文件名解析、显示在标签上不可编辑。`npm run build`、`npm test` 38 项全绿 |
| T2.4 改进六：歌单→封面同步修复 | ✅ 已完成（2026-12-19） | 用户反馈：AI 推断出曲名/专辑/歌手后，封面设计页仍显示「未命名专辑」「A/B 面」与空曲目。根因：封面设计页的歌单变化检测只比对 `tracks` 的 JSON（不含 albumTitle/artist），且只弹「同步曲目文本」提示不自动执行；歌单页编辑专辑信息时输入框值被文件名解析回退"弹回"。修复：① 封面设计页同步签名改为 `tracks + albumTitle + artist` 联合 JSON，歌单变化（含 AI 应用/手动编辑）时**自动重新生成布局**（不再只提示），同步完成后清除提示；② 歌单页新增 `解析覆盖` state——用户显式编辑专辑名/歌手后，显示值跟随输入而不被文件名解析覆盖。`npm run build`、`npm test` 38 项、`cargo test` 114 项全绿 |
| T2.4 改进七：封面布局过时检测修复 | ✅ 已完成（2026-12-19） | 用户反馈 AI 结果仍未带到封面页。根因：封面设计页「已保存布局直接恢复」逻辑无条件执行——之前访问封面页时生成的「未命名专辑」默认布局被保存进项目，之后每次进入都恢复旧布局、跳过重新生成；且同步检测要求 `上次歌单.current` 非空才比对，恢复路径下该 ref 为空 → 永远不触发重新生成。修复：① 恢复保存布局时置 `上次歌单.current = ""`；② 同步检测改为"空签名也参与比对"（与当前歌单不一致即重新生成）。效果：保存的布局一旦与最新歌单（tracks+albumTitle+artist）不一致就自动用最新歌单重建。`npm run build`、`npm test` 38 项全绿 |
| T2.4 改进八：分轨模式专辑名/歌手带入封面 | ✅ 已完成（2026-12-19） | 用户反馈分轨模式点「确认歌单，去设计封面」后封面显示「未命名专辑 / A/B 面」（曲目正常）。根因：静音分轨结果不含 albumTitle/artist，歌单核对页的显示值来自文件名解析回退（仅展示层），而封面布局生成只读歌单字段 → 字段为空即回退默认值（已用 Rust 示例复现确认，非 SVG 渲染问题）。修复：「确认歌单，去设计封面 →」按钮 onClick 先把显示值（歌单字段 → 解析覆盖 → 文件名解析的最终结果）写回歌单字段并立即保存，再跳转。`npm run build`、`npm test` 38 项全绿 |
| T2.5（Phase 2 收尾） | ✅ 已完成（2026-12-19） | 后端：`llm/prompts.rs` 重写 sides-split（曲目序号/曲名/时长/当前归属 → `{"sides":{"1":"A",...}}`，优先沿用当前归属、仅失衡时调整）与 cover-advise（专辑/歌手/当前书脊文案/规格 → `{"spineText":"..."}`，实体磁带惯例「专辑名 · 歌手」）模板；`commands.rs` 的 `llm_suggest` 接通两场景 payload 契约（发送内容最小化，纯文本不含音频/图片本体）；新增 `cover/advise.rs`——`parse_side_map`（sides JSON → 曲目 id 映射，序号超出忽略+警告/缺映射保留原 side/非法值中文报错，5 项单测）、`apply_side_map`（写回 Track.side + 重排内折页 A/B 曲目文本，B 段起点随 A 段视觉高度联动）、`apply_spine_text`（书脊逐字竖排替换，字号自适应同 layout 口径，1 项单测）；新增 `apply_design_advise` 命令（围栏/夹杂文字容错的 `extract_json_object`，2 项单测）并注册。前端：`utils/llm建议.ts` 新增 `解析拆分响应/拆分差异/解析书脊响应/设计响应转条目`（9 项新单测）；`components/AI设计建议弹窗.tsx`（流式展示 → 逐条「采纳/忽略」，默认勾选，解析失败自动重试一次后展示原始文本，「查看将发送给模型的内容」隐私摘要）；`bridge.ts` 增 `applyDesignAdvise`；`封面设计.tsx` 右栏下方新增「✨ AI 设计建议」卡片（LLM 未启用置灰 FR5、应用前存快照、`↩ 撤销上次建议` 恢复快照、警告横幅）。**集成测试**（llm_mock.rs 新增 1 项）：mock SSE 分片下发 sides 映射 → 解析 → apply_side_map 后 B 面 5 首、内折页文本刷新。**Phase 2 里程碑达成**（三种识别方式 + 全部 AI 辅助可用）。`cargo test` 117+7 项、`npm test` 47 项、`npm run build` 全绿零警告。偏离：① cover-advise 建议范围收窄为书脊文案一条（开发计划原文"元素位置/字号建议值"受默认布局生成逻辑约束——重建布局会覆盖位置类修改，故仅落地可独立撤销的书脊文案，A/B 拆分承担"排版建议"主体）；② 撤销为整体快照恢复（恢复应用前 布局+歌单），非逐条撤销；③ 手工 E2E（真实 LLM 全链路：点按钮 → 流式 → 逐条勾选 → 应用 → 撤销）留待 `npx tauri dev` 验证 |
| T3.1 降级矩阵与全局错误处理收尾 | ✅ 已完成（2026-12-20） | 前端：新增 `utils/错误文案.ts`——错误码→中文标题+建议操作集中映射（覆盖 Rust `JobErrorCode` 全部 7 项 + `llm_unavailable`，audio 码带「改用 CUE/多文件/手动添加」降级引导，llm 码带「未配置不影响其他功能」提示），未知码兜底「未知错误」；新增 `components/错误横幅.tsx` 统一错误横幅（中文标题 + message + 建议 + 可折叠「技术详情（错误码）」收纳英文码，杜绝裸英文外露），**全站 9 处**错误横幅统一替换（导入/我的项目/歌单核对×2/封面设计×2/导出/设置/AI 两弹窗）；新增 `components/错误边界.tsx` React ErrorBoundary 挂载于 `main.tsx` 根部（中文兜底页：重试/返回首页，错误堆栈收纳进 details，防白屏）；`Shell.tsx` 新增全局错误提示区——store 的错误（打开项目失败）与警告（.bak 恢复提示）此前无 UI 呈现路径，现全局可见。**后端复核（零改动）**：① CUE 乱码→编码探测链 + UTF-8 强读 warning（T1.2 已落地）；② LLM 非法 JSON→前端重试一次后展示原始文本（T2.4/T2.5 已落地）；③ 项目损坏→`persist.rs` 主文件损坏自动 .bak 回退 + warning（T1.4 已落地，本次补前端呈现）；④ 解码失败→silence.rs 中文错误 + audio 码文案带降级引导；⑤ LLM 未配置→各页 AI 按钮置灰（FR5）。测试：`cargo test` 121+7 项、`npm test` 51 项（新增 4 项错误文案映射测试：枚举全覆盖/标题中文非回显/建议操作/未知码兜底）、`npm run build` 全绿。偏离：① 「每类故障注入断言错误码与 UI 状态」的自动化集成测试未做（无 React 测试框架，UI 层行为靠代码审查 + 纯逻辑测试覆盖，故障注入留待 T3.4 手工 E2E 执行）；② 错误横幅详情收纳用 `<details>` 而非弹窗，保持轻量 |
| T3.2 低分辨率警告与导出细节打磨 | ✅ 已完成（2026-12-20） | 后端：新增 `cover/quality.rs`——有效 DPI = 像素宽 ÷ 放置宽(mm) × 25.4（868px/107mm≈206 用例验证），低于导出 DPI 产出中文警告（含文件名 + 建议上限，**不阻断导出**），图片缺失/读取失败静默跳过；`export_cover` 集成校验产出 `ExportResult.warnings` 并新增 `fileSizeBytes` 字段（model.rs + types.ts 同步）；新增 `check_cover_images` 命令（布局+目标 DPI → 警告列表）与 `open_exported` 命令（`open` crate 5 调系统默认应用打开导出文件，路径空/不存在中文报错）。前端：导出页 DPI 选项下实时警告条（随布局/DPI 变化经 `checkCoverImages` 重查，FR4-3 用示例 cover.jpg 868px 场景验证）、结果卡新增文件大小（`utils/文件大小.ts` 3 项单测）+「📂 打开文件」按钮 + warnings 黄色横幅；失败卡改「重试 / 更改输出位置…」双按钮（FR4-4）；封面设计页同步加封面图分辨率警告条（600ms 防抖，按 300 DPI 参考）。测试：`cargo test` 127+7 项全绿（新增 quality 6 项单测：DPI 计算/边界等于阈值不警告/低分产警告高分不警告/缺失静默 + 导出集成 1 项：100px 低分 JPG 300DPI 导出成功且 warnings 含文件名 + 集成断言 fileSizeBytes>0）、`npm test` 54 项、`npm run build` 全绿。**素材实测**：验收 cover.jpg 868×853px，放在 114mm 宽正面图片位 ≈194 有效 DPI → 导出 300/600 DPI 时出警告、150 DPI 不出，符合 T3.2 手工验证预期场景。偏离：① 「打开文件夹」落地为「打开文件」（open crate 直接打开文件本身，macOS 会由默认应用处理；未引入 tauri-plugin-opener/shell scope 配置，避免权限面扩大）；② 封面设计页警告按固定 300 DPI 参考（该页无 DPI 选择，导出页按用户所选 DPI 实时重查为准）；③ 手工 E2E（只读目录导出失败双按钮、真实打印预览）留待 T3.4 |
| T3.3–T3.4（Phase 3 收尾） | ⬜ 未开始（**下一步**） | 性能验证、验收与发布 |

> 任务外改进（2026-12-19）：① 封面设计页「封面规格」卡片新增「🖼 选择封面图…」——原生文件对话框选图后放到正面，位置/大小由系统固定（与 `layout_from_track_list` 同口径：标题区底部 = 10 + 专辑名字号×1.35 + 7，左右留 4mm、距底 4mm，与上方文字协调）；已有封面图则替换源并复位到固定几何（不堆积），无图元素时新增。② 「保存布局 →」改为「保存布局」：保存后**留在本页**并显示成功横幅（2.5s 消失），保存中禁用按钮；保存失败不再跳转；「下一步：导出打印 →」仅在保存成功时跳转。③ **手动封面图丢失修复**（用户反馈选图后往返页面图消失）：根因是恢复已保存布局时 `上次歌单.current` 置空强制重建 + 重建只认导入素材图。修复：恢复保存布局时以当前歌单签名为基准（歌单未变不再重建）；歌单确实变过时重建并**保留当前布局中的封面图**（`初始化(覆盖封面图?)` 新参数）；「↺ 重置布局」传 `"清除"` 回到默认。`npm run build`、`npm test` 47 项全绿。
> 任务外改进（2026-12-19）：④ **删除项目功能**（用户要求）：`album/persist.rs` 新增 `delete_project`（删 `projects/<id>/` 整目录 + 清理 recent.json 与 importer 的 index.json 条目；项目 id 校验拒绝路径分隔符/`..` 防越界；3 项单测）；commands 新增 `delete_project` 命令并注册；前端 `最近项目.tsx` 每行加「删除」按钮 + 二次确认弹窗（红色确认按钮，明示"不可恢复、原始素材文件夹不受影响"）；`state/项目.ts` 新增 `清除项目`（删除当前打开的项目时清空 store 并取消待执行的防抖保存，避免把已删目录写回）。`cargo test` 120+7 项、`npm test` 47 项、`npm run build` 全绿。
> 任务外改进（2026-12-19）：⑤ 「最近项目」页更名「我的项目」（页面文件 `pages/我的项目.tsx`、路由 `/我的项目`、侧边栏入口同步改名），并移除页底的「🧪 调试：测试连接」卡片（T0.2 遗留调试区）；歌单核对页顶部加「← 我的项目」返回按钮。`npm run build` 通过。
> 任务外改进（2026-12-20）：⑥ **封面设计页两处缺陷修复**（用户反馈）：**a. 页面持续刷新/按钮区抖动**——「布局自动持久化」effect 依赖 `[布局, 项目]`，回调里 `使用项目.setState({ 项目: {...} })` 更新 store 引用 → 组件订阅的 `项目` 变化 → effect 再执行 → 再写回，形成 800ms 周期的 setState 自激回环（同时反复触发落盘保存）。修复：新增 `已写回` ref 记录本页刚写回的布局引用，effect 发现是当前这份直接跳过，回环打断。**b. 点「标准 J 卡」后封面内容全部消失**——该按钮此前直接 `布局set(await defaultCoverLayout())` 整体替换为空白默认模板，冲掉曲目/标题/手动封面图。修复：改为在当前布局上 `customCoverLayout(布局, 65, 25, 13.5, 101.5, 出血)`（后端 `resize_layout` 保留全部内容按比例缩放），已是 J 卡时点击无副作用并加悬停提示；彻底清空仍走「↺ 重置布局」。`npm run build`、`npm test` 54 项全绿；窗口内手工确认留待下次 `npx tauri dev`。
> 任务外改进（2026-12-20）：⑦ **规格切换与标记开关三处缺陷修复**（用户反馈）：**a. 自定义尺寸保存后再进入，面板不显示已保存的值**——面板初值硬编码标准 J 卡默认值。修复：新增 `从布局取自定义值`（从 `customSizeMm` 总宽/高反推面板值；布局只存三面总宽，按标准 65:25:13.5 比例拆分），并在 `useEffect([布局])` 中同步——恢复已保存布局或应用自定义后面板即显示实际尺寸。**b. 点「标准 J 卡」后标题仍显示「自定义尺寸」、按钮不高亮**——后端 `resize_layout` 无条件把 `template` 置为 "custom"，缩回标准尺寸也不归位。修复：`resize_layout` 检测目标尺寸恰为标准 J 卡（±0.01mm）时模板归位 "jcard" 且 `custom_size_mm` 置 None（1 项新回归单测）。**c. 「显示出血/折线标记」勾选无作用**——`显示标记` 是独立 useState，与布局 `showMarks` 双状态脱同步（恢复布局/重建后二者不一致，切换写入的值与勾选框显示互相抵消）。修复：勾选框状态改由 `useEffect([布局])` 从 `布局.showMarks` 单向同步，`切换标记` 只写布局。`cargo test` 128+7 项、`npm test` 54 项、`npm run build` 全绿。
> 任务外改进（2026-12-20）：⑧ **自定义尺寸三面宽度精确持久化**（⑦a 的补充，用户反馈改 60/15/12 重进变成 53.4/20.5/11.1）：根因是布局只保存 `customSizeMm`（三面**总宽**+高），⑦a 回显只能按 65:25:13.5 比例猜测拆分，用户输入的具体三面值丢失。修复：`CoverLayout` 新增 `customFaceWidthsMm` 字段（`FaceWidthsMm{front,back,spine}`，serde skip + default，旧项目数据兼容），`resize_layout`/`custom_layout_faces`/`custom_layout` 写入、标准尺寸归位时置 None；前端 types.ts 同步，`从布局取自定义值` 优先读该字段精确回显、无字段（旧数据）才走比例拆分兜底。`cargo test` 127+7 项、`npm test` 54 项、`npm run build` 全绿。
> 任务外改进（2026-12-20）：⑨ **调整尺寸文字越变越小修复**（用户反馈）：根因是 `resize_layout` 把字号按 `新尺寸/旧尺寸` 比例缩放——同一布局反复调尺寸会连乘式缩小（如 0.9×0.88≈0.79），且调回原尺寸也无法恢复。修复：文本字号改为**保持固定**（换卡带盒规格不改变文字大小，只有排版坐标/可用宽度随面宽自适应，`maxWidthMm` 收敛到 `min(原值, 新面宽-2)` 防溢出），分割线粗细同理保持版式常量；顺带删除 rotate==90 的重复分支。新增 1 项回归单测（连续三次调小再调回，字号恒等于初始值）。`cargo test` 128+7 项、`npm test` 54 项、`npm run build` 全绿。注意：**已被缩小的旧布局不会自动恢复**（字号已写死进 project.json），需「↺ 重置布局」或在属性面板改回字号。
> 任务外改进（2026-12-20）：⑩ **文字大小可调性增强**（用户反馈"没办法调整文字大小"）：属性面板「字号（mm）」增强为**数字输入 + 滑块**联动（滑块范围 2–20mm、步进 0.5，与数字框同一 `改属性` 通道、经 300ms 防抖刷新预览）；数字框加正数校验（清空/非法输入不写入布局，避免字号变 0 或 NaN）。选中任意文本元素（元素列表点击）即可调整。`npm run build`、`npm test` 54 项全绿。
> 任务外改进（2026-12-20）：⑪ **字体选择 + 旧数据 snake_case 兼容修复**（用户反馈"没看到调整字号的地方 + 想要字体选项"）。**根因（重要）**：检查真实 project.json 发现早期任务落盘的元素字段是 snake_case（`font_family/font_size_mm/max_width_mm/auto_wrap`），与前端契约（camelCase）不符——前端 `"fontSizeMm" in 元素` 判断失败，属性面板**整个字号/对齐区块都不渲染**（这才是"看不到字号"的真因，⑩ 的滑块用户根本看不到）。修复：`CoverElement::Text` 四个字段加 `#[serde(alias = snake_case, rename = camelCase)]`——反序列化兼容旧数据、序列化始终输出 camelCase；1 项回归单测（旧 snake_case JSON → 反序列化成功 + 序列化为 camelCase）。**字体选项**：新增 `cover/fonts.rs` 的 `list_system_fonts` 命令（fontdb 扫描系统字体目录，复用 raster 的 `加载系统字体`，中文字体关键词优先排序，保证"下拉框可选 = 导出可渲染"）；属性面板文本元素新增「字体」下拉框（当前字体不在系统列表时显示为"（系统未安装）"选项，选择即写入 `fontFamily`）。另修复一处测试遗漏：`单首专辑_ab面至少一首在a` 丢失 `#[test]` 属性（此前一直未被执行）。`cargo test` 130+7 项、`npm test` 54 项、`npm run build` 全绿。注意：旧项目重新打开后元素字段自动以 camelCase 重新落盘（下次保存起即规范化）。

**完成某任务后必须更新本表的对应行**（状态、完成日期、关键备注），这是本文件的维护要求。

已知事实备注：

- Tauri CLI 未全局安装，用 `npx tauri`（根 `package.json` 已含 `@tauri-apps/cli` devDependency）。
- `tauri.conf.json` 的 `beforeDevCommand/beforeBuildCommand` 相对**项目根**（不是 `src-tauri/`）。
- 仓库已 `git init` 并开始提交（WAV 已被 ignore，勿提交大音频）。
- **keyring 必须启用 `apple-native` feature**（T2.3 后修复）：keyring 3.x 无默认 feature，未启用时 macOS 上静默回退到进程内 mock 存储——`set_api_key` 返回成功但密钥根本没进系统钥匙串，`load_api_key` 读到空串，LLM 请求不带 Authorization 头 → DeepSeek 返回 401「密钥无效」。表现为"密钥明明对了却连接失败"。`src-tauri/Cargo.toml` 已改为 `keyring = { version = "3", features = ["apple-native"] }`；排查方法：`security find-generic-password -s tape-album-assistant -a llm-api-key`（查不到条目即 mock 回退）。
- **验收 WAV 实际时长 ≈2726s（45:26）**，开发计划/需求文档中的"54:20/≈3260s"与素材不符（T1.1 实测 data 块 480944016 字节 ÷ 44100Hz×2ch×16bit），后续任务以真实数据为准。
- **验收 CUE 时间轴第三段是"秒"不是规范帧**（T1.2 实测：INDEX 01 00:00:33 = 33s 起点；个别行如 18:47:63 为抓轨软件帧溢出 bug，解析器按"第三段 <60 为秒、60–74 按帧回退+警告"处理）。开发计划中"首曲时长 04:13"按帧口径计算，与素材真实值 281s（04:41）不符，以素材为准。
- **磁带 J 卡（三折页）精确规格**（2026-12-19 用户提供，替代架构文档原 CD 盒式默认值）：展开 103.5×101.5mm = 内折页/曲目单 25mm + 书脊 13.5mm + 正面 65mm（高均 101.5mm），出血 3mm 后 109.5×107.5mm；变体：加厚书脊 14mm、加深内折页 35–40mm（走自定义尺寸）。数据结构中 `back` 字段语义即"内折页"。T1.5 原按 CD J 卡 122×122 实现，已按此规格修正模板与全部相关测试。
- **默认封面设计稿遵循实体磁带惯例**（2026-12-19 参照用户提供的实物设计图优化）：曲目清单只放内折页（SIDE A 上段 + SIDE B 下段 + 底部版权行），正面只放标题区（专辑名+歌手行）与封面图，书脊竖排（CoverElement.Text 新增可选 `rotate` 字段，90 度顺时针）；生成布局时本地清理标题/曲名的来源杂质（`clean_noise`：去除 `[...网站]`/`【】`/论坛括注，不误伤正常括注如"（我还活着）"）。另：封面设计页画布默认缩放 100%。
- ~~需求文档第 6 节「J 卡尺寸规格清单」~~ **已确认并于 2026-12-19 二次修正**：磁带标准三折页（展开 103.5×101.5mm = 内折页 25 + 书脊 13.5 + 正面 65，出血 3mm），详见"已知事实备注"；封面设计页支持**自定义尺寸**（变体：加厚书脊 14mm、加深内折页 35–40mm）。其余 2 个待确认事项见需求文档第 6 节。

## 7. 验收素材

`audios/童安格-梦开始的地方/`：整轨 WAV（约 459MB，54:20）+ **GBK 编码** CUE（10 首曲目）+ cover.jpg（868×853）。需求文档第 5 节的 5 条验收标准全部以此素材为准（CUE 解析、静音分轨、J 卡导出、无 LLM 降级）。
