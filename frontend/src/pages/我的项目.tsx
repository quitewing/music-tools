import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { deleteProject, listRecentProjects, toBridgeError } from "../api/bridge";
import 错误横幅 from "../components/错误横幅";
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

/** 我的项目页（T1.4，参考原型 01） */
export default function 我的项目() {
  const 导航 = useNavigate();
  const 打开项目 = 使用项目((state) => state.打开项目);
  const [列表, 列表set] = useState<RecentEntry[]>([]);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌id, 忙碌idset] = useState<string | null>(null);
  /** 待二次确认删除的项目（null = 无弹窗） */
  const [待删除, 待删除set] = useState<RecentEntry | null>(null);
  const [删除中, 删除中set] = useState(false);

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

  /** 确认删除：清目录与索引，刷新列表；若删的是当前打开的项目则清空状态 */
  const 确认删除 = useCallback(async () => {
    if (!待删除 || 删除中) return;
    删除中set(true);
    try {
      await deleteProject(待删除.projectId);
      const { 项目, 清除项目 } = 使用项目.getState();
      if (项目?.projectId === 待删除.projectId) 清除项目();
      待删除set(null);
      await 刷新();
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      删除中set(false);
    }
  }, [待删除, 删除中, 刷新]);

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>我的项目</h1>
          <div className="sub">打开历史专辑项目继续编辑，或到「导入素材」新建项目</div>
        </div>
        <button className="btn primary" onClick={() => 导航("/导入")}>
          ＋ 导入新专辑
        </button>
      </div>

      {错误 && (
        <div style={{ marginBottom: 14 }}>
          <错误横幅 错误={错误} 可忽略={() => 错误set(null)} />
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
                <th style={{ width: 170 }} />
              </tr>
            </thead>
            <tbody>
              {列表.map((entry) => (
                <tr key={entry.projectId}>
                  <td>{entry.title}</td>
                  <td className="muted">{相对时间(entry.updatedAtMs)}</td>
                  <td>
                    <div className="row" style={{ gap: 6, justifyContent: "flex-end" }}>
                      <button
                        className="btn sm primary"
                        disabled={忙碌id === entry.projectId}
                        onClick={() => void 打开(entry)}
                      >
                        {忙碌id === entry.projectId ? "打开中…" : "打开"}
                      </button>
                      <button
                        className="btn sm"
                        title="删除该项目（项目目录与素材副本一并删除，不可恢复）"
                        onClick={() => {
                          错误set(null);
                          待删除set(entry);
                        }}
                      >
                        删除
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {待删除 && (
        <div className="modal-overlay show" onClick={() => !删除中 && 待删除set(null)}>
          <div className="modal" onClick={(event) => event.stopPropagation()}>
            <h3>删除项目</h3>
            <div className="sub">确定要删除「{待删除.title}」吗？</div>
            <div className="banner warn" style={{ margin: "10px 0" }}>
              将删除该项目的全部数据（歌单、封面布局、导入的素材副本），<strong>不可恢复</strong>。
              原始素材文件夹不受影响。
            </div>
            <div className="foot">
              <button className="btn" disabled={删除中} onClick={() => 待删除set(null)}>
                取消
              </button>
              <button
                className="btn primary"
                style={{ background: "#d33", borderColor: "#d33" }}
                disabled={删除中}
                onClick={() => void 确认删除()}
              >
                {删除中 ? "删除中…" : "确认删除"}
              </button>
            </div>
          </div>
        </div>
      )}

    </div>
  );
}
