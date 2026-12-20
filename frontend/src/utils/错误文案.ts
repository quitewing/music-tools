/**
 * 错误码 → 中文文案集中映射（T3.1，FR5 降级要求）。
 *
 * 约定：后端命令返回的 BridgeError.message 已是中文；此处按错误码
 * 提供中文标题与建议操作，杜绝裸英文错误码/报错外露。
 * 错误码枚举与 Rust 侧 `JobErrorCode`（src-tauri/src/album/model.rs）
 * 及 `LLM_UNAVAILABLE_CODE` 一一对应，枚举全覆盖测试见同目录测试文件。
 */

import { ErrorCodes } from "../api/bridge";

/** 错误码的中文标题（简短，用于横幅开头）。 */
const 标题: Record<string, string> = {
  [ErrorCodes.Cancelled]: "操作已取消",
  [ErrorCodes.Io]: "文件读写失败",
  [ErrorCodes.Audio]: "音频处理失败",
  [ErrorCodes.Config]: "配置错误",
  [ErrorCodes.Llm]: "大模型不可用",
  [ErrorCodes.Export]: "导出失败",
  [ErrorCodes.Unknown]: "未知错误",
  llm_unavailable: "大模型未配置或不可用",
};

/** 错误码对应的建议操作（降级引导，可为空）。 */
const 建议: Record<string, string> = {
  [ErrorCodes.Io]: "请检查文件是否存在、目录是否可写，或到「设置」更换输出目录。",
  [ErrorCodes.Audio]:
    "该音频可能无法解码或格式不受支持；可改用 CUE 文件、多文件模式，或「＋ 手动添加曲目」整理歌单。",
  [ErrorCodes.Config]: "请到「设置」页检查配置后重试。",
  [ErrorCodes.Llm]: "请到「设置」页检查大模型地址与密钥；未配置大模型不影响其他功能。",
  [ErrorCodes.Export]: "请确认输出目录可写后重试，或更换输出目录。",
  llm_unavailable: "请到「设置」页开启并配置大模型；未配置大模型不影响其他功能。",
};

/** 全部合法错误码（Rust 侧枚举 + LLM_UNAVAILABLE_CODE）。 */
export const 全部错误码: readonly string[] = [
  ErrorCodes.Cancelled,
  ErrorCodes.Io,
  ErrorCodes.Audio,
  ErrorCodes.Config,
  ErrorCodes.Llm,
  ErrorCodes.Export,
  ErrorCodes.Unknown,
  "llm_unavailable",
];

/** 取错误码的中文标题；未知码返回「未知错误」。 */
export function 错误标题(错误码: string): string {
  return 标题[错误码] ?? 标题[ErrorCodes.Unknown];
}

/** 取错误码的建议操作文案；无建议返回 undefined。 */
export function 错误建议(错误码: string): string | undefined {
  return 建议[错误码];
}
