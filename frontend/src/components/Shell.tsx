import { NavLink, Outlet, useLocation } from "react-router-dom";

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
        <Outlet />
      </div>
    </div>
  );
}
