//! config：应用配置读写（config.json，T0.3 落地）。
//!
//! - 配置文件位于应用数据目录 `<data_dir>/config.json`；
//! - 写入采用原子写（同目录临时文件 + rename），避免半文件；
//! - JSON 损坏时回退默认值并返回提示（warnings），不中断启动；
//! - 本模块只处理非敏感配置，API 密钥见 `secrets`。

use std::fs;
use std::path::{Path, PathBuf};

use tauri::Manager;

use crate::album::model::AppConfig;

/// 配置加载结果：配置 + 可选的中文警告（如"配置损坏已回退默认值"）。
pub struct LoadedConfig {
    pub config: AppConfig,
    pub warning: Option<String>,
}

/// 原子写入：先写同目录临时文件，再 rename 覆盖，避免半文件。
pub fn write_atomic(path: &Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let json = serde_json::to_string_pretty(config).map_err(|e| format!("配置序列化失败：{e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("写入配置临时文件失败：{e}"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换配置文件失败：{e}")
    })
}

/// 从指定路径加载配置；文件不存在或损坏时回退默认值并给出中文警告。
pub fn load_from(path: &Path) -> LoadedConfig {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
            Ok(config) => LoadedConfig {
                config,
                warning: None,
            },
            Err(e) => LoadedConfig {
                config: AppConfig::default(),
                warning: Some(format!(
                    "配置文件损坏（{e}），已回退默认设置。请重新保存配置。"
                )),
            },
        },
        Err(_) => LoadedConfig {
            config: AppConfig::default(),
            warning: None,
        },
    }
}

/// 应用数据目录下的 config.json 路径。`app_data_dir()` 为 None 时（如部分测试环境）
/// 回退到 `./config.json`（当前工作目录）。
pub fn config_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("config.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{DefaultsConfig, LlmConfig};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tape-cfg-test-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn 读写往返一致() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("config.json");
        let config = AppConfig {
            llm: LlmConfig {
                enabled: true,
                base_url: "https://api.example.com/v1".into(),
                model: "gpt-4o-mini".into(),
                temperature: 0.7,
            },
            defaults: DefaultsConfig {
                export_dpi: 600,
                jpg_quality: 80,
            },
        };
        write_atomic(&path, &config).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.config, config);
        assert!(loaded.warning.is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 损坏json回退默认值并警告() {
        let dir = temp_dir("corrupt");
        let path = dir.join("config.json");
        fs::write(&path, "{ 这不是合法 JSON").unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.config, AppConfig::default());
        assert!(loaded.warning.is_some());
        assert!(loaded.warning.unwrap().contains("回退默认"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 文件不存在回退默认且无警告() {
        let dir = temp_dir("missing");
        let loaded = load_from(&dir.join("nope.json"));
        assert_eq!(loaded.config, AppConfig::default());
        assert!(loaded.warning.is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 原子写不产生残留临时文件() {
        let dir = temp_dir("atomic");
        let path = dir.join("config.json");
        write_atomic(&path, &AppConfig::default()).unwrap();
        write_atomic(&path, &AppConfig::default()).unwrap();
        // 目录里只应有 config.json，没有 .tmp 残留
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].file_name(), "config.json");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 自动创建缺失的父目录() {
        let dir = temp_dir("mkdirs");
        let path = dir.join("sub/deeper/config.json");
        write_atomic(&path, &AppConfig::default()).unwrap();
        assert!(path.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
pub mod secrets;
