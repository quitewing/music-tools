//! Tauri command 注册与入口（架构文档 §5）。
//!
//! T0.2 在 `ping` 基础上提供样板链路：
//! - `demo_job`：长任务样板，逐步 emit `job://progress`，结束时 `job://done` / `job://error`；
//! - `cancel_job`：按 jobId 协作取消（T1.x 的静音检测/导出将复用此机制）；
//! - 返回 `Err` 的 command 经 `to_bridge_error` 统一序列化为结构化错误（含错误码）。
//! 业务命令按开发计划由 T1.x 起陆续注册于此。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tauri::Emitter;

use crate::album::model::{
    BridgeError, DemoJobRequest, DemoJobResult, JobDonePayload, JobErrorPayload,
    JobErrorCode, JobProgressPayload,
};
use crate::config;

/* ---------- 导入（T1.1，FR1） ---------- */

/* ---------- CUE 解析（T1.2，FR2-1） ---------- */

/* ---------- 项目持久化（T1.4，FR2-4） ---------- */

/* ---------- 封面预览（T1.5，FR3-2/3-3） ---------- */

/// 生成默认 J 卡布局（标准规格：正 122×122 + 脊 12 + 背 122×122 + 出血 3mm）。
#[tauri::command]
pub fn default_cover_layout() -> crate::album::model::CoverLayout {
    crate::cover::templates::default_jcard_layout()
}

/// 按自定义尺寸生成布局（用户确认：默认规格可改自定义）。
#[tauri::command]
pub fn custom_cover_layout(
    layout: crate::album::model::CoverLayout,
    front_width_mm: f64,
    back_width_mm: f64,
    spine_width_mm: f64,
    height_mm: f64,
    bleed_mm: Option<f64>,
) -> crate::album::model::CoverLayout {
    // 在当前布局上调整尺寸（保留封面图/标题/曲目等全部内容，按比例缩放），
    // 而不是用默认占位元素重建——内容应随尺寸自动适应。
    crate::cover::layout::resize_layout(
        &layout,
        front_width_mm,
        back_width_mm,
        spine_width_mm,
        height_mm,
        bleed_mm.unwrap_or(3.0),
    )
}

/// 布局 → SVG 字符串（前端内联渲染，所见即所得）。
#[tauri::command]
pub fn preview_cover(layout: crate::album::model::CoverLayout) -> Result<String, BridgeError> {
    Ok(crate::cover::svg::layout_to_svg(&layout))
}

/// 封面源图分辨率检查（T3.2）：返回低分辨率警告列表（不阻断）。
#[tauri::command]
pub fn check_cover_images(
    layout: crate::album::model::CoverLayout,
    dpi: u32,
) -> Vec<String> {
    crate::cover::quality::校验布局图片(&layout, dpi)
}

/// build_cover_layout 的返回包装。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCoverLayoutResult {
    pub layout: crate::album::model::CoverLayout,
    pub track_list: crate::album::model::TrackListResult,
}

/// 由歌单（+ 可选封面图路径）生成初始封面布局，并写回 A/B 面拆分。
#[tauri::command]
pub fn build_cover_layout(
    track_list: crate::album::model::TrackListResult,
    cover_path: Option<String>,
) -> Result<BuildCoverLayoutResult, BridgeError> {
    let (layout, updated) = crate::cover::layout::layout_from_track_list(
        &track_list,
        cover_path.as_deref().map(std::path::Path::new),
    );
    Ok(BuildCoverLayoutResult {
        layout,
        track_list: updated,
    })
}

/// 保存项目（原子写 + .bak 轮转 + 更新最近项目索引）。
#[tauri::command]
pub async fn save_project(
    app: tauri::AppHandle,
    album: crate::album::persist::AlbumState,
) -> Result<(), BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut state = album;
        crate::album::persist::save_project(&dir, &mut state)?;
        crate::album::persist::touch_recent(&dir, &state)
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

/// 读取项目（主文件损坏时回退 .bak 并附警告）。
#[tauri::command]
pub async fn load_project(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<crate::album::persist::LoadedProject, BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (state, warning) = crate::album::persist::load_project(&dir, &project_id)?;
        Ok::<_, String>(crate::album::persist::LoadedProject { state, warning })
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

/// 最近项目列表（最多 10 条，按更新时间降序）。
#[tauri::command]
pub async fn list_recent_projects(
    app: tauri::AppHandle,
) -> Result<Vec<crate::album::persist::RecentEntry>, BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        Ok::<_, String>(crate::album::persist::read_recent(&dir))
    })
        .await
        .map_err(|e| to_bridge_error(e))?
        .map_err(to_bridge_error)
}

