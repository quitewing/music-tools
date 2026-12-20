import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  AlbumState,
  AppConfig,
  BridgeError,
  CoverLayout,
  ExportOptions,
  ExportResult,
  DemoJobRequest,
  DemoJobResult,
  ImportResult,
  JobDonePayload,
  JobErrorPayload,
  JobProgressPayload,
  LoadedProject,
  RecentEntry,
  SilenceParams,
  TrackListResult,
  LlmConnectionTest,
} from "./types";

/* ---------- 错误码（与 Rust 侧 JobErrorCode 对应） ---------- */

export const ErrorCodes = {
  Cancelled: "cancelled",
  Io: "io",
  Audio: "audio",
  Config: "config",
  Llm: "llm",
  Export: "export",
  Unknown: "unknown",
} as const;

export type ErrorCode = (typeof ErrorCodes)[keyof typeof ErrorCodes];

/**
 * 结构化错误（跨 IPC 边界的统一格式）。
 * Rust 侧命令返回 `Result<T, BridgeError>`；Tauri 会把 Err 以字符串形式
 * reject，此处先尝试解析 JSON（BridgeError 序列化结果），失败则兜底包装。
 */
export function toBridgeError(raw: unknown): BridgeError {
  if (typeof raw === "string") {
    try {
      const parsed = JSON.parse(raw) as Partial<BridgeError>;
      if (parsed && typeof parsed.message === "string" && typeof parsed.code === "string") {
        return parsed as BridgeError;
      }
    } catch {
      /* 非 JSON，走兜底 */
    }
    return { code: ErrorCodes.Unknown, message: raw };
  }
  if (raw instanceof Error) {
    return { code: ErrorCodes.Unknown, message: raw.message };
  }
  return { code: ErrorCodes.Unknown, message: `未知错误：${String(raw)}` };
}

/** 统一 command 调用：成功返回 T，失败抛出 BridgeError。 */
export async function invokeCmd<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toBridgeError(error);
  }
}

/* ---------- 事件订阅封装 ---------- */

type JobHandlers = {
  /** 进度事件（可选） */
  onProgress?: (payload: JobProgressPayload) => void;
  /** 完成事件；未提供时 done 仅作为收尾信号 */
  onDone?: (payload: JobDonePayload) => void;
  /** 失败/取消事件 */
  onError?: (payload: JobErrorPayload) => void;
};

export interface JobSubscription {
  /** 取消订阅（幂等）。注意：仅解除前端监听，不取消后端任务 */
  cancel: () => Promise<void>;
  /** 仅当订阅时指定了 jobId 过滤，才有意义 */
  jobId?: string;
}

/**
 * 订阅某个 jobId 的任务事件。jobId 缺省时接收全部任务的进度事件
 * （done/error 同样透传，由调用方自行过滤）。
 */
export async function subscribeJob(
  jobId: string | undefined,
  handlers: JobHandlers,
): Promise<JobSubscription> {
  const matches = (id: string) => jobId === undefined || id === jobId;
  const unlistens: UnlistenFn[] = [];
  const add = async (name: string, handler: (payload: never) => void) => {
    unlistens.push(
      await listen(name, (event) => {
        const payload = event.payload as { jobId: string };
        if (matches(payload.jobId)) handler(event.payload as never);
      }),
    );
  };
  if (handlers.onProgress) {
    await add("job://progress", handlers.onProgress as (payload: never) => void);
  }
  if (handlers.onDone) {
    await add("job://done", handlers.onDone as (payload: never) => void);
  }
  if (handlers.onError) {
    await add("job://error", handlers.onError as (payload: never) => void);
  }
  return {
    jobId,
    cancel: async () => {
      while (unlistens.length > 0) unlistens.pop()?.();
    },
  };
}

/* ---------- 样板/示例命令 ---------- */

/** 验证 IPC 通道连通性（T0.1 示例命令） */
export function ping(): Promise<string> {
  return invokeCmd<string>("ping");
}

/** 长任务样板：发起后通过 subscribeJob 接收 ≥2 次进度事件 */
export function demoJob(request: DemoJobRequest): Promise<DemoJobResult> {
  return invokeCmd<DemoJobResult>("demo_job", { request });
}

/** 取消运行中的长任务（返回是否命中） */
export function cancelJob(jobId: string): Promise<boolean> {
  return invokeCmd<boolean>("cancel_job", { jobId });
}

/* ---------- 配置与密钥（T0.3） ---------- */

/** get_config 返回：配置 + 一次性警告（配置损坏回退时为中文提示） */
export interface ConfigView {
  config: AppConfig;
  warning?: string;
}

