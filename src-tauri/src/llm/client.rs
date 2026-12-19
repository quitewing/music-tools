//! OpenAI 兼容 HTTP 客户端，流式转发（T2.3，FR5 + 架构 §3.4）。
//!
//! - `POST {base_url}/chat/completions`（`stream: true`），SSE 增量经回调转发；
//! - 超时 60s；服务端错误（5xx）/网络错误自动重试一次（4xx 不重试）；
//! - 错误统一映射为中文 `BridgeError`（code = `llm` / `llm_unavailable`）；
//! - API key 仅从系统钥匙串读取，绝不落盘/入日志。

use std::time::{Duration, Instant};

use crate::album::model::{BridgeError, JobErrorCode, LLM_UNAVAILABLE_CODE};

/// 请求超时（架构 §3.4：60s）。
pub const 请求超时: Duration = Duration::from_secs(60);

/// 自动重试次数（仅 5xx/网络错误；4xx 客户端错误不重试）。
pub const 重试次数: u32 = 1;

/// 一次对话请求的参数。
#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub temperature: f64,
    /// 是否开启 DeepSeek 联网搜索工具（deepseek_web_search + deepseek_read_url）。
    /// 仅 DeepSeek 兼容服务识别；其他 OpenAI 兼容服务会忽略或报 400。
    pub web_search: bool,
}

/// 对话消息（role = system/user/assistant）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self { role: "system".into(), content: content.into() }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".into(), content: content.into() }
    }
}

/// SSE 解析器状态机输出：增量文本片段。
#[derive(Debug, Clone, PartialEq)]
pub enum SseEvent {
    /// 一个 data 行解析出的增量文本（可能为空，如 role 首包）。
    Delta(String),
    /// 流结束（`data: [DONE]` 或流自然终止）。
    Done,
}

/// 从 SSE 字节块流中解析增量文本。
///
/// 规则（OpenAI 兼容约定）：
/// - 按空行分割事件；`data: ` 前缀行取数据；
/// - `data: [DONE]` → Done；
/// - JSON 中 `choices[0].delta.content` 为增量文本；
/// - 半包（不完整行/JSON）缓存到下一块；非 JSON data 行静默跳过（兼容性）。
pub struct SseParser {
    缓冲: Vec<u8>,
}

impl Default for SseParser {
    fn default() -> Self {
        Self { 缓冲: Vec::new() }
    }
}

impl SseParser {
    /// 喂入一块字节，返回本次解析出的事件序列。
    pub fn push(&mut self, chunk: &[u8]) -> Vec<SseEvent> {
        self.缓冲.extend_from_slice(chunk);
        let mut 事件 = Vec::new();
        while let Some(结束) = 找事件结束(&self.缓冲) {
            let 事件块 = self.缓冲[..结束.0].to_vec();
            self.缓冲 = self.缓冲[结束.1..].to_vec();
            if let Some(event) = 解析事件块(&事件块) {
                事件.push(event);
            }
        }
        事件
    }
}

/// 在缓冲中找第一个事件结束位置（空行 \n\n 或 \r\n\r\n）。
/// 返回 (事件块结束下标, 剩余起点下标)；未找到返回 None。
fn 找事件结束(缓冲: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i + 1 < 缓冲.len() {
        if 缓冲[i] == b'\n' && 缓冲[i + 1] == b'\n' {
            return Some((i, i + 2));
        }
        if i + 3 < 缓冲.len()
            && 缓冲[i] == b'\r'
            && 缓冲[i + 1] == b'\n'
            && 缓冲[i + 2] == b'\r'
            && 缓冲[i + 3] == b'\n'
        {
            return Some((i, i + 4));
        }
        i += 1;
    }
    None
}