/// 删除项目（用户在前端二次确认后调用）：删除项目目录（含素材副本）
/// 并清理 recent.json / index.json 索引。返回是否实际删除了目录。
#[tauri::command]
pub async fn delete_project(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<bool, BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::album::persist::delete_project(&dir, &project_id)
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

/// 解析 CUE 文件为歌单（末曲时长按音频总时长推算）。
/// `audioPath` 缺省时末曲时长记 0 并附警告。
#[tauri::command]
pub async fn parse_cue(
    cue_path: String,
    audio_path: Option<String>,
) -> Result<crate::album::model::TrackListResult, BridgeError> {
    tauri::async_runtime::spawn_blocking(move || {
        let audio = audio_path.as_deref().map(std::path::Path::new);
        crate::audio::cue::parse_cue_file(std::path::Path::new(&cue_path), audio)
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

fn file_path_to_string(path: tauri_plugin_dialog::FilePath) -> Option<String> {
    match path {
        tauri_plugin_dialog::FilePath::Path(pb) => Some(pb.to_string_lossy().to_string()),
        tauri_plugin_dialog::FilePath::Url(_) => None, // 桌面端不涉及
    }
}

/// 选择专辑文件夹（前端对话框；取消返回 null）。
#[tauri::command]
pub async fn pick_folder(app: tauri::AppHandle) -> Result<Option<String>, BridgeError> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择专辑文件夹")
        .pick_folder(move |path| {
            let _ = tx.send(path.and_then(file_path_to_string));
        });
    rx.await.map_err(|e| to_bridge_error(e))
}

/// 多选音频/图片/CUE 文件（取消返回 null）。
#[tauri::command]
pub async fn pick_files(app: tauri::AppHandle) -> Result<Option<Vec<String>>, BridgeError> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择音频/封面/CUE 文件")
        .add_filter(
            "音频与素材",
            &[
                "wav", "mp3", "flac", "m4a", "ogg", "aac", "cue", "jpg", "jpeg", "png", "webp",
            ],
        )
        .pick_files(move |paths| {
            let _ = tx.send(paths.map(|list| list.into_iter().filter_map(file_path_to_string).collect()));
        });
    rx.await.map_err(|e| to_bridge_error(e))
}

fn projects_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, BridgeError> {
    use tauri::Manager;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| {
            BridgeError::new(
                JobErrorCode::Io.to_string(),
                format!("无法定位应用数据目录：{e}"),
            )
        })?
        .join("projects");
    Ok(dir)
}

/// 导入文件夹：扫描归类 + 探测 + 建项目目录（重复导入复用项目 id）。
#[tauri::command]
pub async fn import_folder(
    app: tauri::AppHandle,
    path: String,
) -> Result<crate::album::model::ImportResult, BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::importer::import_folder(std::path::Path::new(&path), &dir)
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

/// 导入多选文件。
#[tauri::command]
pub async fn import_files(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<crate::album::model::ImportResult, BridgeError> {
    let dir = projects_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let buffers: Vec<std::path::PathBuf> = paths.iter().map(std::path::PathBuf::from).collect();
        crate::importer::import_files(&buffers, &dir)
    })
    .await
    .map_err(|e| to_bridge_error(e))?
    .map_err(to_bridge_error)
}

/// 配置读取结果：配置 + 一次性警告（如"配置损坏已回退默认值"）。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    pub config: crate::album::model::AppConfig,
    pub warning: Option<String>,
}

/// 应用配置全局状态：启动时加载一次；set_config 时同步落盘。
pub struct ConfigState {
    pub inner: Mutex<ConfigInner>,
}

pub struct ConfigInner {
    pub config: crate::album::model::AppConfig,
    pub warning: Option<String>,
    pub path: std::path::PathBuf,
}

/// 读取配置与警告（纯函数实现，命令与测试共用）；警告取出即清空（只提示一次）。
pub fn read_config(state: &Mutex<ConfigInner>) -> ConfigView {
    let mut inner = state.lock().expect("配置锁中毒");
    ConfigView {
        config: inner.config.clone(),
        warning: inner.warning.take(),
    }
}

