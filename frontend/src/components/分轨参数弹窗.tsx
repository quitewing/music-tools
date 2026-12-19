/**
 * 分轨参数弹窗（T2.2，参考原型 04 的「⚙ 分轨参数」）。
 * 调整阈值/最短静音/最短曲目后「应用并重新分轨」。
 */

import { useState } from "react";
import type { SilenceParams } from "../api/types";
import { 校验分轨参数, 参数合法, 默认分轨参数 } from "../utils/分轨";

interface 分轨参数弹窗Props {
  /** 当前参数（打开时的初始值） */
  初始参数: SilenceParams;
   onCancel: () => void;
  /** 应用：返回新参数（调用方负责重新分轨） */
  onApply: (参数: SilenceParams) => void;
}

export default function 分轨参数弹窗({ 初始参数, onCancel, onApply }: 分轨参数弹窗Props) {
  const [参数, 参数set] = useState<SilenceParams>({ ...初始参数 });
  const 校验 = 校验分轨参数(参数);
  const 合法 = 参数合法(校验);

  const 改 = (键: keyof SilenceParams, 值: string) => {
    参数set({ ...参数, [键]: 值 === "" ? Number.NaN : Number(值) });
  };

  return (
    <div className="modal-overlay show" onClick={onCancel}>
      <div className="modal" onClick={(event) => event.stopPropagation()} style={{ width: 460 }}>
        <h3>⚙ 分轨参数</h3>
        <p className="muted" style={{ fontSize: 13 }}>
          调整后将重新执行静音检测（459MB 整轨约需 1–2 分钟）。
        </p>

        <div className="field">
          <label>静音阈值（dBFS）</label>
          <input
            className="input"
            type="number"
            step={1}
            value={Number.isFinite(参数.thresholdDb) ? 参数.thresholdDb : ""}
            onChange={(event) => 改("thresholdDb", event.target.value)}
          />
          <div className="muted" style={{ fontSize: 12 }}>
            默认 −40；调高（如 −30）更灵敏，可能切出更多段落
          </div>
          {校验.thresholdDb && <div className="banner error" style={{ fontSize: 12, marginTop: 4, padding: "4px 8px" }}>{校验.thresholdDb}</div>}
        </div>

        <div className="field">
          <label>最短静音时长（秒）</label>
          <input
            className="input"
            type="number"
            step={0.5}
            value={Number.isFinite(参数.minSilenceSec) ? 参数.minSilenceSec : ""}
            onChange={(event) => 改("minSilenceSec", event.target.value)}
          />
          <div className="muted" style={{ fontSize: 12 }}>
            静音持续超过该值才作为切分点，默认 {默认分轨参数.minSilenceSec} 秒
          </div>
          {校验.minSilenceSec && <div className="banner error" style={{ fontSize: 12, marginTop: 4, padding: "4px 8px" }}>{校验.minSilenceSec}</div>}
        </div>

        <div className="field">
          <label>最短曲目时长（秒）</label>
          <input
            className="input"
            type="number"
            step={1}
            value={Number.isFinite(参数.minTrackSec) ? 参数.minTrackSec : ""}
            onChange={(event) => 改("minTrackSec", event.target.value)}
          />
          <div className="muted" style={{ fontSize: 12 }}>
            过滤过短的误切分段，默认 {默认分轨参数.minTrackSec} 秒
          </div>
          {校验.minTrackSec && <div className="banner error" style={{ fontSize: 12, marginTop: 4, padding: "4px 8px" }}>{校验.minTrackSec}</div>}
        </div>

        <div className="foot">
          <button className="btn" onClick={onCancel}>
            取消
          </button>
          <button className="btn primary" disabled={!合法} onClick={() => onApply(参数)}>
            应用并重新分轨
          </button>
        </div>
      </div>
    </div>
  );
}