export function getConfig(): Promise<ConfigView> {
  return invokeCmd<ConfigView>("get_config");
}

export function setConfig(config: AppConfig): Promise<AppConfig> {
  return invokeCmd<AppConfig>("set_config", { next: config });
}

/** 保存 API 密钥到系统钥匙串（界面永不回显明文） */
export function setApiKey(key: string): Promise<void> {
  return invokeCmd<void>("set_api_key", { key });
}

/** 密钥是否已设置（只返回是否存在） */
export function hasApiKey(): Promise<boolean> {
  return invokeCmd<boolean>("has_api_key");
}

/** 清除密钥 */
export function deleteApiKey(): Promise<void> {
  return invokeCmd<void>("delete_api_key");
}

/* ---------- 导入（T1.1，FR1） ---------- */

/** 选择专辑文件夹（取消返回 null） */
export function pickFolder(): Promise<string | null> {
  return invokeCmd<string | null>("pick_folder");
}

/** 多选音频/封面/CUE 文件（取消返回 null） */
export function pickFiles(): Promise<string[] | null> {
  return invokeCmd<string[] | null>("pick_files");
}

/** 导入文件夹（扫描归类 + 探测 + 建项目目录） */
export function importFolder(path: string): Promise<ImportResult> {
  return invokeCmd<ImportResult>("import_folder", { path });
}

/** 导入多选文件 */
export function importFiles(paths: string[]): Promise<ImportResult> {
  return invokeCmd<ImportResult>("import_files", { paths });
}

/* ---------- CUE 解析（T1.2，FR2-1） ---------- */

/** 解析 CUE 文件为歌单（audioPath 缺省时末曲时长记 0 并附警告） */
export function parseCue(cuePath: string, audioPath?: string): Promise<TrackListResult> {
  return invokeCmd<TrackListResult>("parse_cue", { cuePath, audioPath: audioPath ?? null });
}

/* ---------- 静音分轨（T2.1/T2.2，FR2-2） ---------- */

/**
 * 发起静音分轨分析。后端以 jobId 关联 job://progress|done|error 事件，
 * 但 jobId 由后端生成，前端通过 subscribeJob(undefined, …) 接收全部任务事件
 * 并按 kind === "silence" 过滤（同一时刻仅一个分轨任务）。
 */
export function analyzeSilence(
  audioPath: string,
  params?: SilenceParams,
): Promise<TrackListResult> {
  return invokeCmd<TrackListResult>("analyze_silence", {
    audioPath,
    params: params ?? null,
  });
}

/* ---------- LLM（T2.3，FR5） ---------- */

/** 连通性测试（后端按已保存配置发最小请求）。 */
export function testLlmConnection(): Promise<LlmConnectionTest> {
  return invokeCmd<LlmConnectionTest>("test_llm_connection");
}

/**
 * LLM 建议请求（流式）：增量经 llm://token 事件转发（用 subscribeLlm 订阅），
 * 返回最终完整输出。scene ∈ {track-infer, track-clean}（T2.3）。
 */
export function llmSuggest(
  scene: string,
  payload: Record<string, unknown>,
): Promise<string> {
  return invokeCmd<string>("llm_suggest", { scene, payload });
}

/** apply_design_advise 的返回（T2.5）。 */
export interface ApplyDesignAdviseResult {
  layout: CoverLayout;
  trackList: TrackListResult;
  warnings: string[];
}

/**
 * 应用设计建议（T2.5）：后端解析模型 JSON，把建议落到布局与歌单。
 * applySides/applySpine 控制应用哪几条；撤销由调用方保留快照实现。
 */
export function applyDesignAdvise(
  layout: CoverLayout,
  trackList: TrackListResult,
  adviseJson: string,
  applySides: boolean,
  applySpine: boolean,
): Promise<ApplyDesignAdviseResult> {
  return invokeCmd<ApplyDesignAdviseResult>("apply_design_advise", {
    layout,
    trackList,
    adviseJson,
    applySides,
    applySpine,
  });
}

/** LLM 流式事件订阅（llm://token|done|error）。 */
export interface LlmSubscription {
  cancel: () => Promise<void>;
}

/**
 * 订阅 LLM 流式事件。requestId 缺省时接收全部请求的 token
 * （T2.4 场景：调用方在发起请求前订阅，同时只有一个进行中的建议请求）。
 */
