/**
 * 项目共享状态（Zustand，T1.4）。
 *
 * - 持有当前项目的 AlbumState（导入结果 + 歌单 + CUE/音频路径）；
 * - 编辑歌单后 500ms 防抖自动保存（save_project），保存状态对 UI 可见；
 * - projectId 为空表示尚未导入（新建项目前）。
 */

import { create } from "zustand";

import { loadProject, saveProject, toBridgeError } from "../api/bridge";
import type { AlbumState, BridgeError, ImportResult, TrackListResult } from "../api/types";

export type 保存状态 = "idle" | "saving" | "saved" | "error";

interface 项目Store {
  项目: AlbumState | null;
  保存状态: 保存状态;
  错误: BridgeError | null;
  警告: string | null;

  /** 导入完成后初始化项目（id 由后端 index 决定，这里先用临时 id，保存时以后端为准） */
  从导入初始化: (导入: ImportResult, 歌单: TrackListResult | null, cuePath: string | null, audioPath: string | null) => void;
  /** 从我的项目打开 */
  打开项目: (projectId: string) => Promise<void>;
  /** 更新歌单（触发防抖自动保存） */
  更新歌单: (歌单: TrackListResult) => void;
  /** 立即保存（如页面卸载前） */
  立即保存: () => Promise<void>;
  /** 清空当前项目（项目被删除后调用，避免后续保存把已删目录写回来） */
  清除项目: () => void;
  清除错误: () => void;
}

let 防抖定时器: ReturnType<typeof setTimeout> | null = null;

export const 使用项目 = create<项目Store>((set, get) => ({
  项目: null,
  保存状态: "idle",
  错误: null,
  警告: null,

  从导入初始化: (导入, 歌单, cuePath, audioPath) => {
    const 现在 = Date.now();
    set({
      项目: {
        projectId: `import-${现在}`,
        sourceFolder: 导入.folder,
        createdAtMs: 现在,
        updatedAtMs: 现在,
        title: 导入.folder.split("/").pop() ?? "未命名项目",
        import: 导入,
        trackList: 歌单,
        cuePath,
        audioPath,
        coverLayout: null,
      },
      保存状态: "idle",
      错误: null,
      警告: null,
    });
  },

  打开项目: async (projectId) => {
    try {
      const { state, warning } = await loadProject(projectId);
      set({ 项目: state, 警告: warning ?? null, 错误: null, 保存状态: "idle" });
    } catch (error) {
      set({ 错误: toBridgeError(error) });
    }
  },

  更新歌单: (歌单) => {
    const 当前 = get().项目;
    if (!当前) return;
    set({ 项目: { ...当前, trackList: 歌单 }, 保存状态: "saving" });
    if (防抖定时器) clearTimeout(防抖定时器);
    防抖定时器 = setTimeout(() => void get().立即保存(), 500);
  },

  立即保存: async () => {
    const 当前 = get().项目;
    if (!当前) return;
    if (防抖定时器) {
      clearTimeout(防抖定时器);
      防抖定时器 = null;
    }
    set({ 保存状态: "saving" });
    try {
      await saveProject(当前);
      set({ 保存状态: "saved", 错误: null });
    } catch (error) {
      set({ 保存状态: "error", 错误: toBridgeError(error) });
    }
  },

  清除项目: () => {
    if (防抖定时器) {
      clearTimeout(防抖定时器);
      防抖定时器 = null;
    }
    set({ 项目: null, 保存状态: "idle", 错误: null, 警告: null });
  },

  清除错误: () => set({ 错误: null, 警告: null }),
}));

/** 测试/调试用：重置状态与防抖队列 */
export function 重置项目Store(): void {
  if (防抖定时器) clearTimeout(防抖定时器);
  防抖定时器 = null;
  使用项目.setState({ 项目: null, 保存状态: "idle", 错误: null, 警告: null });
}
