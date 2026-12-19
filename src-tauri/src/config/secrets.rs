//! API 密钥存取（keyring → 系统钥匙串，永不回显，T0.3 落地）。
//!
//! 安全约定（DoD 要求代码审查确认）：
//! - 对前端（IPC）只暴露 `set_api_key` / `has_api_key` / `delete_api_key` 三个命令；
//! - `load_api_key` 仅供 Rust 内部（LLM 客户端发请求）使用，**绝不**注册为
//!   tauri command、不经 IPC 返回前端、不写日志/配置文件；
//! - 密钥不写日志、不进配置文件、不经 IPC 返回前端。

use keyring::Entry;

/// 钥匙串 service 名（架构文档 §3.7）。
const SERVICE: &str = "tape-album-assistant";
/// 密钥条目账号名。
const ACCOUNT: &str = "llm-api-key";

fn entry() -> Result<Entry, String> {
    Entry::new(SERVICE, ACCOUNT).map_err(|e| format!("访问系统钥匙串失败：{e}"))
}

/// 保存（覆盖）API 密钥。
pub fn set_api_key(key: &str) -> Result<(), String> {
    entry()?
        .set_password(key)
        .map_err(|e| format!("写入系统钥匙串失败：{e}"))
}

/// 密钥是否已设置（只返回是否存在，绝不返回明文）。
pub fn has_api_key() -> Result<bool, String> {
    match entry()?.get_password() {
        Ok(_) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(format!("读取系统钥匙串失败：{e}")),
    }
}

/// 删除密钥。
pub fn delete_api_key() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("删除系统钥匙串条目失败：{e}")),
    }
}

/// 读取密钥明文（仅供 Rust 内部 LLM 客户端使用；禁止注册为 IPC 命令）。
/// 未设置时返回空字符串（调用方按"未配置密钥"处理）。
pub fn load_api_key() -> Result<String, String> {
    match entry()?.get_password() {
        Ok(key) => Ok(key),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(e) => Err(format!("读取系统钥匙串失败：{e}")),
    }
}
