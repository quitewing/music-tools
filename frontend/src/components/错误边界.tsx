/**
 * 全局错误边界（T3.1）：捕获渲染期异常，避免白屏。
 * 兜底展示中文提示与「返回首页」出口；错误详情（英文堆栈）
 * 收纳在可展开区域中，便于排查但不外露。
 */

import { Component, type ErrorInfo, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";

interface Props {
  children: ReactNode;
}

interface State {
  错误: Error | null;
  详情: string | null;
}

/** 与 React 组件解耦的边界包装（用于挂载在路由外层时也可用）。 */
export class 错误边界 extends Component<Props, State> {
  state: State = { 错误: null, 详情: null };

  static getDerivedStateFromError(错误: Error): Partial<State> {
    return { 错误 };
  }

  override componentDidCatch(错误: Error, info: ErrorInfo): void {
    console.error("界面渲染异常：", 错误, info.componentStack);
    this.setState({ 详情: `${错误.message}\n${info.componentStack ?? ""}` });
  }

  private 重置 = () => {
    this.setState({ 错误: null, 详情: null });
  };

  override render(): ReactNode {
    const { 错误, 详情 } = this.state;
    if (!错误) return this.props.children;
    return (
      <div className="page" style={{ maxWidth: 560, margin: "48px auto" }}>
        <div className="card">
          <h2 style={{ marginBottom: 8 }}>界面出了点问题</h2>
          <p style={{ color: "var(--muted)", marginBottom: 16 }}>
            应用遇到意外错误，你的项目数据不受影响。可以重试或返回首页。
          </p>
          <div style={{ display: "flex", gap: 8 }}>
            <button className="btn primary" onClick={this.重置}>
              重试
            </button>
            <错误边界首页按钮 />
          </div>
          {详情 && (
            <details style={{ marginTop: 16 }}>
              <summary style={{ cursor: "pointer", color: "var(--muted)" }}>
                查看错误详情（技术信息）
              </summary>
              <pre
                style={{
                  marginTop: 8,
                  padding: 10,
                  background: "var(--bg)",
                  borderRadius: 8,
                  fontSize: 12,
                  whiteSpace: "pre-wrap",
                  wordBreak: "break-all",
                }}
              >
                {详情}
              </pre>
            </details>
          )}
        </div>
      </div>
    );
  }
}

/** 边界内部的「返回首页」按钮（需要路由上下文，单独拆出）。 */
function 错误边界首页按钮() {
  const 导航 = useNavigate();
  return (
    <button
      className="btn"
      onClick={() => {
        导航("/我的项目");
      }}
    >
      返回首页
    </button>
  );
}
