/**
 * 导入→歌单→封面→导出的跨页共享状态（最简版，T1.3）。
 * T1.4 引入 Zustand 与项目持久化后将迁移到 store。
 */

import type { ImportResult, TrackListResult } from "../api/types";

export interface 项目状态 {
  导入: ImportResult | null;
  歌单: TrackListResult | null;
  /** 当前用于解析的 CUE 路径（项目 assets/ 内副本） */
  cuePath: string | null;
  /** 与 CUE 配对的音频路径（ImportResult.audios[0]，多音频时待 T1.4 选择） */
  audioPath: string | null;
}

export const 空项目状态: 项目状态 = {
  导入: null,
  歌单: null,
  cuePath: null,
  audioPath: null,
};

type 监听器 = (状态: 项目状态) => void;

let 当前状态: 项目状态 = 空项目状态;
const 监听器集合 = new Set<监听器>();

export function 获取项目状态(): 项目状态 {
  return 当前状态;
}

export function 更新项目状态(patch: Partial<项目状态>): void {
  当前状态 = { ...当前状态, ...patch };
  监听器集合.forEach((fn) => fn(当前状态));
}

export function 订阅项目状态(fn: 监听器): () => void {
  监听器集合.add(fn);
  return () => 监听器集合.delete(fn);
}
