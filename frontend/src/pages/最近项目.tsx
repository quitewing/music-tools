import { useCallback, useState } from "react";
import {
  cancelJob,
  demoJob,
  ping,
  subscribeJob,
  toBridgeError,
} from "../api/bridge";
import type { BridgeError, JobProgressPayload } from "../api/types";

/** 最近项目（T1.4 实现列表）；当前附带 T0.2 的 IPC 链路调试卡片 */
export default function 最近项目() {
  const [pong, pongset] = useState<string | null>(null);
  const [进度, 进度set] = useState<JobProgressPayload | null>(null);
  const [收尾, 收尾set] = useState<string | null>(null);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);
  const [失败演示, 失败演示set] = useState(false);
  const [当前jobId, 当前jobIdset] = useState<string | null>(null);

  const 测试连接 = useCallback(async () => {
    忙碌set(true);
    pongset(null);
    进度set(null);
    收尾set(null);
    错误set(null);
    try {
      const pongResult = await ping();
      pongset(pongResult);
      // 先订阅再发起，避免错过首条进度事件
      const 订阅 = await subscribeJob(undefined, {
        onProgress: (payload) => {
          进度set(payload);
          当前jobIdset(payload.jobId);
        },
        onDone: (payload) => {
          const result = payload.result as { stepsDone?: number } | undefined;
          收尾set(`任务完成：共 ${result?.stepsDone ?? "?"} 步（jobId=${payload.jobId}）`);
        },
        onError: (payload) => {
          错误set(payload.error);
        },
      });
      try {
        const result = await demoJob({
          steps: 4,
          failAtStep: 失败演示 ? 3 : undefined,
        });
        收尾set((previous) => previous ?? `任务完成：共 ${result.stepsDone} 步（jobId=${result.jobId}）`);
      } catch (error) {
        错误set((previous) => previous ?? toBridgeError(error));
      } finally {
        await 订阅.cancel();
      }
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
      当前jobIdset(null);
    }
  }, [失败演示]);

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>最近项目</h1>
          <div className="sub">打开历史专辑项目继续编辑，或新建一个项目（T1.4 实现）</div>
        </div>
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>
          🧪 调试：测试连接
          <span className="tag muted">T0.2 · 验证 IPC 与事件链路</span>
        </h2>
        <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
          <button className="btn primary" disabled={忙碌} onClick={() => void 测试连接()}>
            {忙碌 ? "测试中…" : "测试连接"}
          </button>
          <button
            className="btn"
            disabled={!忙碌 || !当前jobId}
            onClick={() => 当前jobId && void cancelJob(当前jobId)}
          >
            取消任务
          </button>
          <label style={{ fontSize: 13, display: "flex", gap: 6, alignItems: "center" }}>
            <input
              type="checkbox"
              checked={失败演示}
              onChange={(event) => 失败演示set(event.target.checked)}
            />
            演示错误链路
          </label>
        </div>
        {pong && (
          <div className="banner info" style={{ marginTop: 12 }}>
            ping → {pong}
            {收尾 ? `；${收尾}` : 错误 ? "" : "；任务进行中…"}
          </div>
        )}
        {错误 && (
          <div className="banner error" style={{ marginTop: 12 }}>
            [{错误.code}] {错误.message}
          </div>
        )}
        <div style={{ marginTop: 14 }} className="progress">
          <i style={{ width: `${Math.round((进度?.progress ?? 0) * 100)}%` }} />
        </div>
        <div className="muted" style={{ marginTop: 6, fontSize: 12 }}>
          {进度?.message ??
            "点击「测试连接」：调用 ping 并跑一次长任务样板，进度条随 job://progress 事件更新。"}
        </div>
      </div>

      <div className="empty">
        最近项目列表将在 T1.4 实现
        <div className="muted" style={{ marginTop: 8, fontSize: 12 }}>
          参考原型：prototype/ 目录 · 任务清单：docs/开发计划.md
        </div>
      </div>
    </div>
  );
}
