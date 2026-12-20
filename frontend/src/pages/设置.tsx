import { useCallback, useEffect, useState } from "react";
import {
  deleteApiKey,
  getConfig,
  hasApiKey,
  setApiKey,
  setConfig,
  toBridgeError,
  testLlmConnection,
} from "../api/bridge";
import type { AppConfig, BridgeError, LlmConnectionTest } from "../api/types";
import 错误横幅 from "../components/错误横幅";

const 默认配置 = (): AppConfig => ({
  llm: { enabled: false, baseUrl: "", model: "", temperature: 0.3 },
  defaults: { exportDpi: 300, jpgQuality: 92 },
});

/** 设置页（T0.3，参考原型 07）：大模型服务、默认导出参数、密钥与隐私说明 */
export default function 设置() {
  const [配置, 配置set] = useState<AppConfig>(默认配置());
  const [密钥已设置, 密钥已设置set] = useState(false);
  const [密钥输入, 密钥输入set] = useState("");
  const [警告, 警告set] = useState<string | null>(null);
  const [提示, 提示set] = useState<string | null>(null);
  const [错误, 错误set] = useState<BridgeError | null>(null);
  const [忙碌, 忙碌set] = useState(false);
  const [测试结果, 测试结果set] = useState<LlmConnectionTest | null>(null);
  const [测试中, 测试中set] = useState(false);

  const 加载 = useCallback(async () => {
    try {
      const view = await getConfig();
      配置set(view.config);
      警告set(view.warning ?? null);
      密钥已设置set(await hasApiKey());
    } catch (error) {
      错误set(toBridgeError(error));
    }
  }, []);

  useEffect(() => {
    void 加载();
  }, [加载]);

  const 保存 = useCallback(async () => {
    忙碌set(true);
    错误set(null);
    提示set(null);
    try {
      const saved = await setConfig(配置);
      配置set(saved);
      提示set("设置已保存");
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
    }
  }, [配置]);

  const 保存密钥 = useCallback(async () => {
    if (!密钥输入) return;
    忙碌set(true);
    错误set(null);
    try {
      await setApiKey(密钥输入);
      密钥输入set("");
      密钥已设置set(true);
      提示set("密钥已保存到系统钥匙串");
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
    }
  }, [密钥输入]);

  const 清除密钥 = useCallback(async () => {
    忙碌set(true);
    错误set(null);
    try {
      await deleteApiKey();
      密钥已设置set(false);
      提示set("密钥已清除");
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      忙碌set(false);
    }
  }, []);

  /** 测试连接：先保存当前配置（后端按已保存配置发请求），再发最小请求 */
  const 测试连接 = useCallback(async () => {
    测试中set(true);
    错误set(null);
    测试结果set(null);
    try {
      const saved = await setConfig(配置);
      配置set(saved);
      const 结果 = await testLlmConnection();
      测试结果set(结果);
    } catch (error) {
      错误set(toBridgeError(error));
    } finally {
      测试中set(false);
    }
  }, [配置]);

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>设置</h1>
          <div className="sub">大模型服务、默认导出参数与隐私说明</div>
        </div>
      </div>

      {警告 && (
        <div className="banner warn" style={{ marginBottom: 14 }}>
          {警告}
        </div>
      )}
      {提示 && (
        <div className="banner info" style={{ marginBottom: 14 }}>
          {提示}
        </div>
      )}
      {错误 && (
        <div style={{ marginBottom: 14 }}>
          <错误横幅 错误={错误} 可忽略={() => 错误set(null)} />
        </div>
      )}

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>
          🤖 大模型服务（可选）
          <span className="tag muted">
            使用 OpenAI 兼容接口。未配置时核心功能不受影响，仅 AI 辅助按钮不可用。
          </span>
        </h2>
        <div className="field">
          <label className="radio-line">
            <input
              type="checkbox"
              checked={配置.llm.enabled}
              onChange={(event) =>
                配置set({ ...配置, llm: { ...配置.llm, enabled: event.target.checked } })
              }
            />
            启用大模型辅助
          </label>
          <div className="hint">关闭时全部 AI 辅助按钮置灰（FR5 降级）。</div>
        </div>
        <div className="field">
          <label>服务地址（Base URL）</label>
          <input
            className="input"
            value={配置.llm.baseUrl}
            placeholder="https://api.openai.com/v1"
            onChange={(event) =>
              配置set({ ...配置, llm: { ...配置.llm, baseUrl: event.target.value } })
            }
          />
          <div className="hint">需兼容 OpenAI Chat Completions 格式；本地服务如 http://127.0.0.1:11434/v1 亦可</div>
        </div>
        <div className="field">
          <label>模型名称</label>
          <input
            className="input"
            value={配置.llm.model}
            placeholder="gpt-4o-mini"
            onChange={(event) =>
              配置set({ ...配置, llm: { ...配置.llm, model: event.target.value } })
            }
          />
        </div>
        <div className="field">
          <label>API 密钥</label>
          <div className="row wrap">
            <input
              className="input"
              style={{ maxWidth: 320 }}
              type="password"
              value={密钥输入}
              placeholder={密钥已设置 ? "已设置（输入新密钥可覆盖）" : "sk-..."}
              onChange={(event) => 密钥输入set(event.target.value)}
            />
            <button className="btn sm" disabled={忙碌 || !密钥输入} onClick={() => void 保存密钥()}>
              {密钥已设置 ? "更换…" : "保存"}
            </button>
            <button className="btn sm" disabled={忙碌 || !密钥已设置} onClick={() => void 清除密钥()}>
              清除
            </button>
            {密钥已设置 ? (
              <span className="badge ok">已设置</span>
            ) : (
              <span className="badge manual">未设置</span>
            )}
          </div>
          <div className="hint">密钥保存在系统钥匙串中，界面永不回显明文。</div>
        </div>
        <div className="field">
          <label>温度（temperature）</label>
          <input
            className="input"
            style={{ maxWidth: 120 }}
            type="number"
            min={0}
            max={2}
            step={0.1}
            value={配置.llm.temperature}
            onChange={(event) =>
              配置set({
                ...配置,
                llm: { ...配置.llm, temperature: Number(event.target.value) },
              })
            }
          />
          <div className="row" style={{ marginTop: 10, gap: 10 }}>
            <button
              className="btn"
              disabled={测试中 || 忙碌 || !配置.llm.enabled}
              onClick={() => void 测试连接()}
            >
              {测试中 ? "测试中…" : "测试连接"}
            </button>
            {!配置.llm.enabled && (
              <span className="muted" style={{ fontSize: 12 }}>
                请先勾选「启用大模型辅助」
              </span>
            )}
          </div>
          {测试结果 && (
            <div
              className={`banner ${测试结果.ok ? "info" : "error"}`}
              style={{ marginTop: 10 }}
            >
              {测试结果.ok
                ? `连接成功：延迟 ${测试结果.latencyMs}ms${测试结果.modelInfo ? `，模型回复「${测试结果.modelInfo}」` : ""}`
                : `连接失败：${测试结果.error ?? "未知错误"}（延迟 ${测试结果.latencyMs}ms）`}
            </div>
          )}
        </div>
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>📦 默认导出参数</h2>
        <div className="field">
          <label>默认分辨率</label>
          <div className="radio-line">
            {[150, 300, 600].map((dpi) => (
              <label key={dpi}>
                <input
                  type="radio"
                  name="exportDpi"
                  checked={配置.defaults.exportDpi === dpi}
                  onChange={() =>
                    配置set({ ...配置, defaults: { ...配置.defaults, exportDpi: dpi } })
                  }
                />
                {dpi} DPI
              </label>
            ))}
          </div>
        </div>
        <div className="field">
          <label>JPG 质量</label>
          <input
            className="input"
            style={{ maxWidth: 120 }}
            type="number"
            min={1}
            max={100}
            value={配置.defaults.jpgQuality}
            onChange={(event) =>
              配置set({
                ...配置,
                defaults: { ...配置.defaults, jpgQuality: Number(event.target.value) },
              })
            }
          />
        </div>
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>🔒 隐私与数据</h2>
        <ul style={{ fontSize: 13, lineHeight: 2, paddingLeft: 18 }}>
          <li>音频与封面图片仅在本地处理，不会上传。</li>
          <li>使用 AI 辅助时仅发送必要文本：文件名、歌手/专辑名、曲名列表、图片尺寸描述。</li>
          <li>项目数据保存在应用数据目录（projects/），删除项目即删除副本，不影响原始素材。</li>
        </ul>
      </div>

      <div className="row end">
        <button className="btn primary" disabled={忙碌} onClick={() => void 保存()}>
          保存设置
        </button>
      </div>
    </div>
  );
}