/// 保存配置（纯函数实现，命令与测试共用）：原子写盘 + 更新全局状态。
pub fn write_config(
    state: &Mutex<ConfigInner>,
    next: crate::album::model::AppConfig,
) -> Result<crate::album::model::AppConfig, BridgeError> {
    let path = {
        let inner = state.lock().expect("配置锁中毒");
        inner.path.clone()
    };
    config::write_atomic(&path, &next).map_err(to_bridge_error)?;
    let mut inner = state.lock().expect("配置锁中毒");
    inner.config = next.clone();
    inner.warning = None;
    Ok(next)
}

/// 读取应用配置（配置损坏时返回默认值 + 一次性中文警告）。
#[tauri::command]
pub fn get_config(state: tauri::State<'_, ConfigState>) -> ConfigView {
    read_config(&state.inner)
}

/// 保存应用配置（原子写入 config.json + 更新全局状态）。
#[tauri::command]
pub fn set_config(
    state: tauri::State<'_, ConfigState>,
    next: crate::album::model::AppConfig,
) -> Result<crate::album::model::AppConfig, BridgeError> {
    write_config(&state.inner, next)
}

/// 保存 API 密钥到系统钥匙串（入参仅在此命令生命周期内存在，绝不落盘/入日志/回显）。
#[tauri::command]
pub fn set_api_key(key: String) -> Result<(), BridgeError> {
    config::secrets::set_api_key(&key).map_err(to_bridge_error)
}

/// 密钥是否已设置（只返回是否存在）。
#[tauri::command]
pub fn has_api_key() -> Result<bool, BridgeError> {
    config::secrets::has_api_key().map_err(to_bridge_error)
}

/// 清除密钥。
#[tauri::command]
pub fn delete_api_key() -> Result<(), BridgeError> {
    config::secrets::delete_api_key().map_err(to_bridge_error)
}

/// 示例命令：验证前端到后端的 command 通道连通性。
#[tauri::command]
pub fn ping() -> &'static str {
    "pong"
}

/// 在系统文件管理器中打开导出文件（T3.2 导出结果卡「打开文件夹」）。
/// 用系统默认应用打开文件本身（macOS Finder 会选中并展示所在目录上下文）。
#[tauri::command]
pub fn open_exported(path: String) -> Result<(), BridgeError> {
    if path.trim().is_empty() {
        return Err(BridgeError::new(
            JobErrorCode::Io.to_string(),
            "文件路径为空，无法打开",
        ));
    }
    if !std::path::Path::new(&path).exists() {
        return Err(BridgeError::new(
            JobErrorCode::Io.to_string(),
            format!("文件不存在或已被移动：{path}"),
        ));
    }
    open::that(&path).map_err(|e| {
        BridgeError::new(
            JobErrorCode::Io.to_string(),
            format!("无法打开文件：{e}"),
        )
    })
}

/// 运行中的任务表：jobId → 取消标记。`cancel_job` 置位，任务循环内轮询。
pub struct JobRegistry {
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Default for JobRegistry {
    fn default() -> Self {
        Self {
            jobs: Mutex::new(HashMap::new()),
        }
    }
}

impl JobRegistry {
    fn register(&self, job_id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.jobs
            .lock()
            .expect("任务表锁中毒")
            .insert(job_id.to_string(), flag.clone());
        flag
    }

    fn unregister(&self, job_id: &str) {
        self.jobs.lock().expect("任务表锁中毒").remove(job_id);
    }

