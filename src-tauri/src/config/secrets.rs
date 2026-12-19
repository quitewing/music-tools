//! API 密钥存取（keyring → 系统钥匙串，永不回显，T0.3 落地）。
//!
//! 安全约定（DoD 要求代码审查确认）：
//! - 本模块**只暴露** `set_api_key` / `has_api_key` / `delete_api_key` 三个接口；
//! - 不存在任何"读取密钥明文"的函数：`get_api_key` 一旦新增即违反 DoD；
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
