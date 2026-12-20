import { NavLink, Outlet, useLocation } from "react-router-dom";

import { 使用项目 } from "../state/项目";
import 错误横幅 from "./错误横幅";

const 四步流程 = ["导入素材", "歌单核对", "封面设计", "导出打印"] as const;

/** 侧边栏 + 四步顶栏的应用壳（T0.1 导航壳） */
export default function Shell() {
  const { pathname } = useLocation();
  const 当前步骤 = 四步流程.findIndex((名称) => pathname.endsWith(`/${名称}`));

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          磁带专辑助手
          <small>把专辑做成可收藏的磁带</small>
        </div>
        <nav className="nav">
          <NavLink to="/我的项目">🏠 我的项目</NavLink>
          <NavLink to="/导入">📁 导入素材</NavLink>
          <NavLink to="/设置">⚙️ 设置</NavLink>
        </nav>
        <div className="foot">v0.1 开发版 · 本地运行</div>
      </aside>

      <div className="main">
        {当前步骤 >= 0 && (
          <div className="topbar">
            <div className="steps">
              {四步流程.map((名称, i) => (
                <div
                  key={名称}
                  className={`step${i === 当前步骤 ? " active" : i < 当前步骤 ? " done" : ""}`}
                >
                  <span className="no">{i + 1}</span>
                  {名称}
                </div>
              ))}
            </div>
          </div>
        )}
        <全局错误提示 />
        <Outlet />
      </div>
    </div>
  );
}

/** 全局错误提示：展示 store 中的错误（如打开项目失败）与警告（如 .bak 恢复）。 */
function 全局错误提示() {
  const { 错误, 警告, 清除错误 } = 使用项目();
  if (!错误 && !警告) return null;
  return (
    <div style={{ marginBottom: 14 }}>
      {错误 && <错误横幅 错误={错误} 可忽略={清除错误} />}
      {警告 && (
        <div className="banner warn" style={{ marginBottom: 0 }}>
          <div style={{ flex: 1 }}>⚠ {警告}</div>
          <button className="btn link" onClick={清除错误}>
            知道了
          </button>
        </div>
      )}
    </div>
  );
}
