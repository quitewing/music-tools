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

use tauri::Emitter;

use crate::album::model::{
    BridgeError, DemoJobRequest, DemoJobResult, JobDonePayload, JobErrorPayload,
    JobErrorCode, JobProgressPayload,
};

/// 示例命令：验证前端到后端的 command 通道连通性。
#[tauri::command]
pub fn ping() -> &'static str {
    "pong"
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

    #[test]
    fn ping_返回pong() {
        assert_eq!(ping(), "pong");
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
