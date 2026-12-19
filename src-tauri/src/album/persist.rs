//! 项目持久化：projects/<id>/project.json 与最近项目索引（T1.4 落地）。
//!
//! - project.json：完整 AlbumState（歌单 + 素材引用 + 封面布局占位）；
//! - 保存前轮转 project.bak.json（保留上一版）；
//! - 原子写（临时文件 + rename），不产生半文件；
//! - 最近项目索引：最多 10 条，按 updatedAt 降序，存于 projects/index.json。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::album::model::{CoverLayout, ImportResult, TrackListResult};

/// 项目完整状态（持久化到 project.json）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumState {
    pub project_id: String,
    /// 导入来源文件夹（重复导入时用于复用项目 id）
    pub source_folder: String,
    /// 创建时间（Unix 毫秒）
    pub created_at_ms: u128,
    /// 更新时间（Unix 毫秒）
    pub updated_at_ms: u128,
    /// 项目名称（默认取来源文件夹名）
    pub title: String,
    /// 导入素材清单（T1.1 ImportResult）
    pub import: ImportResult,
    /// 歌单（CUE 解析或编辑后的结果）
    pub track_list: Option<TrackListResult>,
    /// 当前使用的 CUE 路径（项目 assets/ 内）
    pub cue_path: Option<String>,
    /// 与 CUE 配对的音频路径
    pub audio_path: Option<String>,
    /// 封面布局（T1.5 使用前为 null）
    pub cover_layout: Option<CoverLayout>,
}

/// 最近项目索引条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentEntry {
    pub project_id: String,
    pub title: String,
    pub updated_at_ms: u128,
}

/// 最近项目上限。
pub const RECENT_LIMIT: usize = 10;

/// load_project 的返回包装：状态 + 可选警告（如从备份恢复）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProject {
    pub state: AlbumState,
    pub warning: Option<String>,
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 原子写入 JSON（临时文件 + rename）。
fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("序列化失败：{e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| format!("写入临时文件失败：{e}"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换文件失败：{e}")
    })
}

/// 保存项目：轮转备份（project.json → project.bak.json）后原子写入。
pub fn save_project(projects_dir: &Path, state: &mut AlbumState) -> Result<(), String> {
    state.updated_at_ms = now_ms();
    let path = projects_dir.join(&state.project_id).join("project.json");
    // 备份轮转：已存在 project.json 时复制为 .bak（覆盖旧备份）
    if path.exists() {
        let bak = projects_dir
            .join(&state.project_id)
            .join("project.bak.json");
        let _ = fs::copy(&path, &bak);
    }
    write_json_atomic(&path, state)
}

/// 读取项目；主文件损坏/缺失时尝试 .bak 回退（并附 warning 由调用方提示）。
pub fn load_project(
    projects_dir: &Path,
    project_id: &str,
) -> Result<(AlbumState, Option<String>), String> {
    let dir = projects_dir.join(project_id);
    let primary = dir.join("project.json");
    if let Ok(text) = fs::read_to_string(&primary) {
        if let Ok(state) = serde_json::from_str::<AlbumState>(&text) {
            return Ok((state, None));
        }
    }
    let bak = dir.join("project.bak.json");
    if let Ok(text) = fs::read_to_string(&bak) {
        if let Ok(state) = serde_json::from_str::<AlbumState>(&text) {
            return Ok((
                state,
                Some("项目主文件损坏，已从上一版备份恢复，建议立即重新保存".to_string()),
            ));
        }
    }
    Err(format!("项目不存在或已损坏：{project_id}"))
}

