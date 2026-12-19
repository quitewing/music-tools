pub mod album;
pub mod audio;
pub mod commands;
pub mod config;
pub mod cover;
pub mod export;
pub mod importer;
pub mod llm;

/// 应用共享状态：长任务注册表（jobId → 取消标记），经 `tauri::State` 注入命令。
pub struct AppState {
    pub jobs: commands::JobRegistry,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            jobs: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::demo_job,
            commands::cancel_job
        ])
        .run(tauri::generate_context!())
        .expect("应用启动失败");
}
