/**
 * 静音分轨纯逻辑（T2.2）：参数校验、时间轴切分点坐标换算、分轨结果合并。
 * 与 React/Tauri 解耦，便于 node:test 直接测试。
 */

import type { SilenceParams, TrackListResult } from "../api/types";

/** 分轨参数表单的校验错误（键为字段名）。 */
export type 参数校验错误 = Partial<Record<keyof SilenceParams, string>>;

/** 默认分轨参数（与 Rust 侧 SilenceParams::default 一致）。 */
export const 默认分轨参数: SilenceParams = {
  thresholdDb: -40,
  minSilenceSec: 2,
  chunkSec: 1,
  minTrackSec: 10,
};

/**
 * 校验分轨参数表单：
 * - 静音阈值：−100..−6 dB（高于 −6 几乎全是"静音"，低于 −100 无意义）；
 * - 最短静音时长：0.5..60 秒；
 * - 最短曲目时长：1..600 秒。
 */
export function 校验分轨参数(参数: SilenceParams): 参数校验错误 {
  const 错误: 参数校验错误 = {};
  if (!Number.isFinite(参数.thresholdDb) || 参数.thresholdDb < -100 || 参数.thresholdDb > -6) {
    错误.thresholdDb = "静音阈值应在 −100 到 −6 dB 之间";
  }
  if (!Number.isFinite(参数.minSilenceSec) || 参数.minSilenceSec < 0.5 || 参数.minSilenceSec > 60) {
    错误.minSilenceSec = "最短静音时长应在 0.5 到 60 秒之间";
  }
  if (!Number.isFinite(参数.chunkSec) || 参数.chunkSec < 0.1 || 参数.chunkSec > 10) {
    错误.chunkSec = "分析块长应在 0.1 到 10 秒之间";
  }
  if (!Number.isFinite(参数.minTrackSec) || 参数.minTrackSec < 1 || 参数.minTrackSec > 600) {
    错误.minTrackSec = "最短曲目时长应在 1 到 600 秒之间";
  }
  return 错误;
}

/** 参数表单是否全部合法。 */
export function 参数合法(错误: 参数校验错误): boolean {
  return Object.keys(错误).length === 0;
}

/**
 * 时间轴坐标换算：把秒映射为 [0, 容器宽] 内的像素/百分比位置。
 * totalSec ≤ 0 时返回 0（避免除零）。
 */
export function 时间到坐标(秒: number, 总秒数: number, 容器宽: number): number {
  if (总秒数 <= 0 || 容器宽 <= 0) return 0;
  const 比例 = Math.min(Math.max(秒 / 总秒数, 0), 1);
  return 比例 * 容器宽;
}

/**
 * 分轨结果合并：保留用户已输入的曲名（按起始时间就近匹配，±3s 内），
 * 其余曲名留空待补；静音段与警告取新结果。
 */
export function 合并分轨结果(
  旧歌单: TrackListResult | null,
  新结果: TrackListResult,
): TrackListResult {
  if (!旧歌单) return 新结果;
  const 旧曲目 = 旧歌单.tracks;
  const tracks = 新结果.tracks.map((track) => {
    // 在旧曲目中找起始时间最接近（±3s 内）的一条，继承其曲名与 A/B 面。
    let 最佳: { 距离: number; 标题: string; 面: "A" | "B" | undefined } | null = null;
    for (const 旧 of 旧曲目) {
      const 距离 = Math.abs(旧.startSec - track.startSec);
      if (距离 <= 3 && (最佳 === null || 距离 < 最佳.距离)) {
        最佳 = { 距离, 标题: 旧.title, 面: 旧.side };
      }
    }
    return {
      ...track,
      title: 最佳 && 最佳.标题.trim() !== "" ? 最佳.标题 : track.title,
      side: 最佳?.面 ?? track.side,
    };
  });
  return { ...新结果, tracks };
}