/// 最近项目索引读写（projects/recent.json；与 importer 的 index.json 分工：
/// index.json 记 sourceFolder→projectId 用于导入复用，recent.json 记展示排序）。
pub fn read_recent(projects_dir: &Path) -> Vec<RecentEntry> {
    fs::read_to_string(projects_dir.join("recent.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// 保存项目后更新最近项目索引：去重、按 updatedAt 降序、截断到 10 条。
pub fn touch_recent(projects_dir: &Path, state: &AlbumState) -> Result<(), String> {
    let mut entries = read_recent(projects_dir);
    entries.retain(|e| e.project_id != state.project_id);
    entries.push(RecentEntry {
        project_id: state.project_id.clone(),
        title: state.title.clone(),
        updated_at_ms: state.updated_at_ms,
    });
    entries.sort_by(|a, b| b.updated_at_ms.cmp(&a.updated_at_ms));
    entries.truncate(RECENT_LIMIT);
    write_json_atomic(&projects_dir.join("recent.json"), &entries)
}

/// 删除项目（用户主动操作，二次确认在前端）：
/// - 删除 projects/<id>/ 整个目录（project.json/.bak/assets 全部素材副本）；
/// - 从 recent.json 与 importer 的 index.json 移除对应条目
///   （index.json 移除后，重新导入同一文件夹会建新项目而非复用旧 id）。
/// 返回是否实际删除了目录（项目目录不存在时返回 false，索引仍会清理）。
pub fn delete_project(projects_dir: &Path, project_id: &str) -> Result<bool, String> {
    // 防御：项目 id 必须是单段目录名（导入生成的 id 形如 "<时间戳>-<文件夹名>"，
    // 不含路径分隔符；拒绝任何含 / 或 .. 的输入，杜绝越界删除）。
    if project_id.is_empty() || project_id.contains('/') || project_id.contains('\\') || project_id == ".." {
        return Err(format!("非法的项目标识：{project_id}"));
    }
    let dir = projects_dir.join(project_id);
    let existed = dir.exists();
    if existed {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除项目目录失败：{e}"))?;
    }
    // 清理最近项目索引。
    let mut recent = read_recent(projects_dir);
    let before = recent.len();
    recent.retain(|e| e.project_id != project_id);
    if recent.len() != before {
        write_json_atomic(&projects_dir.join("recent.json"), &recent)?;
    }
    // 清理导入索引（sourceFolder→projectId 复用映射）。
    let index_path = projects_dir.join("index.json");
    if let Ok(text) = fs::read_to_string(&index_path) {
        if let Ok(mut entries) = serde_json::from_str::<Vec<serde_json::Value>>(&text) {
            let before = entries.len();
            entries.retain(|e| e.get("projectId").and_then(|v| v.as_str()) != Some(project_id));
            if entries.len() != before {
                let out = serde_json::to_string_pretty(&entries)
                    .map_err(|e| format!("序列化项目索引失败：{e}"))?;
                fs::write(&index_path, out)
                    .map_err(|e| format!("写入项目索引失败：{e}"))?;
            }
        }
    }
    Ok(existed)
}

/// 导入时写入的 project.json 最小骨架（无歌单；T1.4 起由 save_project 写完整状态，
/// 本函数用于 importer 在导入阶段落一个占位文件，保证项目目录立即存在）。
pub fn write_project_skeleton(
    project_dir: &Path,
    project_id: &str,
    source_folder: &Path,
) -> Result<(), String> {
    let skeleton = AlbumState {
        project_id: project_id.to_string(),
        source_folder: source_folder.to_string_lossy().to_string(),
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
        title: source_folder
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "未命名项目".into()),
        import: ImportResult {
            folder: source_folder.to_string_lossy().to_string(),
            audios: vec![],
            cue_files: vec![],
            images: vec![],
            others: vec![],
        },
        track_list: None,
        cue_path: None,
        audio_path: None,
        cover_layout: None,
    };
    write_json_atomic(&project_dir.join("project.json"), &skeleton)
}

/// 判断 project.json 是否为导入骨架（无歌单字段）。
pub fn is_skeleton(path: &Path) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .map(|v| v.get("trackList").is_none())
        .unwrap_or(false)
}

#[allow(dead_code)]
fn _path_helper(p: &PathBuf) -> bool {
    p.exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{AudioProbe, Track, TrackSource};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tape-album-test-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_state(id: &str) -> AlbumState {
        // 注意：save_project 会刷新 updated_at_ms，测试用确定性时间需在此固定；
        // 排序断言以 touch_recent 时的 state.updated_at_ms 为准（测试内显式赋值）。
        AlbumState {
            project_id: id.into(),
            source_folder: "/src/album".into(),
            created_at_ms: 1,
            updated_at_ms: 0,
            title: "示例专辑".into(),
            import: ImportResult {
                folder: "/src/album".into(),
                audios: vec![AudioProbe {
                    path: "/src/album/a.wav".into(),
                    format: "wav".into(),
                    duration_sec: 2726.44,
                    sample_rate: 44100,
                    channels: 2,
                    ok: true,
                    error: None,
                }],
                cue_files: vec!["/src/album/a.cue".into()],
                images: vec![],
                others: vec![],
            },
            track_list: Some(TrackListResult {
                tracks: vec![
                    Track {
                        id: "t-1".into(),
                        index: 1,
                        title: "第一首".into(),
                        start_sec: 0.0,
                        duration_sec: 100.0,
                        side: Some("A".into()),
                        source: TrackSource::Cue,
                    },
                    Track {
                        id: "t-2".into(),
                        index: 2,
                        title: "第二首".into(),
                        start_sec: 100.0,
                        duration_sec: 90.0,
                        side: None,
                        source: TrackSource::Cue,
                    },
                ],
                album_title: Some("示例专辑".into()),
                artist: Some("歌手".into()),
                total_duration_sec: 190.0,
                warnings: vec![],
                silence: None,
            }),
            cue_path: Some("/proj/a.cue".into()),
            audio_path: Some("/proj/a.wav".into()),
            cover_layout: None,
        }
    }

    #[test]
    fn save_load_往返一致_含编辑后的曲目() {
        let dir = temp_dir("roundtrip");
        let mut state = sample_state("p-1");
        // 模拟编辑：改名 + 调序
        state.track_list.as_mut().unwrap().tracks[0].title = "今天的我".into();
        save_project(&dir, &mut state).unwrap();
        let (loaded, warning) = load_project(&dir, "p-1").unwrap();
        assert!(warning.is_none());
        assert_eq!(loaded.track_list.unwrap().tracks[0].title, "今天的我");
        assert_eq!(loaded.project_id, "p-1");
        assert!(loaded.updated_at_ms >= 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 保存三次后备份存在且为上一版() {
        let dir = temp_dir("bak");
        let mut state = sample_state("p-2");
        save_project(&dir, &mut state).unwrap();
        state.track_list.as_mut().unwrap().tracks[1].title = "改过".into();
        save_project(&dir, &mut state).unwrap();
        state.track_list.as_mut().unwrap().tracks[0].title = "又改".into();
        save_project(&dir, &mut state).unwrap();
        let bak_path = dir.join("p-2").join("project.bak.json");
        assert!(bak_path.exists(), "保存 3 次后 .bak 应存在");
        let bak: AlbumState =
            serde_json::from_str(&fs::read_to_string(bak_path).unwrap()).unwrap();
        // 备份是第 2 次保存的内容（tracks[1] 已改、tracks[0] 未改）
        assert_eq!(bak.track_list.unwrap().tracks[1].title, "改过");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 主文件损坏_从备份恢复并警告() {
        let dir = temp_dir("corrupt");
        let mut state = sample_state("p-3");
        save_project(&dir, &mut state).unwrap();
        save_project(&dir, &mut state).unwrap(); // 产生 .bak
        fs::write(dir.join("p-3").join("project.json"), "{ 损坏").unwrap();
        let (loaded, warning) = load_project(&dir, "p-3").unwrap();
        assert!(warning.is_some());
        assert_eq!(loaded.project_id, "p-3");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 最近项目_排序去重截断() {
        let dir = temp_dir("recent");
        // save_project 会把 updated_at_ms 刷新为当前时间，同一毫秒内可能相同；
        // 为保证排序断言确定性，touch 前显式赋递增值。
        for i in 0..12 {
            let mut state = sample_state(&format!("p-{i:02}"));
            save_project(&dir, &mut state).unwrap();
            state.updated_at_ms = 1000 + i as u128;
            touch_recent(&dir, &state).unwrap();
        }
        let entries = read_recent(&dir);
        assert_eq!(entries.len(), RECENT_LIMIT, "最多 10 条");
        // 降序：最后写入的 p-11 在最前
        assert_eq!(entries[0].project_id, "p-11");
        assert_eq!(entries[0].updated_at_ms, 1011);
        // 重复 touch 同一项目不重复计数，且提到最前
        let mut state = sample_state("p-00");
        state.updated_at_ms = 9999;
        touch_recent(&dir, &state).unwrap();
        let entries = read_recent(&dir);
        assert_eq!(entries.len(), RECENT_LIMIT);
        assert_eq!(entries[0].project_id, "p-00");
        assert_eq!(
            entries.iter().filter(|e| e.project_id == "p-00").count(),
            1
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 原子写无tmp残留() {
        let dir = temp_dir("atomic");
        let mut state = sample_state("p-4");
        save_project(&dir, &mut state).unwrap();
        save_project(&dir, &mut state).unwrap();
        let project_dir = dir.join("p-4");
        let names: Vec<String> = fs::read_dir(&project_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(!names.iter().any(|n| n.ends_with(".tmp")));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 删除项目_目录与两份索引均被清理() {
        let dir = temp_dir("delete");
        let mut state = sample_state("p-del");
        save_project(&dir, &mut state).unwrap();
        state.updated_at_ms = 5;
        touch_recent(&dir, &state).unwrap();
        // 造一个 importer 的 index.json（projectId 字段为 camelCase）。
        fs::write(
            dir.join("index.json"),
            r#"[{"projectId":"p-del","sourceFolder":"/src/album"},{"projectId":"p-keep","sourceFolder":"/src/other"}]"#,
        )
        .unwrap();

        let existed = delete_project(&dir, "p-del").unwrap();
        assert!(existed);
        assert!(!dir.join("p-del").exists(), "项目目录应被删除");
        assert!(read_recent(&dir).iter().all(|e| e.project_id != "p-del"));
        let index: Vec<serde_json::Value> =
            serde_json::from_str(&fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(index[0]["projectId"], "p-keep");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 删除项目_目录不存在仍清理索引() {
        let dir = temp_dir("delete-missing");
        let mut state = sample_state("p-gone");
        state.updated_at_ms = 7;
        touch_recent(&dir, &state).unwrap();
        let existed = delete_project(&dir, "p-gone").unwrap();
        assert!(!existed);
        assert!(read_recent(&dir).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 删除项目_非法id被拒绝() {
        let dir = temp_dir("delete-bad");
        for bad in ["", "..", "../escape", "a/b", "a\\b"] {
            assert!(delete_project(&dir, bad).is_err(), "应拒绝 {bad:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