/// 解析一个 SSE 事件块（多行 data 拼接），返回增量事件；无有效内容返回 None。
fn 解析事件块(块: &[u8]) -> Option<SseEvent> {
    let 文本 = String::from_utf8_lossy(块);
    let mut 数据 = String::new();
    for 行 in 文本.lines() {
        let 行 = 行.trim_end_matches('\r');
        if let Some(值) = 行.strip_prefix("data:") {
            数据.push_str(值.trim_start());
            数据.push('\n');
        }
        // 其他字段（event:/id:/retry:/注释）忽略。
    }
    let 数据 = 数据.trim_end_matches('\n').to_string();
    if 数据.is_empty() {
        return None;
    }
    if 数据.trim() == "[DONE]" {
        return Some(SseEvent::Done);
    }
    // 解析 OpenAI 兼容 JSON：choices[0].delta.content
    let 值: serde_json::Value = serde_json::from_str(&数据).ok()?;
    let 增量 = 值
        .get("choices")?
        .get(0)?
        .get("delta")?
        .get("content")?
        .as_str()?;
    Some(SseEvent::Delta(增量.to_string()))
}

/// 请求错误包装：HTTP 状态码错误（reqwest::Error 无法外部构造，用状态码标记）
/// 与传输层错误（reqwest::Error 本体）两类。
#[derive(Debug)]
pub enum 请求错误 {
    /// 服务端返回非 2xx（携带状态码）。
    Http(u16),
    /// 传输层错误（连接/超时/流中断等）。
    Transport(reqwest::Error),
}

impl 请求错误 {
    /// 是否值得自动重试（5xx/网络/超时；4xx 不重试）。
    pub fn 可重试(&self) -> bool {
        match self {
            请求错误::Http(码) => (500..600).contains(码),
            请求错误::Transport(e) => e.is_timeout() || e.is_connect(),
        }
    }

    /// 映射为中文 BridgeError。
    pub fn 映射(&self) -> BridgeError {
        match self {
            请求错误::Http(码) => match 码 {
                401 | 403 => BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "大模型服务拒绝了请求：API 密钥无效或无权限，请在设置中重新保存密钥后再试",
                ),
                404 => BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "大模型服务地址或模型名不存在（404），请检查 base URL 与模型名称",
                ),
                429 => BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    "大模型服务请求过于频繁（429），请稍后重试",
                ),
                码 if (500..600).contains(码) => BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    format!("大模型服务内部错误（{码}），已自动重试"),
                ),
                码 => BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    format!("大模型服务返回错误（HTTP {码}）"),
                ),
            },
            请求错误::Transport(e) => {
                if e.is_timeout() {
                    BridgeError::new(
                        JobErrorCode::Llm.to_string(),
                        "大模型服务响应超时（60 秒），请检查网络或服务负载",
                    )
                } else if e.is_connect() {
                    BridgeError::new(
                        LLM_UNAVAILABLE_CODE,
                        "无法连接大模型服务，请检查 base URL 与网络（服务未启用或不可达）",
                    )
                } else {
                    BridgeError::new(
                        JobErrorCode::Llm.to_string(),
                        format!("大模型请求失败：{e}"),
                    )
                }
            }
        }
    }
}

/// 构建 chat/completions 请求体（stream: true）。
fn 请求体(请求: &ChatRequest, _api_key: &str) -> Result<serde_json::Value, BridgeError> {
    if 请求.model.trim().is_empty() {
        return Err(BridgeError::new(
            LLM_UNAVAILABLE_CODE,
            "未配置模型名称，请在设置中填写",
        ));
    }
    let mut 体 = serde_json::json!({
        "model": 请求.model,
        "messages": 请求.messages.iter().map(|m| serde_json::json!({
            "role": m.role,
            "content": m.content,
        })).collect::<Vec<_>>(),
        "temperature": 请求.temperature,
        "stream": true,
    });
    // DeepSeek 联网工具：声明后模型自主决定是否搜索（tool_choice 不能指定，否则 400）。
    if 请求.web_search {
        体["tools"] = serde_json::json!([
            {"type": "deepseek_web_search"},
            {"type": "deepseek_read_url"},
        ]);
    }
    Ok(体)
}

