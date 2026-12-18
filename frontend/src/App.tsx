import { Navigate, Route, Routes } from "react-router-dom";
import Shell from "./components/Shell";
import 最近项目 from "./pages/最近项目";
import 导入 from "./pages/导入";
import 歌单核对 from "./pages/歌单核对";
import 封面设计 from "./pages/封面设计";
import 导出 from "./pages/导出";
import 设置 from "./pages/设置";

export default function App() {
  return (
    <Routes>
      <Route element={<Shell />}>
        <Route index element={<Navigate to="/最近项目" replace />} />
        <Route path="/最近项目" element={<最近项目 />} />
        <Route path="/导入" element={<导入 />} />
        <Route path="/歌单核对" element={<歌单核对 />} />
        <Route path="/封面设计" element={<封面设计 />} />
        <Route path="/导出" element={<导出 />} />
        <Route path="/设置" element={<设置 />} />
      </Route>
    </Routes>
  );
}