    fn cancel(&self, job_id: &str) -> bool {
        match self.jobs.lock().expect("任务表锁中毒").get(job_id) {
            Some(flag) => {
                flag.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }
}

/// 把任意错误统一转为结构化 BridgeError（T0.2 约定：命令出错必带错误码）。
pub fn to_bridge_error<E: std::fmt::Display>(error: E) -> BridgeError {
    BridgeError::new(JobErrorCode::Unknown.to_string(), error.to_string())
}

fn emit_progress(app: &tauri::AppHandle, job_id: &str, progress: f64, message: &str) {
    let _ = app.emit(
        "job://progress",
        JobProgressPayload {
            job_id: job_id.to_string(),
            kind: "demo".to_string(),
            progress,
            message: Some(message.to_string()),
        },
    );
}

/// 长任务样板：按 steps 分步推进，每步 emit 一次进度事件，
/// 全部完成 emit `job://done`；`failAtStep` 或取消时 emit `job://error`。
#[tauri::command]
pub async fn demo_job(
    app: tauri::AppHandle,
    registry: tauri::State<'_, JobRegistry>,
    request: DemoJobRequest,
) -> Result<DemoJobResult, BridgeError> {
    let steps = request.steps.clamp(1, 20);
    let job_id = format!("demo-{}", uuid_like());
    let cancelled = registry.register(&job_id);
    let outcome = run_demo_steps(&app, &job_id, steps, request.fail_at_step, &cancelled).await;
    registry.unregister(&job_id);
    match outcome {
        Ok(steps_done) => {
            let result = DemoJobResult {
                job_id: job_id.clone(),
                steps_done,
            };
            let _ = app.emit(
                "job://done",
                JobDonePayload {
                    job_id,
                    result: serde_json::to_value(&result).expect("序列化"),
                },
            );
            Ok(result)
        }
        Err(error) => {
            let _ = app.emit(
                "job://error",
                JobErrorPayload {
                    job_id,
                    error: error.clone(),
                },
            );
            Err(error)
        }
    }
}

async fn run_demo_steps(
    app: &tauri::AppHandle,
    job_id: &str,
    steps: u32,
    fail_at_step: Option<u32>,
    cancelled: &AtomicBool,
) -> Result<u32, BridgeError> {
    for step in 1..=steps {
        if cancelled.load(Ordering::SeqCst) {
            return Err(BridgeError::new(
                JobErrorCode::Cancelled.to_string(),
                "任务已取消",
            ));
        }
        if let Some(fail) = fail_at_step {
            if step >= fail {
                return Err(BridgeError::new(
                    JobErrorCode::Unknown.to_string(),
                    "样板任务在第 ".to_string() + &step.to_string() + " 步失败（演示错误链路）",
                ));
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        emit_progress(
            app,
            job_id,
            step as f64 / steps as f64,
            &format!("样板任务进行中（{step}/{steps}）"),
        );
    }
    Ok(steps)
}

/// 取消长任务（架构文档 §5.1 `cancel_job`）。返回是否命中运行中的任务。
#[tauri::command]
pub fn cancel_job(registry: tauri::State<'_, JobRegistry>, job_id: String) -> bool {
    registry.cancel(&job_id)
}

/// 生成简单唯一 id（T0.2 样板用途，无需引入 uuid crate）。
fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{nanos:x}-{seq:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{AppConfig, DefaultsConfig, LlmConfig};

    fn temp_config_state(name: &str) -> (std::sync::Mutex<ConfigInner>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "tape-cmd-test-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let state = std::sync::Mutex::new(ConfigInner {
            config: AppConfig::default(),
            warning: None,
            path: path.clone(),
        });
        (state, path)
    }

    #[test]
    fn ping_返回pong() {
        assert_eq!(ping(), "pong");
    }

    #[test]
    fn set_config_后get_config_往返一致且落盘() {
        let (state, path) = temp_config_state("roundtrip");
        let next = AppConfig {
            llm: LlmConfig {
                enabled: true,
                base_url: "http://127.0.0.1:11434/v1".into(),
                model: "qwen2.5".into(),
                temperature: 0.5,
            },
            defaults: DefaultsConfig {
                export_dpi: 150,
                jpg_quality: 75,
            },
        };
        write_config(&state, next.clone()).unwrap();
        assert_eq!(read_config(&state).config, next);
        // 落盘内容与新配置一致（模拟重启后重新加载）
        let reloaded = crate::config::load_from(&path);
        assert_eq!(reloaded.config, next);
        assert!(reloaded.warning.is_none());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn 警告只返回一次() {
        let (state, path) = temp_config_state("warning-once");
        state.lock().unwrap().warning = Some("配置文件损坏".into());
        assert_eq!(read_config(&state).warning.as_deref(), Some("配置文件损坏"));
        assert!(read_config(&state).warning.is_none());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn 任务表_注册取消移除() {
        let registry = JobRegistry::default();
        assert!(!registry.cancel("not-exist"));
        let flag = registry.register("j-1");
        assert!(!flag.load(Ordering::SeqCst));
        assert!(registry.cancel("j-1"));
        assert!(flag.load(Ordering::SeqCst));
        registry.unregister("j-1");
        assert!(!registry.cancel("j-1"));
    }

    #[test]
    fn 统一错误包装_含中文消息与错误码() {
        let error = to_bridge_error(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "文件不存在",
        ));
        assert_eq!(error.code, "unknown");
        let value = serde_json::to_value(&error).unwrap();
        assert_eq!(value["code"], "unknown");
        assert!(value["message"].as_str().unwrap().contains("文件不存在"));
    }

    #[test]
    fn 样板错误码字符串稳定() {
        assert_eq!(JobErrorCode::Cancelled.to_string(), "cancelled");
        assert_eq!(JobErrorCode::Audio.to_string(), "audio");
    }
}

/* ---------- 导出（T1.7，FR4） ---------- */

/// 导出封面为 PNG/JPG/PDF（job://progress 上报进度，支持取消）。
/// `albumTitle` 用于导出文件名；`outputPath` 为目录时按文件名规则生成。
#[tauri::command]
pub async fn export_cover(
    app: tauri::AppHandle,
    registry: tauri::State<'_, crate::AppState>,
    layout: crate::album::model::CoverLayout,
    options: crate::album::model::ExportOptions,
    album_title: Option<String>,
) -> Result<crate::album::model::ExportResult, BridgeError> {
    let job_id = format!("export-{}", uuid_like());
    let cancelled = registry.jobs.register(&job_id);
    emit_progress_kind(&app, &job_id, "export", 0.1, "正在光栅化封面…");
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        if cancelled.load(Ordering::SeqCst) {
            return Err("任务已取消".to_string());
        }
        crate::export::export_cover(&layout, &options, album_title.as_deref())
    })
    .await;
    registry.jobs.unregister(&job_id);
    emit_progress_kind(&app, &job_id, "export", 0.9, "正在写出文件…");
    match outcome {
        Ok(Ok(result)) => {
            let _ = app.emit(
                "job://done",
                JobDonePayload {
                    job_id,
                    result: serde_json::to_value(&result).expect("序列化"),
                },
            );
            Ok(result)
        }
        Ok(Err(message)) => {
            let error = BridgeError::new(JobErrorCode::Export.to_string(), message);
            let _ = app.emit(
                "job://error",
                JobErrorPayload {
                    job_id,
                    error: error.clone(),
                },
            );
            Err(error)
        }
        Err(e) => Err(to_bridge_error(e)),
    }
}

/* ---------- LLM（T2.3，FR5 + 架构 §3.4） ---------- */

/// 读取当前 LLM 配置与密钥；未启用/未配置时返回 None（调用方报 LlmUnavailable）。
fn llm_配置与密钥(
    state: &tauri::State<'_, ConfigState>,
) -> Result<(crate::album::model::LlmConfig, String), BridgeError> {
    let 配置 = {
        let inner = state.inner.lock().expect("配置锁中毒");
        inner.config.clone()
    };
    if !配置.llm.enabled {
        return Err(BridgeError::new(
            crate::album::model::LLM_UNAVAILABLE_CODE,
            "大模型功能未启用，请在「设置」中开启并配置服务地址与模型",
        ));
    }
    if 配置.llm.base_url.trim().is_empty() || 配置.llm.model.trim().is_empty() {
        return Err(BridgeError::new(
            crate::album::model::LLM_UNAVAILABLE_CODE,
            "大模型服务地址或模型名称未填写，请在「设置」中完成配置",
        ));
    }
    let 密钥 = config::secrets::load_api_key().map_err(to_bridge_error)?;
    Ok((配置.llm, 密钥))
}

/// 连通性测试：发一条最小请求验证配置可用（T0.3 占位 → T2.3 真实实现）。
#[tauri::command]
pub async fn test_llm_connection(
    state: tauri::State<'_, ConfigState>,
) -> Result<crate::album::model::LlmConnectionTest, BridgeError> {
    let (llm, 密钥) = llm_配置与密钥(&state)?;
    let 开始 = std::time::Instant::now();
    match crate::llm::client::test_connection(&llm.base_url, &密钥, &llm.model).await {
        Ok((延迟, 模型输出)) => {
            let _ = 开始;
            Ok(crate::album::model::LlmConnectionTest {
                ok: true,
                latency_ms: 延迟,
                model_info: if 模型输出.is_empty() {
                    None
                } else {
                    Some(模型输出)
                },
                error: None,
            })
        }
        Err(错误) => Ok(crate::album::model::LlmConnectionTest {
            ok: false,
            latency_ms: 开始.elapsed().as_millis() as u64,
            model_info: None,
            error: Some(错误.message),
        }),
    }
}

/// LLM 建议请求（流式）：`scene` ∈ {track-infer, track-clean, cover-advise, sides-split}，
/// `payload` 为场景数据（JSON）。增量经 `llm://token` 转发，结束 `llm://done`，
/// 失败 `llm://error`；返回最终完整输出（JSON 字符串或文本）。
#[tauri::command]
pub async fn llm_suggest(
    app: tauri::AppHandle,
    state: tauri::State<'_, ConfigState>,
    scene: String,
    payload: serde_json::Value,
) -> Result<String, BridgeError> {
    let (llm, 密钥) = llm_配置与密钥(&state)?;
    let request_id = format!("llm-{}", uuid_like());

    // 场景 → 消息模板（T2.3 track-infer/track-clean，T2.5 cover-advise/sides-split）。
    let 消息 = match scene.as_str() {
        "track-infer" => {
            // 发送内容最小化：仅文件名/专辑/歌手/年份/时间轴（纯文本，不发音频）。
            let 歌手 = payload.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let 专辑 = payload.get("album").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let 年份 = payload.get("year").and_then(|v| v.as_str()).map(|s| s.to_string());
            let 文件名 = payload.get("fileName").and_then(|v| v.as_str()).map(|s| s.to_string());
            let 时间轴: Vec<f64> = payload
                .get("trackStartsSec")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_f64()).collect())
                .unwrap_or_default();
            if 时间轴.is_empty() {
                return Err(BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "缺少分轨时间轴（需要先完成静音分轨）",
                ));
            }
            crate::llm::prompts::track_infer(
                &歌手,
                &专辑,
                年份.as_deref(),
                文件名.as_deref(),
                &时间轴,
            )
        }
        "track-clean" => {
            let 标题: Vec<String> = payload
                .get("titles")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            if 标题.is_empty() {
                return Err(BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "缺少待清理的曲名列表",
                ));
            }
            crate::llm::prompts::track_clean(&标题)
        }
        "sides-split" => {
            // 发送内容最小化：曲目序号/曲名/时长/当前面归属（纯文本，不含音频与封面图）。
            let 曲目: Vec<serde_json::Value> = payload
                .get("tracks")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|t| {
                            json!({
                                "index": t.get("index"),
                                "title": t.get("title"),
                                "durationSec": t.get("durationSec"),
                                "side": t.get("side"),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            if 曲目.is_empty() {
                return Err(BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "缺少曲目列表，无法进行 A/B 面拆分建议",
                ));
            }
            crate::llm::prompts::sides_split(&曲目)
        }
        "cover-advise" => {
            let 歌手 = payload.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let 专辑 = payload.get("album").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let 当前脊背 = payload
                .get("currentSpineText")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let 规格 = payload
                .get("template")
                .and_then(|v| v.as_str())
                .unwrap_or("磁带 J 卡")
                .to_string();
            if 专辑.is_empty() && 歌手.is_empty() {
                return Err(BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "缺少专辑/歌手信息，无法给出设计建议",
                ));
            }
            crate::llm::prompts::cover_advise(&歌手, &专辑, &当前脊背, &规格)
        }
        其他 => {
            return Err(BridgeError::new(
                JobErrorCode::Llm.to_string(),
                format!("未知的 LLM 场景：{其他}"),
            ))
        }
    };

    // 曲目场景追求确定性（回忆型任务），温度压到 0.1 以下减少"发挥"；
    // 其余场景（设计建议等）沿用用户配置。
    let 温度 = match scene.as_str() {
        "track-infer" | "track-clean" => llm.temperature.min(0.1),
        _ => llm.temperature,
    };
    // track-infer 开启 DeepSeek 联网搜索：模型可自主搜索专辑资料，
    // 弥补轻量模型对冷门专辑记忆不足（仅 DeepSeek 兼容服务识别该工具声明）。
    let 联网搜索 = scene == "track-infer";
    let 请求 = crate::llm::client::ChatRequest {
        model: llm.model.clone(),
        messages: 消息,
        temperature: 温度,
        web_search: 联网搜索,
    };

    // 流式转发：增量 → llm://token；完成 → llm://done；失败 → llm://error。
    let app_token = app.clone();
    let request_token = request_id.clone();
    let mut 完整 = String::new();
    let 结果 = crate::llm::client::chat_stream(
        &llm.base_url,
        &密钥,
        &请求,
        |增量| {
            完整.push_str(增量);
            let _ = app_token.emit(
                "llm://token",
                crate::album::model::LlmTokenEvent {
                    request_id: request_token.clone(),
                    delta: 增量.to_string(),
                },
            );
        },
    )
    .await;

    match 结果 {
        Ok(输出) => {
            let _ = app.emit(
                "llm://done",
                crate::album::model::LlmDoneEvent {
                    request_id: request_id.clone(),
                    content: 输出.clone(),
                },
            );
            Ok(输出)
        }
        Err(错误) => {
            let _ = app.emit(
                "llm://error",
                crate::album::model::LlmErrorEvent {
                    request_id: request_id.clone(),
                    error: 错误.clone(),
                },
            );
            Err(错误)
        }
    }
}