/// 发送流式对话请求：增量文本经 `on_delta` 回调转发，返回完整输出。
///
/// - 5xx/网络错误自动重试一次；4xx 直接报错；
/// - `on_delta` 在解析线程内同步调用（调用方负责事件发射）。
pub async fn chat_stream(
    base_url: &str,
    api_key: &str,
    请求: &ChatRequest,
    mut on_delta: impl FnMut(&str) + Send,
) -> Result<String, BridgeError> {
    if base_url.trim().is_empty() {
        return Err(BridgeError::new(
            LLM_UNAVAILABLE_CODE,
            "未配置大模型服务地址（base URL），请在设置中填写",
        ));
    }
    let url = format!("{}/chat/completions", base_url.trim().trim_end_matches('/'));
    let 客户端 = reqwest::Client::builder()
        .timeout(请求超时)
        .build()
        .map_err(|e| BridgeError::new(JobErrorCode::Llm.to_string(), format!("无法创建 HTTP 客户端：{e}")))?;
    let 请求体值 = 请求体(请求, api_key)?;

    let mut 最后错误: Option<BridgeError> = None;
    for 尝试 in 0..=(重试次数) {
        if 尝试 > 0 {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        match 单次请求(&客户端, &url, api_key, &请求体值, &mut on_delta).await {
            Ok(输出) => return Ok(输出),
            Err(错误) => {
                if 错误.可重试() && 尝试 < 重试次数 {
                    最后错误 = Some(错误.映射());
                    continue;
                }
                return Err(错误.映射());
            }
        }
    }
    Err(最后错误.unwrap_or_else(|| {
        BridgeError::new(JobErrorCode::Llm.to_string(), "大模型请求失败")
    }))
}

/// 单次流式请求：返回完整输出或 请求错误。
async fn 单次请求(
    客户端: &reqwest::Client,
    url: &str,
    api_key: &str,
    请求体值: &serde_json::Value,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<String, 请求错误> {
    let mut 请求 = 客户端
        .post(url)
        .header("Content-Type", "application/json");
    if !api_key.is_empty() {
        请求 = 请求.bearer_auth(api_key);
    }
    let 响应 = 请求
        .json(请求体值)
        .send()
        .await
        .map_err(请求错误::Transport)?;
    let 状态码 = 响应.status().as_u16();
    if !响应.status().is_success() {
        // 读取错误体后丢弃（不回显密钥）。
        let 错误体 = 响应.text().await.unwrap_or_default();
        let _ = 错误体;
        return Err(请求错误::Http(状态码));
    }

    let mut 流 = 响应.bytes_stream();
    let mut 解析器 = SseParser::default();
    let mut 完整 = String::new();
    use futures::StreamExt;
    while let Some(块结果) = 流.next().await {
        let 块 = 块结果.map_err(请求错误::Transport)?;
        for 事件 in 解析器.push(&块) {
            match 事件 {
                SseEvent::Delta(增量) => {
                    完整.push_str(&增量);
                    on_delta(&增量);
                }
                SseEvent::Done => return Ok(完整),
            }
        }
    }
    Ok(完整)
}

/// 连通性测试：发一条最小请求（"ping"），返回延迟与模型自报名。
pub async fn test_connection(
    base_url: &str,
    api_key: &str,
    model: &str,
) -> Result<(u64, String), BridgeError> {
    let 开始 = Instant::now();
    let 请求 = ChatRequest {
        model: model.to_string(),
        messages: vec![
            ChatMessage::system("你是连通性测试助手。只回复一个字： pong"),
            ChatMessage::user("ping"),
        ],
        temperature: 0.0,
        web_search: false,
    };
    let mut 丢弃 = |_: &str| {};
    let 输出 = chat_stream(base_url, api_key, &请求, &mut 丢弃).await?;
    let 延迟 = 开始.elapsed().as_millis() as u64;
    Ok((延迟, 输出.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /* ---------- SSE 解析 ---------- */

    #[test]
    fn sse_完整事件_解析出增量文本() {
        let mut 解析器 = SseParser::default();
        let 块 = "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n".as_bytes();
        let 事件 = 解析器.push(块);
        assert_eq!(事件, vec![SseEvent::Delta("你好".to_string())]);
    }

    #[test]
    fn sse_半包_缓存到下一块() {
        let mut 解析器 = SseParser::default();
        // 第一块：不完整（无空行边界）
        let 事件1 = 解析器.push("data: {\"choices\":[{\"delta\":{\"content\":\"你\"}}]}".as_bytes());
        assert!(事件1.is_empty(), "无边界不应产出事件");
        // 第二块：补齐边界
        let 事件2 = 解析器.push("\n\n".as_bytes());
        assert_eq!(事件2, vec![SseEvent::Delta("你".to_string())]);
    }

    #[test]
    fn sse_多事件_按序解析() {
        let mut 解析器 = SseParser::default();
        let 块 = "data: {\"choices\":[{\"delta\":{\"content\":\"A\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"B\"}}]}\n\n".as_bytes();
        let 事件 = 解析器.push(块);
        assert_eq!(
            事件,
            vec![
                SseEvent::Delta("A".to_string()),
                SseEvent::Delta("B".to_string()),
            ]
        );
    }

    #[test]
    fn sse_done标记_结束流() {
        let mut 解析器 = SseParser::default();
        let 块 = "data: {\"choices\":[{\"delta\":{\"content\":\"X\"}}]}\n\ndata: [DONE]\n\n".as_bytes();
        let 事件 = 解析器.push(块);
        assert_eq!(事件.len(), 2);
        assert_eq!(事件[0], SseEvent::Delta("X".to_string()));
        assert_eq!(事件[1], SseEvent::Done);
    }

    #[test]
    fn sse_跨块拆分的事件_正确拼接() {
        let mut 解析器 = SseParser::default();
        // 一个事件被拆成三块
        assert!(解析器.push("data: {\"choi".as_bytes()).is_empty());
        assert!(解析器.push("ces\":[{\"delta\":{\"content\":\"跨块\"}}]}".as_bytes()).is_empty());
        let 事件 = 解析器.push("\n\n".as_bytes());
        assert_eq!(事件, vec![SseEvent::Delta("跨块".to_string())]);
    }

    #[test]
    fn sse_非json数据行_静默跳过() {
        let mut 解析器 = SseParser::default();
        let 块 = "event: message\ndata: not-json\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"OK\"}}]}\n\n".as_bytes();
        let 事件 = 解析器.push(块);
        assert_eq!(事件, vec![SseEvent::Delta("OK".to_string())]);
    }

    #[test]
    fn sse_crlf边界_正确识别() {
        let mut 解析器 = SseParser::default();
        let 块 = "data: {\"choices\":[{\"delta\":{\"content\":\"CRLF\"}}]}\r\n\r\n".as_bytes();
        let 事件 = 解析器.push(块);
        assert_eq!(事件, vec![SseEvent::Delta("CRLF".to_string())]);
    }

    /* ---------- 错误码映射 ---------- */

    #[test]
    fn 请求体_包含stream与model() {
        let 请求 = ChatRequest {
            model: "gpt-4o-mini".into(),
            messages: vec![ChatMessage::user("hi")],
            temperature: 0.3,
            web_search: false,
        };
        let 值 = 请求体(&请求, "sk-test").unwrap();
        assert_eq!(值["model"], "gpt-4o-mini");
        assert_eq!(值["stream"], true);
        assert_eq!(值["messages"][0]["role"], "user");
        assert_eq!(值["temperature"], 0.3);
        assert!(值.get("tools").is_none(), "未开启联网时不应带 tools");
    }

    #[test]
    fn 请求体_开启联网搜索时声明deepseek工具() {
        let 请求 = ChatRequest {
            model: "deepseek-flash".into(),
            messages: vec![ChatMessage::user("hi")],
            temperature: 0.1,
            web_search: true,
        };
        let 值 = 请求体(&请求, "sk-test").unwrap();
        let tools = 值["tools"].as_array().expect("应声明 tools");
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["type"], "deepseek_web_search");
        assert_eq!(tools[1]["type"], "deepseek_read_url");
    }

    #[test]
    fn 请求体_模型名为空报不可用() {
        let 请求 = ChatRequest {
            model: "  ".into(),
            messages: vec![],
            temperature: 0.3,
            web_search: false,
        };
        let 错误 = 请求体(&请求, "").unwrap_err();
        assert_eq!(错误.code, LLM_UNAVAILABLE_CODE);
    }
}
