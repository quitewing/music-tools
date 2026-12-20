pub mod album;
pub mod audio;
pub mod commands;
pub mod config;
pub mod cover;
pub mod export;
pub mod importer;
pub mod llm;

use tauri::Manager;

/// 应用共享状态：长任务注册表（jobId → 取消标记），经 `tauri::State` 注入命令。
pub struct AppState {
    pub jobs: commands::JobRegistry,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // 启动时加载配置为全局状态；损坏时回退默认值并在首次 get_config 时提示
            let path = config::config_path(app.handle());
            let loaded = config::load_from(&path);
            app.manage(commands::ConfigState {
                inner: std::sync::Mutex::new(commands::ConfigInner {
                    config: loaded.config,
                    warning: loaded.warning,
                    path,
                }),
            });
            Ok(())
        })
        .manage(AppState {
            jobs: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::demo_job,
            commands::cancel_job,
            commands::get_config,
            commands::set_config,
            commands::set_api_key,
            commands::has_api_key,
            commands::delete_api_key,
            commands::pick_folder,
            commands::pick_files,
            commands::import_folder,
            commands::import_files,
            commands::parse_cue,
            commands::analyze_silence,
            commands::test_llm_connection,
            commands::llm_suggest,
            commands::apply_design_advise,
            commands::save_project,
            commands::load_project,
            commands::list_recent_projects,
            commands::delete_project,
            commands::default_cover_layout,
            commands::custom_cover_layout,
            commands::preview_cover,
            commands::check_cover_images,
            commands::build_cover_layout,
            commands::export_cover,
            commands::open_exported,
            cover::fonts::list_system_fonts
        ])
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("应用启动失败");
}
