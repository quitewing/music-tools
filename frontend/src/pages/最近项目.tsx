import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { listRecentProjects, toBridgeError } from "../api/bridge";
import type { BridgeError, RecentEntry } from "../api/types";
import { 使用项目 } from "../state/项目";

/** 相对时间（毫秒 → 中文） */
function 相对时间(ms: number): string {
  const diff = Date.now() - ms;
  if (diff < 60_000) return "刚刚";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)} 分钟前`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)} 小时前`;
  return `${Math.floor(diff / 86_400_000)} 天前`;
}

/** 最近项目页（T1.4，参考原型 01） */
export default function 最近项目() {
  const 导航 = useNavigate();
  const 打开项目 = 使用项目((state) => state.打开项目);
  const [列表, 列表set] = useState<RecentEntry[]>([]);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌id, 忙碌idset] = useState<string | null>(null);

  const 刷新 = useCallback(async () => {
    try {
      列表set(await listRecentProjects());
    } catch (error) {
      错误set(toBridgeError(error));
    }
  }, []);

  useEffect(() => {
    void 刷新();
  }, [刷新]);

  const 打开 = useCallback(
    async (entry: RecentEntry) => {
      忙碌idset(entry.projectId);
      await 打开项目(entry.projectId);
      忙碌idset(null);
      导航("/歌单核对");
    },
    [打开项目, 导航],
  );

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>最近项目</h1>
          <div className="sub">打开历史专辑项目继续编辑，或到「导入素材」新建项目</div>
        </div>
        <button className="btn primary" onClick={() => 导航("/导入")}>
          ＋ 导入新专辑
        </button>
      </div>

      {错误 && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{错误.code}] {错误.message}
        </div>
      )}

      {列表.length === 0 ? (
        <div className="empty">
          还没有项目。点击右上「导入新专辑」，选择专辑文件夹开始。
          <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>
            支持 WAV/MP3/FLAC 等音频 + CUE 索引 + 封面图
          </div>
        </div>
      ) : (
        <div className="card">
          <table className="tb" style={{ width: "100%" }}>
            <thead>
              <tr>
                <th>项目</th>
                <th style={{ width: 140 }}>最近编辑</th>
                <th style={{ width: 100 }} />
              </tr>
            </thead>
            <tbody>
              {列表.map((entry) => (
                <tr key={entry.projectId}>
                  <td>{entry.title}</td>
                  <td className="muted">{相对时间(entry.updatedAtMs)}</td>
                  <td>
                    <button
                      className="btn sm primary"
                      disabled={忙碌id === entry.projectId}
                      onClick={() => void 打开(entry)}
                    >
                      {忙碌id === entry.projectId ? "打开中…" : "打开"}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="card" style={{ marginTop: 16 }}>
        <h2>
          🧪 调试：测试连接
          <span className="tag muted">T0.2 · 验证 IPC 与事件链路</span>
        </h2>
        <div className="muted" style={{ fontSize: 12 }}>
          IPC/事件链路样板已移至开发调试用途，详见 git 历史（T0.2）。
        </div>
      </div>
    </div>
  );
}
