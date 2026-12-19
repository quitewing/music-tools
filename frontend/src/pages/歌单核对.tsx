import { useCallback, useEffect, useState } from "react";
import { parseCue, toBridgeError } from "../api/bridge";
import type { BridgeError, TrackListResult } from "../api/types";
import { 格式化分秒, 格式化时长 } from "../utils/时间";
import { 获取项目状态, 更新项目状态 } from "../state/项目";

/** 歌单核对页（T1.3 只读态，参考原型 03；编辑在 T1.4） */
export default function 歌单核对() {
  const [歌单, 歌单set] = useState<TrackListResult | null>(获取项目状态().歌单);
  const [cue路径] = useState<string | null>(获取项目状态().cuePath);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);

  const 解析 = useCallback(async (cue: string, audio: string | null) => {
    忙碌set(true);
    错误set(null);
    try {
      const result = await parseCue(cue, audio ?? undefined);
      歌单set(result);
      更新项目状态({ 歌单: result });
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
    }
  }, []);

  useEffect(() => {
    const 状态 = 获取项目状态();
    if (!状态.歌单 && 状态.cuePath) {
      void 解析(状态.cuePath, 状态.audioPath);
    }
  }, [解析]);

  const 导入 = 获取项目状态().导入;
  const 曲目 = 歌单?.tracks ?? [];
  const 平均时长 = 曲目.length > 0 ? 歌单!.totalDurationSec / 曲目.length : 0;

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>歌单核对 · CUE 解析结果</h1>
          <div className="sub">
            来源：{cue路径 ? 文件名(cue路径) : "未选择 CUE"}
          </div>
        </div>
        <div className="row">
          {cue路径 && (
            <button
              className="btn"
              disabled={忙碌}
              onClick={() => void 解析(cue路径, 获取项目状态().audioPath)}
            >
              ↩ 重新解析
            </button>
          )}
          <button className="btn" disabled title="T1.4 实现编辑">
            ＋ 手动添加曲目
          </button>
          <button className="btn primary" disabled title="T1.4 实现确认与跳转">
            确认歌单，去设计封面 →
          </button>
        </div>
      </div>

      {!导入 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          尚未导入素材。请先回「导入素材」页选择专辑文件夹。
        </div>
      )}

      {错误 && (
        <div className="banner error" style={{ marginBottom: 14 }}>
          [{错误.code}] {错误.message}
          <div style={{ marginTop: 6, fontSize: 12 }}>
            可尝试重新解析；若 CUE 编码异常仍失败，可在 T1.4 中手动创建歌单（分轨功能在 Phase 2）。
          </div>
        </div>
      )}

      {导入 && !歌单 && !错误 && (
        <div className="banner info" style={{ marginBottom: 14 }}>
          {cue路径 ? "正在解析 CUE…" : "未检测到 CUE 文件。静音分轨在 Phase 2 提供；当前可等待后续版本的手动创建歌单功能。"}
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
                  <th>曲名</th>
                  <th style={{ width: 100 }}>起始时间</th>
                  <th style={{ width: 90 }}>时长</th>
                  <th style={{ width: 80 }}>来源</th>
                </tr>
              </thead>
              <tbody>
                {曲目.map((track) => (
                  <tr key={track.id} data-testid="歌单行">
                    <td>{track.index}</td>
                    <td>{track.title || "（无标题）"}</td>
                    <td className="mono">{格式化分秒(track.startSec)}</td>
                    <td className="mono">{格式化分秒(track.durationSec)}</td>
                    <td>
                      <span className="badge cue">{来源名(track.source)}</span>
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

          {歌单.warnings.length > 0 && (
            <div className="card">
              <h2>⚠️ 校验与警告</h2>
              {歌单.warnings.map((warning, i) => (
                <div key={i} className="banner warn" style={{ marginBottom: 8 }}>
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

function 来源名(source: string): string {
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