/* ---------- 静音分轨（T2.1，FR2-2） ---------- */

/// apply_design_advise 的入参（T2.5）：LLM 原始响应 + 当前歌单/布局。
/// `sides` 应用时写回 side 并刷新内折页曲目文本；`spineText` 非空时
/// 替换书脊文本。返回 (新布局, 新歌单, 警告)。撤销由前端保留快照实现。
#[tauri::command]
pub fn apply_design_advise(
    layout: crate::album::model::CoverLayout,
    track_list: crate::album::model::TrackListResult,
    advise_json: String,
    apply_sides: bool,
    apply_spine: bool,
) -> Result<ApplyDesignAdviseResult, BridgeError> {
    // 解析 LLM 响应（容忍 markdown 围栏与前后夹杂说明文字，取首个 JSON 值）。
    let 值: serde_json::Value = extract_json_object(&advise_json).ok_or_else(|| {
        BridgeError::new(
            JobErrorCode::Llm.to_string(),
            "模型返回无法解析为 JSON（可能缺少 sides/spineText 字段）",
        )
    })?;
    let mut out_layout = layout;
    let mut out_tracks = track_list;
    let mut warnings: Vec<String> = vec![];

    if apply_sides {
        let (map, w) = crate::cover::advise::parse_side_map(&值, &out_tracks.tracks)?;
        warnings.extend(w);
        let (新布局, 新歌单, _) =
            crate::cover::advise::apply_side_map(&out_layout, &out_tracks, &map);
        out_layout = 新布局;
        out_tracks = 新歌单;
    }
    if apply_spine {
        let spine = 值
            .get("spineText")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        match spine {
            Some(text) => out_layout = crate::cover::advise::apply_spine_text(&out_layout, &text),
            None => warnings.push("模型未给出书脊文案建议（缺少 spineText），已跳过".to_string()),
        }
    }
    if !apply_sides && !apply_spine {
        return Err(BridgeError::new(
            JobErrorCode::Llm.to_string(),
            "未选择任何要应用的建议",
        ));
    }
    Ok(ApplyDesignAdviseResult {
        layout: out_layout,
        track_list: out_tracks,
        warnings,
    })
}

