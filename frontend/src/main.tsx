import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import App from "./App";
import { 错误边界 } from "./components/错误边界";
import "./styles/app.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <错误边界>
      <HashRouter>
        <App />
      </HashRouter>
    </错误边界>
  </React.StrictMode>,
);
