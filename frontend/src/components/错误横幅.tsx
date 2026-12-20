/**
 * 统一错误横幅（T3.1）：中文标题 + 中文详情 + 按错误码给出降级建议，
 * 不再外露裸英文错误码。详情以可展开区收纳，避免横幅过长。
 */

import type { BridgeError } from "../api/types";
import { 错误标题, 错误建议 } from "../utils/错误文案";

interface Props {
  错误: BridgeError;
  /** 前缀说明（如「静音分轨失败：」），可选 */
  前缀?: string;
  /** 是否显示「忽略」按钮；提供回调即显示 */
  可忽略?: () => void;
}

export default function 错误横幅({ 错误, 前缀, 可忽略 }: Props) {
  const 建议 = 错误建议(错误.code);
  return (
    <div className="banner error" style={{ marginBottom: 0 }}>
      <div style={{ flex: 1 }}>
        <strong>
          {前缀 ?? ""}
          {错误标题(错误.code)}
        </strong>
        {错误.message && <div>{错误.message}</div>}
        {建议 && <div style={{ marginTop: 2, opacity: 0.85 }}>{建议}</div>}
        {/* 技术信息（错误码等）收纳在展开区，不直接外露 */}
        <details style={{ marginTop: 4 }}>
          <summary style={{ cursor: "pointer", fontSize: 12, opacity: 0.7 }}>
            技术详情（{错误.code}）
          </summary>
          {错误.details !== undefined && (
            <pre style={{ marginTop: 4, fontSize: 12, whiteSpace: "pre-wrap" }}>
              {typeof 错误.details === "string"
                ? 错误.details
                : JSON.stringify(错误.details, null, 2)}
            </pre>
          )}
        </details>
      </div>
      {可忽略 && (
        <button className="btn link" style={{ marginLeft: 8 }} onClick={可忽略}>
          忽略
        </button>
      )}
    </div>
  );
}