/// apply_design_advise 的返回包装。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyDesignAdviseResult {
    pub layout: crate::album::model::CoverLayout,
    pub track_list: crate::album::model::TrackListResult,
    pub warnings: Vec<String>,
}

/// 从 LLM 响应文本中提取首个 JSON 对象（容忍 ```json 围栏与前后夹杂说明
/// 文字，与前端 utils/llm建议.ts 的 解析建议json 同口径）。失败返回 None。
fn extract_json_object(text: &str) -> Option<serde_json::Value> {
    let 文本 = text.trim();
    // 剥离 markdown 围栏。
    let 文本 = if let Some(起) = 文本.find("```") {
        let 后 = &文本[起 + 3..];
        let 后 = 后.trim_start();
        let 后 = 后.strip_prefix("json").unwrap_or(后).trim_start();
        match 后.find("```") {
            Some(尾) => 后[..尾].trim(),
            None => 后.trim(),
        }
    } else {
        文本
    };
    if let Ok(值) = serde_json::from_str::<serde_json::Value>(文本) {
        return Some(值);
    }
    // 截取首个 { 开始的平衡片段。
    let 起 = 文本.find('{')?;
    let mut 深度 = 0i32;
    let mut 在字符串 = false;
    let mut 转义 = false;
    for (i, c) in 文本[起..].char_indices() {
        if 转义 {
            转义 = false;
            continue;
        }
        match c {
            '\\' if 在字符串 => 转义 = true,
            '"' => 在字符串 = !在字符串,
            '{' if !在字符串 => 深度 += 1,
            '}' if !在字符串 => {
                深度 -= 1;
                if 深度 == 0 {
                    return serde_json::from_str(&文本[起..起 + i + c.len_utf8()]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod extract_json_测试 {
    use super::extract_json_object;

    #[test]
    fn 纯json与围栏与夹杂文字均可提取() {
        let 期望 = serde_json::json!({"sides": {"1": "A"}});
        assert_eq!(extract_json_object(r#"{"sides": {"1": "A"}}"#), Some(期望.clone()));
        assert_eq!(
            extract_json_object("```json\n{\"sides\": {\"1\": \"A\"}}\n```"),
            Some(期望.clone())
        );
        assert_eq!(
            extract_json_object("好的，建议如下：\n{\"sides\": {\"1\": \"A\"}}\n以上。"),
            Some(期望)
        );
    }

    #[test]
    fn 非法文本返回_none() {
        assert_eq!(extract_json_object("不是 JSON"), None);
        assert_eq!(extract_json_object("{\"sides\": "), None);
        assert_eq!(extract_json_object(""), None);
    }
}

/// 静音检测分轨分析（job://progress kind="silence" 上报进度，支持取消）。
/// 产出 TrackListResult（source=silence，曲名留空，待用户/LLM 补名）。
#[tauri::command]
pub async fn analyze_silence(
    app: tauri::AppHandle,
    registry: tauri::State<'_, crate::AppState>,
    audio_path: String,
    params: Option<crate::album::model::SilenceParams>,
) -> Result<crate::album::model::TrackListResult, BridgeError> {
    let job_id = format!("silence-{}", uuid_like());
    let cancelled = registry.jobs.register(&job_id);
    let params = params.unwrap_or_default();
    emit_progress_kind(&app, &job_id, "silence", 0.0, "开始静音分析…");

    let app_for_task = app.clone();
    let job_for_task = job_id.clone();
    let cancelled_for_task = cancelled.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        // 节流：每 300ms 最多上报一次进度事件。
        let last_emit = std::sync::Mutex::new(std::time::Instant::now());
        crate::audio::silence::analyze_silence(
            std::path::Path::new(&audio_path),
            &params,
            Some(&|progress| {
                {
                    let mut guard = last_emit.lock().expect("节流锁中毒");
                    if guard.elapsed() < std::time::Duration::from_millis(300) {
                        return;
                    }
                    *guard = std::time::Instant::now();
                }
                let fraction = if progress.total_sec > 0.0 {
                    (progress.current_sec / progress.total_sec).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let _ = app_for_task.emit(
                    "job://progress",
                    JobProgressPayload {
                        job_id: job_for_task.clone(),
                        kind: "silence".to_string(),
                        progress: fraction,
                        message: Some(format!(
                            "已分析 {:.0} 秒，发现 {} 个切分点",
                            progress.current_sec, progress.found_splits
                        )),
                    },
                );
            }),
            Some(&cancelled_for_task),
        )
    })
    .await;
    registry.jobs.unregister(&job_id);

    match outcome {
        Ok(Ok(result)) => {
            emit_progress_kind(&app, &job_id, "silence", 1.0, "分析完成");
            let _ = app.emit(
                "job://done",
                JobDonePayload {
                    job_id,
                    result: serde_json::to_value(&result).expect("序列化"),
                },
            );
            Ok(result)
        }
        Ok(Err(message)) => {
            let error = if message == "任务已取消" {
                BridgeError::new(JobErrorCode::Cancelled.to_string(), message)
            } else {
                BridgeError::new(JobErrorCode::Audio.to_string(), message)
            };
            let _ = app.emit(
                "job://error",
                JobErrorPayload {
                    job_id,
                    error: error.clone(),
                },
            );
            Err(error)
        }
        Err(e) => Err(to_bridge_error(e)),
    }
}

/// 带 kind 的进度事件（demo_job 用 emit_progress 固定 kind="demo"）。
fn emit_progress_kind(
    app: &tauri::AppHandle,
    job_id: &str,
    kind: &str,
    progress: f64,
    message: &str,
) {
    let _ = app.emit(
        "job://progress",
        JobProgressPayload {
            job_id: job_id.to_string(),
            kind: kind.to_string(),
            progress,
            message: Some(message.to_string()),
        },
    );
}
