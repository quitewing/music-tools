//! 项目持久化：projects/<id>/project.json 与最近项目索引。
//!
//! T1.1 先落地导入所需的最小骨架（项目目录 + project.json），
//! T1.4 将扩展完整的 AlbumState 读写与最近项目列表。

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// project.json 的最小骨架（T1.4 扩展为完整 AlbumState）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSkeleton {
    pub project_id: String,
    /// 导入来源文件夹（重复导入时用于复用项目 id）
    pub source_folder: String,
    /// 创建时间（Unix 毫秒）
    pub created_at_ms: u128,
    /// 更新时间（Unix 毫秒）
    pub updated_at_ms: u128,
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 写入 project.json 骨架（原子写：临时文件 + rename）。
pub fn write_project_skeleton(
    project_dir: &Path,
    project_id: &str,
    source_folder: &Path,
) -> Result<(), String> {
    fs::create_dir_all(project_dir).map_err(|e| format!("创建项目目录失败：{e}"))?;
    let skeleton = ProjectSkeleton {
        project_id: project_id.to_string(),
        source_folder: source_folder.to_string_lossy().to_string(),
        created_at_ms: now_ms(),
        updated_at_ms: now_ms(),
    };
    let path = project_dir.join("project.json");
    let text =
        serde_json::to_string_pretty(&skeleton).map_err(|e| format!("序列化项目文件失败：{e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| format!("写入项目临时文件失败：{e}"))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换项目文件失败：{e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 项目骨架_写入后可读回且字段完整() {
        let dir = std::env::temp_dir().join(format!(
            "tape-persist-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_project_skeleton(&dir, "p-1", Path::new("/src/album")).unwrap();
        let text = fs::read_to_string(dir.join("project.json")).unwrap();
        let skeleton: ProjectSkeleton = serde_json::from_str(&text).unwrap();
        assert_eq!(skeleton.project_id, "p-1");
        assert_eq!(skeleton.source_folder, "/src/album");
        assert!(skeleton.created_at_ms > 0);
        // 无 .tmp 残留
        assert!(!dir.join("project.json.tmp").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
