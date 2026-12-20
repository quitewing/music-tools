/**
 * AI 设计建议弹窗（T2.5，参考原型 05「AI 设计建议（逐条选择）」）。
 * 流式展示模型返回 → 解析为逐条「采纳/忽略」列表（A/B 面拆分、书脊文案）
 * → 确认后交给调用方应用（后端 apply_design_advise）。
 * 硬约束：未确认内容绝不写入布局/歌单；解析失败展示原始文本供手动复制。
 */

import { useEffect, useRef, useState } from "react";
import { llmSuggest, subscribeLlm, toBridgeError } from "../api/bridge";
import type { BridgeError, TrackListResult } from "../api/types";
import 错误横幅 from "./错误横幅";
import {
  设计响应转条目,
  type 设计建议条目,
} from "../utils/llm建议";

interface AI设计建议弹窗Props {
  /** 当前歌单（拆分建议的对比基准 + 发送内容） */
  trackList: TrackListResult;
  /** 当前书脊文案（用于判断书脊建议是否有变化） */
  当前书脊文案: string;
  /** 布局模板描述（发送给模型的规格说明） */
  规格: string;
  onCancel: () => void;
  /** 应用勾选项：返回勾选的 id 集合 + 模型原始响应（后端解析落地） */
  onApply: (勾选: { sides: boolean; spine: boolean }, 响应: string) => void;
}

export default function AI设计建议弹窗({
  trackList,
  当前书脊文案,
  规格,
  onCancel,
  onApply,
}: AI设计建议弹窗Props) {
  const [流式文本, 流式文本set] = useState("");
  const [忙碌, 忙碌set] = useState(true);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [条目, 条目set] = useState<设计建议条目[] | null>(null);
  const [解析错误, 解析错误set] = useState<string | null>(null);
  const [显示发送内容, 显示发送内容set] = useState(false);
  const 已重试 = useRef(false);
  const 输出框 = useRef<HTMLTextAreaElement>(null);

  const 曲目 = trackList.tracks;
  const payload: Record<string, unknown> = {
    tracks: 曲目.map((t) => ({
      index: t.index,
      title: t.title,
      durationSec: t.durationSec,
      side: t.side ?? null,
    })),
    artist: trackList.artist ?? "",
    album: trackList.albumTitle ?? "",
    currentSpineText: 当前书脊文案,
    template: 规格,
  };

  const 发送摘要 = [
    `歌手：${trackList.artist || "（空）"}`,
    `专辑名：${trackList.albumTitle || "（空）"}`,
    `曲目列表：${曲目.length} 首（序号/曲名/时长/当前 A/B 面归属）`,
    `当前书脊文案：${当前书脊文案 || "（空）"}`,
    `规格：${规格}`,
    `总时长：${Math.round(trackList.totalDurationSec)} 秒`,
  ].join("\n");

  useEffect(() => {
    let 取消 = false;
    void (async () => {
      try {
        const 订阅 = await subscribeLlm({
          onToken: (事件) => {
            if (取消) return;
            流式文本set((旧) => 旧 + 事件.delta);
          },
        });
        try {
          const 输出 = await llmSuggest("cover-advise", payload);
          if (取消) return;
          流式文本set(输出);
          let 转换 = 设计响应转条目(输出, { 曲目, 当前书脊文案 });
          if (!("条目" in 转换) && !已重试.current) {
            已重试.current = true;
            流式文本set("");
            const 重试输出 = await llmSuggest("cover-advise", payload);
            if (取消) return;
            流式文本set(重试输出);
            转换 = 设计响应转条目(重试输出, { 曲目, 当前书脊文案 });
          }
          if ("条目" in 转换) {
            条目set(转换.条目);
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

  const 勾选数 = 条目?.filter((项) => 项.勾选 && 项.有变化).length ?? 0;

  return (
    <div className="modal-overlay show" onClick={onCancel}>
      <div className="modal" onClick={(event) => event.stopPropagation()}>
        <h3>✨ AI 设计建议（逐条选择）</h3>
        <div className="sub">
          发送内容：曲目清单（序号/曲名/时长/当前归属）与专辑文字信息，不含音频与封面图本体。
          建议需逐条确认，未勾选的不会改动布局与歌单。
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
            <错误横幅 错误={错误} 前缀="AI 设计建议失败：" />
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
              共 {条目.length} 条建议，已默认勾选 {条目.filter((项) => 项.勾选).length} 条：
            </div>
            <ul className="diff-list" style={{ listStyle: "none", padding: 0, margin: 0 }}>
              {条目.map((项, i) => (
                <li key={项.id} className="row" style={{ gap: 8, alignItems: "flex-start", padding: "6px 0" }}>
                  <input
                    type="checkbox"
                    checked={项.勾选}
                    onChange={(event) =>
                      条目set(
                        条目.map((它, j) => (j === i ? { ...它, 勾选: event.target.checked } : 它)),
                      )
                    }
                    style={{ marginTop: 3 }}
                  />
                  <span style={{ fontSize: 13 }}>
                    <strong>{项.标题}</strong>：{项.说明}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}

        {(解析错误 || (!忙碌 && !条目 && !错误)) && (
          <div style={{ marginBottom: 10 }}>
            <div className="banner warn" style={{ marginBottom: 6 }}>
              {解析错误 ?? "模型返回无法解析为设计建议。"}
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
              onApply(
                {
                  sides: 条目.some((项) => 项.id === "sides" && 项.勾选),
                  spine: 条目.some((项) => 项.id === "spine" && 项.勾选),
                },
                流式文本,
              );
            }}
          >
            应用勾选的 {勾选数} 条
          </button>
        </div>
      </div>
    </div>
  );
}
