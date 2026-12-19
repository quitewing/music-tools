import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { parseCue, toBridgeError } from "../api/bridge";
import type { BridgeError, Track, TrackListResult, TrackSource } from "../api/types";
import { 格式化分秒, 格式化时长 } from "../utils/时间";
import { 使用项目 } from "../state/项目";

let 自增 = 0;
function 新曲目id(): string {
  自增 += 1;
  return `manual-${Date.now()}-${自增}`;
}

/** 重新连续编号 */
function 重编号(tracks: Track[]): Track[] {
  return tracks.map((t, i) => ({ ...t, index: i + 1 }));
}

/** 歌单核对页（T1.4 可编辑，参考原型 03） */
export default function 歌单核对() {
  const 导航 = useNavigate();
  const { 项目, 保存状态, 错误, 警告, 从导入初始化, 更新歌单, 清除错误 } = 使用项目();
  const [解析错误, 解析错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);
  const [删除确认, 删除确认set] = useState<string | null>(null);

  const 歌单 = 项目?.trackList ?? null;

  const 解析 = useCallback(
    async (cue: string, audio: string | null) => {
      忙碌set(true);
      解析错误set(null);
      try {
        const result = await parseCue(cue, audio ?? undefined);
        if (项目) 更新歌单(result);
        else
          从导入初始化(
            { folder: "", audios: [], cueFiles: [], images: [], others: [] },
            result,
            cue,
            audio,
          );
      } catch (error) {
        解析错误set(toBridgeError(error));
      } finally {
        忙碌set(false);
      }
    },
    [项目, 更新歌单, 从导入初始化],
  );

  useEffect(() => {
    if (项目 && !项目.trackList && 项目.cuePath) {
      void 解析(项目.cuePath, 项目.audioPath);
    }
  }, [项目, 解析]);

  /** 编辑歌单的统一入口：重编号 + 触发防抖保存 */
  const 提交歌单 = useCallback(
    (tracks: Track[], 附加?: Partial<TrackListResult>) => {
      if (!项目) return;
      const 基础 = 项目.trackList ?? {
        tracks: [],
        totalDurationSec: 0,
        warnings: [],
      };
      const 新曲目 = 重编号(tracks);
      const 总时长 = 新曲目.reduce((sum, t) => sum + t.durationSec, 0);
      更新歌单({ ...基础, ...附加, tracks: 新曲目, totalDurationSec: 总时长 });
    },
    [项目, 更新歌单],
  );

  const 改曲名 = useCallback(
    (id: string, 标题: string) => {
      if (!歌单) return;
      提交歌单(歌单.tracks.map((t) => (t.id === id ? { ...t, title: 标题 } : t)));
    },
    [歌单, 提交歌单],
  );

  const 改面 = useCallback(
    (id: string, 面: "A" | "B" | "") => {
      if (!歌单) return;
      提交歌单(
        歌单.tracks.map((t) =>
          t.id === id ? { ...t, side: 面 === "" ? undefined : (面 as "A" | "B") } : t,
        ),
      );
    },
    [歌单, 提交歌单],
  );

  const 移动 = useCallback(
    (index: number, 方向: -1 | 1) => {
      if (!歌单) return;
      const 目标 = index + 方向;
      if (目标 < 0 || 目标 >= 歌单.tracks.length) return;
      const 新 = [...歌单.tracks];
      [新[index], 新[目标]] = [新[目标], 新[index]];
      提交歌单(新);
    },
    [歌单, 提交歌单],
  );

  const 删除 = useCallback(
    (id: string) => {
      if (!歌单) return;
      删除确认set(null);
      提交歌单(歌单.tracks.filter((t) => t.id !== id));
    },
    [歌单, 提交歌单],
  );

  const 手动添加 = useCallback(() => {
    if (!歌单) return;
    const 上一首 = 歌单.tracks[歌单.tracks.length - 1];
    const 起点 = 上一首 ? 上一首.startSec + 上一首.durationSec : 0;
    提交歌单([
      ...歌单.tracks,
      {
        id: 新曲目id(),
        index: 歌单.tracks.length + 1,
        title: "新曲目（双击改名）",
        startSec: 起点,
        durationSec: 0,
        source: "manual" as TrackSource,
      },
    ]);
  }, [歌单, 提交歌单]);

  const 校验警告 = useMemo(() => {
    if (!歌单 || 歌单.tracks.length === 0) return [];
    const 警告列表: string[] = [];
    const tracks = 歌单.tracks;
    for (let i = 1; i < tracks.length; i++) {
      if (tracks[i].startSec < tracks[i - 1].startSec) {
        警告列表.push(`曲目 ${i + 1}《${tracks[i].title}》起始时间早于前一首`);
      } else if (tracks[i].startSec < tracks[i - 1].startSec + tracks[i - 1].durationSec - 0.01) {
        警告列表.push(`曲目 ${i + 1}《${tracks[i].title}》与前一首时间重叠`);
      }
    }
    return 警告列表;
  }, [歌单]);

  const 曲目 = 歌单?.tracks ?? [];
  const 平均时长 = 曲目.length > 0 ? (歌单?.totalDurationSec ?? 0) / 曲目.length : 0;

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>歌单核对 · CUE 解析结果</h1>
          <div className="sub">来源：{项目?.cuePath ? 文件名(项目.cuePath) : "未选择 CUE"}</div>
        </div>
        <div className="row">
          {项目?.cuePath && (
            <button className="btn" disabled={忙碌} onClick={() => 项目.cuePath && void 解析(项目.cuePath, 项目.audioPath)}>
              ↩ 重新解析
            </button>
          )}
          <button className="btn" disabled={!歌单} onClick={手动添加}>
            ＋ 手动添加曲目
          </button>
          <span className="muted" style={{ fontSize: 12, minWidth: 72 }}>
            {保存状态 === "saving" && "保存中…"}
            {保存状态 === "saved" && "✓ 已自动保存"}
            {保存状态 === "error" && "保存失败"}
          </span>
          <button
            className="btn primary"
            disabled={!歌单 || 曲目.length === 0}
            onClick={() => 导航("/封面设计")}
          >
            确认歌单，去设计封面 →
          </button>
        </div>
      </div>

      {(错误 || 解析错误) && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{(解析错误 ?? 错误)!.code}] {(解析错误 ?? 错误)!.message}
          <button className="btn link" style={{ marginLeft: 8 }} onClick={清除错误}>
            忽略
          </button>
        </div>
      )}
      {警告 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          {警告}
        </div>
      )}

      {!项目 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          尚未导入素材。请先回「导入素材」页选择专辑文件夹。
        </div>
      )}

      {项目 && !歌单 && !解析错误 && (
        <div className="banner info" style={{ marginBottom: 14 }}>
          {项目.cuePath
            ? "正在解析 CUE…"
            : "未检测到 CUE 文件。静音分轨在 Phase 2 提供；可点「手动添加曲目」创建空歌单。"}
        </div>
      )}

      {项目 && !歌单 && (
        <div style={{ marginBottom: 14 }}>
          <button className="btn" onClick={手动添加} disabled>
            手动创建歌单（T1.4 最简版：有 CUE 解析失败时可改用）
          </button>
        </div>
      )}

      {歌单 && (
        <>
          <div className="card" style={{ marginBottom: 16 }}>
            <div className="grid c3">
              <div className="field" style={{ marginBottom: 0 }}>
                <label>专辑名</label>
                <div>{歌单.albumTitle ?? "（未标注）"}</div>
              </div>
              <div className="field" style={{ marginBottom: 0 }}>
                <label>歌手</label>
                <div>{歌单.artist ?? "（未标注）"}</div>
              </div>
              <div className="field" style={{ marginBottom: 0 }}>
                <label>曲目数 / 总时长</label>
                <div>
                  {曲目.length} 首 · {格式化时长(歌单.totalDurationSec)}
                </div>
              </div>
            </div>
          </div>

          <div className="card" style={{ marginBottom: 16 }}>
            <table className="tb" style={{ width: "100%" }}>
              <thead>
                <tr>
                  <th style={{ width: 40 }}>#</th>
                  <th>曲名（可直接编辑）</th>
                  <th style={{ width: 100 }}>起始时间</th>
                  <th style={{ width: 90 }}>时长</th>
                  <th style={{ width: 70 }}>面</th>
                  <th style={{ width: 80 }}>来源</th>
                  <th style={{ width: 130 }}>操作</th>
                </tr>
              </thead>
              <tbody>
                {曲目.map((track, i) => (
                  <tr key={track.id} data-testid="歌单行">
                    <td>{track.index}</td>
                    <td>
                      <input
                        className="input sm"
                        style={{ width: "100%" }}
                        value={track.title}
                        onChange={(event) => 改曲名(track.id, event.target.value)}
                      />
                    </td>
                    <td className="mono">{格式化分秒(track.startSec)}</td>
                    <td className="mono">{格式化分秒(track.durationSec)}</td>
                    <td>
                      <select
                        className="input sm"
                        value={track.side ?? ""}
                        onChange={(event) =>
                          改面(track.id, event.target.value as "A" | "B" | "")
                        }
                      >
                        <option value="">–</option>
                        <option value="A">A</option>
                        <option value="B">B</option>
                      </select>
                    </td>
                    <td>
                      <span className={`badge ${track.source}`}>{来源名(track.source)}</span>
                    </td>
                    <td>
                      <div className="row" style={{ gap: 4 }}>
                        <button
                          className="btn link"
                          disabled={i === 0}
                          onClick={() => 移动(i, -1)}
                          title="上移"
                        >
                          ↑
                        </button>
                        <button
                          className="btn link"
                          disabled={i === 曲目.length - 1}
                          onClick={() => 移动(i, 1)}
                          title="下移"
                        >
                          ↓
                        </button>
                        {删除确认 === track.id ? (
                          <>
                            <button className="btn link danger" onClick={() => 删除(track.id)}>
                              确认删除
                            </button>
                            <button className="btn link" onClick={() => 删除确认set(null)}>
                              取消
                            </button>
                          </>
                        ) : (
                          <button className="btn link danger" onClick={() => 删除确认set(track.id)}>
                            删除
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="row" style={{ marginTop: 12 }}>
              <span className="muted">{曲目.length} 首曲目</span>
              <span className="spacer" />
              <span className="muted">平均曲目时长 {格式化分秒(平均时长)}</span>
            </div>
          </div>

          {(校验警告.length > 0 || 歌单.warnings.length > 0) && (
            <div className="card">
              <h2>⚠️ 校验与警告</h2>
              {校验警告.map((warning, i) => (
                <div key={`v-${i}`} className="banner warn" style={{ marginBottom: 8 }}>
                  {warning}
                </div>
              ))}
              {歌单.warnings.map((warning, i) => (
                <div key={`c-${i}`} className="banner warn" style={{ marginBottom: 8 }}>
                  {warning}
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}

function 来源名(source: TrackSource): string {
  switch (source) {
    case "cue":
      return "CUE";
    case "silence":
      return "分轨";
    case "llm":
      return "AI";
    default:
      return "手动";
  }
}

function 文件名(path: string): string {
  return path.split("/").pop() ?? path;
}
