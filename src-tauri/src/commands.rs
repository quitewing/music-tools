//! Tauri command 注册与入口（架构文档 §5）。
//!
//! T0.1 仅提供示例命令 `ping`，用于验证前后端 IPC 链路；
//! 业务命令按开发计划由 T1.x 起陆续注册于此。

/// 示例命令：验证前端到后端的 command 通道连通性。
#[tauri::command]
pub fn ping() -> &'static str {
    "pong"
}
