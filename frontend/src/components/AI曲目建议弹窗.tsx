/**
 * AI 曲目建议弹窗（T2.4，参考原型 03/04）。
 * 流式展示模型返回 → 解析为逐条「采纳/忽略」列表（默认全选）→ 确认后应用。
 * 硬约束：未确认内容绝不写入歌单；解析失败展示原始文本供手动复制。
 */

import { useEffect, useRef, useState } from "react";
import { llmSuggest, subscribeLlm, toBridgeError } from "../api/bridge";
import type { BridgeError } from "../api/types";
import 错误横幅 from "./错误横幅";
import {
  收集勾选项,
  清理响应转建议,
  推断响应转建议,
  type 建议条目,
} from "../utils/llm建议";

export type AI建议场景 = "track-infer" | "track-clean";

interface AI曲目建议弹窗Props {
  场景: AI建议场景;
  /** 场景数据：infer 传 {artist, album, year?, fileName, trackStartsSec}；clean 传 {titles:[{id,title}]} */
  payload: Record<string, unknown>;
  onCancel: () => void;
  /** 应用勾选项：infer 返回 序号→曲名（0 起始）；clean 返回 曲目id→新曲名 */
  onApply: (结果: Map<string, string>) => void;
}

export default function AI曲目建议弹窗({ 场景, payload, onCancel, onApply }: AI曲目建议弹窗Props) {
  const [流式文本, 流式文本set] = useState("");
  const [忙碌, 忙碌set] = useState(true);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [条目, 条目set] = useState<建议条目[] | null>(null);
  const [解析错误, 解析错误set] = useState<string | null>(null);
  const [显示发送内容, 显示发送内容set] = useState(false);
  const 已重试 = useRef(false);
  const 输出框 = useRef<HTMLTextAreaElement>(null);

  /** 将发送给模型的纯文本摘要（透明化：用户应知道模型看到了什么） */
  const 发送摘要 =
    场景 === "track-infer"
      ? [
          `歌手：${(payload.artist as string) || "（空）"}`,
          `专辑名：${(payload.album as string) || "（空）"}`,
          payload.year ? `年份：${payload.year as string}` : "年份：（空）",
          `文件名：${(payload.fileName as string) || "（空）"}`,
          `分轨时间轴：${Array.isArray(payload.trackStartsSec) ? (payload.trackStartsSec as number[]).length : 0} 个切分点（秒）`,
          `联网搜索：${payload.webSearch ? "已开启（模型可自主搜索专辑资料核实）" : "未开启"}`,
        ].join("\n")
      : `曲名文本：${Array.isArray(payload.titles) ? (payload.titles as { title: string }[]).length : 0} 条（不含音频与封面图）`;

  useEffect(() => {
    let 取消 = false;
    void (async () => {
      try {
        // 订阅本请求的流式 token（requestId 在首个 token 前未知，先全量订阅再过滤前缀）。
        const 订阅 = await subscribeLlm({
          onToken: (事件) => {
            if (取消) return;
            流式文本set((旧) => 旧 + 事件.delta);
          },
        });
        try {
          const 输出 = await llmSuggest(场景, payload);
          if (取消) return;
          流式文本set(输出);
          // 解析：失败重试一次（再发一次请求），仍失败展示原始文本。
          const 转换 = 场景 === "track-infer"
            ? 推断响应转建议(输出, 曲目数Of(payload))
            : 清理响应转建议(输出, titlesOf(payload));
          if ("条目" in 转换) {
            条目set(转换.条目);
          } else if (!已重试.current) {
            已重试.current = true;
            流式文本set("");
            const 重试输出 = await llmSuggest(场景, payload);
            if (取消) return;
            流式文本set(重试输出);
            const 重试转换 = 场景 === "track-infer"
              ? 推断响应转建议(重试输出, 曲目数Of(payload))
              : 清理响应转建议(重试输出, titlesOf(payload));
            if ("条目" in 重试转换) {
              条目set(重试转换.条目);
            } else {
              解析错误set(`${重试转换.错误}。以下为模型原始返回，可手动复制：`);
            }
          } else {
            解析错误set(`${转换.错误}。以下为模型原始返回，可手动复制：`);
          }
        } finally {
          await 订阅.cancel();
        }
      } catch (error) {
        if (!取消) 错误set(toBridgeError(error));
      } finally {
        if (!取消) 忙碌set(false);
      }
    })();
    return () => {
      取消 = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const 勾选数 = 条目?.filter((项) => 项.勾选 && 项.建议.trim() !== "").length ?? 0;

  return (
    <div className="modal-overlay show" onClick={onCancel}>
      <div className="modal" onClick={(event) => event.stopPropagation()}>
        <h3>{场景 === "track-infer" ? "✨ AI 推断曲目名" : "✨ AI 清理曲名"}</h3>
        <div className="sub">
          {场景 === "track-infer"
            ? "发送内容：专辑名、文件名、分轨时间轴（纯文本，不含音频与封面图）。推断结果仅作参考，未确认前不会写入歌单；时间轴以静音检测为准。"
            : "发送内容：曲名文本列表（不含音频与封面图）。清理结果需你逐条确认，未勾选的不会改动。"}
        </div>

        <div style={{ marginBottom: 10 }}>
          <button className="btn link" style={{ fontSize: 12 }} onClick={() => 显示发送内容set(!显示发送内容)}>
            {显示发送内容 ? "▾ 收起发送内容" : "▸ 查看将发送给模型的内容"}
          </button>
          {显示发送内容 && (
            <pre
              className="card"
              style={{
                margin: "6px 0 0",
                padding: 10,
                fontSize: 12,
                whiteSpace: "pre-wrap",
                background: "#f8f9fb",
                fontFamily: "inherit",
              }}
            >
              {发送摘要}
              {"\n（不含音频数据与封面图）"}
            </pre>
          )}
        </div>

        {错误 && (
          <div style={{ marginBottom: 10 }}>
            <错误横幅 错误={错误} 前缀="AI 曲目建议失败：" />
          </div>
        )}

        {忙碌 && !条目 && (
          <div style={{ marginBottom: 10 }}>
            <div className="muted" style={{ fontSize: 13, marginBottom: 6 }}>模型返回（流式）：</div>
            <div
              className="card"
              style={{
                maxHeight: 140,
                overflow: "auto",
                whiteSpace: "pre-wrap",
                fontSize: 13,
                background: "#f8f9fb",
              }}
            >
              {流式文本 || "正在请求模型…"}
              <span className="cursor">▌</span>
            </div>
          </div>
        )}

        {条目 && (
          <div style={{ marginBottom: 10 }}>
            <div className="muted" style={{ fontSize: 13, marginBottom: 6 }}>
              建议{场景 === "track-infer" ? "曲目名" : "清理结果"}（勾选后应用）：
            </div>
            <div style={{ maxHeight: 280, overflow: "auto" }}>
              <table className="tb" style={{ width: "100%" }}>
                <tbody>
                  {条目.map((项, i) => (
                    <tr key={项.id}>
                      <td style={{ width: 56 }}>
                        <label className="radio-line" style={{ margin: 0 }}>
                          <input
                            type="checkbox"
                            checked={项.勾选}
                            onChange={(event) =>
                              条目set(
                                条目.map((它, j) => (j === i ? { ...它, 勾选: event.target.checked } : 它)),
                              )
                            }
                          />
                          {项.勾选 ? "采纳" : "忽略"}
                        </label>
                      </td>
                      <td>
                        {场景 === "track-clean" && (
                          <span className="muted" style={{ fontSize: 12 }}>
                            {项.原文 || "（空）"} →{" "}
                          </span>
                        )}
                        {场景 === "track-infer" && (
                          <span className="muted" style={{ fontSize: 12 }}>
                            曲目 {i + 1} →{" "}
                          </span>
                        )}
                        <span style={{ fontSize: 13 }}>{项.建议 || "（模型未给出，可忽略）"}</span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {(解析错误 || (!忙碌 && !条目 && !错误)) && (
          <div style={{ marginBottom: 10 }}>
            <div className="banner warn" style={{ marginBottom: 6 }}>
              {解析错误 ?? "模型返回无法解析为建议列表。"}
            </div>
            <textarea
              ref={输出框}
              className="input"
              readOnly
              value={流式文本}
              rows={5}
              style={{ fontSize: 12, fontFamily: "monospace" }}
              onFocus={(event) => event.target.select()}
            />
          </div>
        )}

        <div className="foot">
          <button className="btn" onClick={onCancel}>
            取消
          </button>
          <button
            className="btn primary"
            disabled={!条目 || 勾选数 === 0}
            onClick={() => {
              if (!条目) return;
              onApply(收集勾选项(条目));
            }}
          >
            {场景 === "track-infer" ? "应用勾选项" : `应用勾选项（${勾选数} 条）`}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 从 infer payload 取曲目数（时间轴条目数）。 */
function 曲目数Of(payload: Record<string, unknown>): number {
  const 轴 = payload.trackStartsSec;
  return Array.isArray(轴) ? 轴.length : 0;
}

/** 从 clean payload 取原曲名列表。 */
function titlesOf(payload: Record<string, unknown>): { id: string; title: string }[] {
  const 列表 = payload.titles;
  if (!Array.isArray(列表)) return [];
  return 列表
    .map((项) => (typeof 项 === "object" && 项 !== null ? (项 as { id?: string; title?: string }) : null))
    .filter((项): 项 is { id?: string; title?: string } => 项 !== null && typeof 项.id === "string")
    .map((项) => ({ id: 项.id as string, title: typeof 项.title === "string" ? (项.title as string) : "" }));
}