export async function subscribeLlm(handlers: {
  requestId?: string;
  onToken?: (事件: { requestId: string; delta: string }) => void;
  onDone?: (事件: { requestId: string; content: string }) => void;
  onError?: (事件: { requestId: string; error: BridgeError }) => void;
}): Promise<LlmSubscription> {
  const matches = (id: string) => handlers.requestId === undefined || id === handlers.requestId;
  const unlistens: UnlistenFn[] = [];
  const add = async (name: string, handler: (payload: never) => void) => {
    unlistens.push(
      await listen(name, (event) => {
        const payload = event.payload as { requestId: string };
        if (matches(payload.requestId)) handler(event.payload as never);
      }),
    );
  };
  if (handlers.onToken) await add("llm://token", handlers.onToken as (payload: never) => void);
  if (handlers.onDone) await add("llm://done", handlers.onDone as (payload: never) => void);
  if (handlers.onError) await add("llm://error", handlers.onError as (payload: never) => void);
  return {
    cancel: async () => {
      while (unlistens.length > 0) unlistens.pop()?.();
    },
  };
}

/* ---------- 项目持久化（T1.4，FR2-4） ---------- */

/** 保存项目（原子写 + 备份轮转 + 最近项目索引更新） */
export function saveProject(album: AlbumState): Promise<void> {
  return invokeCmd<void>("save_project", { album });
}

/** 读取项目（主文件损坏时回退备份并附警告） */
export function loadProject(projectId: string): Promise<LoadedProject> {
  return invokeCmd<LoadedProject>("load_project", { projectId });
}

/** 最近项目列表（最多 10 条，按更新时间降序） */
export function listRecentProjects(): Promise<RecentEntry[]> {
  return invokeCmd<RecentEntry[]>("list_recent_projects");
}

/** 删除项目（项目目录 + recent/index 索引一并清理）。返回是否实际删除了目录。 */
export function deleteProject(projectId: string): Promise<boolean> {
  return invokeCmd<boolean>("delete_project", { projectId });
}

/* ---------- 封面预览（T1.5，FR3-2/3-3） ---------- */

/** 默认磁带 J 卡布局（三折页：正 65×101.5 + 脊 13.5 + 内折页 25×101.5 + 出血 3mm） */
export function defaultCoverLayout(): Promise<CoverLayout> {
  return invokeCmd<CoverLayout>("default_cover_layout");
}

/** 自定义尺寸：在当前布局上调整三面尺寸（保留封面图/标题/曲目等内容，按比例缩放） */
export function customCoverLayout(
  layout: CoverLayout,
  frontWidthMm: number,
  backWidthMm: number,
  spineWidthMm: number,
  heightMm: number,
  bleedMm?: number,
): Promise<CoverLayout> {
  return invokeCmd<CoverLayout>("custom_cover_layout", {
    layout,
    frontWidthMm,
    backWidthMm,
    spineWidthMm,
    heightMm,
    bleedMm: bleedMm ?? null,
  });
}

/** 布局 → SVG 字符串（前端内联渲染） */
export function previewCover(layout: CoverLayout): Promise<string> {
  return invokeCmd<string>("preview_cover", { layout });
}

/** 封面源图分辨率检查（T3.2）：低于目标 DPI 的警告列表，不阻断导出。 */
export function checkCoverImages(layout: CoverLayout, dpi: number): Promise<string[]> {
  return invokeCmd<string[]>("check_cover_images", { layout, dpi });
}

/** 系统可用字体族名列表（中文字体优先；任务外改进——字体下拉框）。 */
export function listSystemFonts(): Promise<string[]> {
  return invokeCmd<string[]>("list_system_fonts");
}

/* ---------- 封面布局生成（T1.6） ---------- */

/** build_cover_layout 的返回：布局 + 写回 A/B 面后的歌单 */
export interface BuildCoverLayoutResult {
  layout: CoverLayout;
  trackList: TrackListResult;
}

/** 由歌单（+ 可选封面图）生成初始封面布局（A/B 面按 ~22min/面拆分） */
export function buildCoverLayout(
  trackList: TrackListResult,
  coverPath?: string,
): Promise<BuildCoverLayoutResult> {
  return invokeCmd<BuildCoverLayoutResult>("build_cover_layout", {
    trackList,
    coverPath: coverPath ?? null,
  });
}

/* ---------- 导出（T1.7，FR4） ---------- */

/** 导出封面为 PNG/JPG/PDF（outputPath 为目录时按文件名规则生成） */
export function exportCover(
  layout: CoverLayout,
  options: ExportOptions,
  albumTitle?: string,
): Promise<ExportResult> {
  return invokeCmd<ExportResult>("export_cover", { layout, options, albumTitle: albumTitle ?? null });
}

/** 在系统文件管理器中打开导出文件（T3.2 结果卡）。 */
export function openExported(path: string): Promise<void> {
  return invokeCmd<void>("open_exported", { path });
}
