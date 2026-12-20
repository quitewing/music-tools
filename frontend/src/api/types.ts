/**
 * 前后端共享类型（架构文档 §4，与 src-tauri/src/album/model.rs 同构）。
 *
 * 约定：Rust 侧统一 `#[serde(rename_all = "camelCase")]`，
 * 字段名与本文件一一对应；可选字段对应 Rust `Option` + `skip_serializing_if`。
 * 修改任何字段时必须两侧同步，并核对 model.rs 底部的契约测试。
 */

/** 曲目来源标记 */
export type TrackSource = "cue" | "silence" | "llm" | "manual";

export interface Track {
  id: string;
  /** 1 起始序号 */
  index: number;
  title: string;
  /** 在整轨音频中的起始秒 */
  startSec: number;
  durationSec: number;
  /** A/B 面分配（封面用） */
  side?: "A" | "B";
  source: TrackSource;
}

export interface AudioProbe {
  path: string;
  /** "wav" | "mp3" | ... */
  format: string;
  durationSec: number;
  sampleRate: number;
  channels: number;
  ok: boolean;
  /** ok=false 时的原因 */
  error?: string;
}

export interface ImportResult {
  folder: string;
  /** 探测失败的音频也在列，ok=false */
  audios: AudioProbe[];
  cueFiles: string[];
  /** 复制进项目 assets/ 后的路径 */
  images: string[];
  others: string[];
}

export interface SilenceParams {
  /** 默认 -40 */
  thresholdDb: number;
  /** 默认 2 */
  minSilenceSec: number;
  /** 默认 1 */
  chunkSec: number;
  /** 默认 10（T2.1 新增：过短曲目过滤阈值） */
  minTrackSec: number;
}

/** 检测到的静音段（秒，仅静音分轨结果携带） */
export interface SilenceSegment {
  startSec: number;
  endSec: number;
}

export interface TrackListResult {
  tracks: Track[];
  albumTitle?: string;
  artist?: string;
  totalDurationSec: number;
  /** 如"末曲时长为推算值"、"时间轴重叠" */
  warnings: string[];
  /** 静音分轨检测到的达标静音段（CUE 解析结果为 undefined） */
  silence?: SilenceSegment[];
}

/** 封面元素（按版面，尺寸单位 mm） */
export type CoverElement =
  | {
      kind: "image";
      src: string;
      x: number;
      y: number;
      w: number;
      h: number;
      crop: { offsetX: number; offsetY: number; scale: number };
    }
  | {
      kind: "text";
      text: string;
      x: number;
      y: number;
      fontFamily: string;
      fontSizeMm: number;
      color: string;
      align: "left" | "center" | "right";
      maxWidthMm: number;
      autoWrap: boolean;
      /** 旋转角度（度，顺时针；-90 = 竖排自上而下，书脊常用） */
      rotate?: number;
    }
  | { kind: "divider"; x: number; y: number; lengthMm: number; thicknessMm: number };

export interface SizeMm {
  width: number;
  height: number;
}

export interface CoverFace {
  wMm: number;
  hMm: number;
  elements: CoverElement[];
}

export interface CoverLayout {
  template: "jcard" | "custom";
  customSizeMm?: SizeMm;
  /** 自定义尺寸下三面各自宽度（正面/内折页/书脊，mm）；jcard 为 undefined */
  customFaceWidthsMm?: { front: number; back: number; spine: number };
  /** 默认 3 */
  bleedMm: number;
  /** 出血/折线标记开关 */
  showMarks: boolean;
  faces: {
    front: CoverFace;
    back: CoverFace;
    spine: CoverFace;
  };
}

export interface ExportOptions {
  format: "png" | "jpg" | "pdf";
  /** 默认 300 */
  dpi: number;
  includeMarks: boolean;
  outputPath: string;
}

export interface ExportResult {
  path: string;
  pixelWidth: number;
  pixelHeight: number;
  /** 输出文件大小（字节） */
  fileSizeBytes: number;
  /** 如低分辨率源图警告 */
  warnings: string[];
}

export interface AppConfig {
  llm: { enabled: boolean; baseUrl: string; model: string; temperature: number };
  defaults: { exportDpi: number; jpgQuality: number };
}

/** 静音检测进度（job://progress 中 kind="silence" 的载荷） */
export interface SilenceProgress {
  currentSec: number;
  totalSec: number;
  foundSplits: number;
}

/** LLM 连通性测试结果（test_llm_connection 返回值） */
export interface LlmConnectionTest {
  ok: boolean;
  latencyMs: number;
  /** 模型自报名（成功时） */
  modelInfo?: string;
  /** 失败原因（中文） */
  error?: string;
}

/** 大模型流式 token 事件载荷 */
export interface LlmTokenEvent {
  requestId: string;
  delta: string;
}

/* ---------- 以下为事件/样板载荷（架构文档 §5.2） ---------- */

/* ---------- 项目持久化（T1.4） ---------- */

/** 项目完整状态（与 Rust 侧 album::persist::AlbumState 同构） */
export interface AlbumState {
  projectId: string;
  sourceFolder: string;
  createdAtMs: number;
  updatedAtMs: number;
  title: string;
  import: ImportResult;
  trackList: TrackListResult | null;
  cuePath: string | null;
  audioPath: string | null;
  coverLayout: CoverLayout | null;
}

/** 最近项目索引条目 */
export interface RecentEntry {
  projectId: string;
  title: string;
  updatedAtMs: number;
}

/** load_project 返回 */
export interface LoadedProject {
  state: AlbumState;
  warning?: string;
}

/** 结构化错误（跨 IPC 边界统一格式，message 为中文） */
export interface BridgeError {
  code: string;
  message: string;
  details?: unknown;
}

/** job://progress 载荷 */
export interface JobProgressPayload {
  jobId: string;
  kind: string;
  /** 0–1 */
  progress: number;
  message?: string;
}

/** job://done 载荷 */
export interface JobDonePayload<T = unknown> {
  jobId: string;
  result: T;
}

/** job://error 载荷 */
export interface JobErrorPayload {
  jobId: string;
  error: BridgeError;
}

/** LLM 启用状态的全局快照（llm.enabled=false 时所有 AI 按钮置灰，FR5） */
export interface LlmStatus {
  enabled: boolean;
  /** 密钥是否已设置（不存在明文） */
  apiKeySet: boolean;
}

/** 长任务样板命令的载荷/结果 */
export interface DemoJobRequest {
  steps: number;
  failAtStep?: number;
}

export interface DemoJobResult {
  jobId: string;
  stepsDone: number;
}
