import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri 开发约定：固定端口、清空缓存、阻止 turbopack/esbuild 混淆错误信息
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "es2020",
    chunkSizeWarningLimit: 1200,
  },
});
