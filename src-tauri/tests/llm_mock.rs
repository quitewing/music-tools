//! LLM 客户端集成测试（T2.3）：本地 mock HTTP 服务（返回预置 SSE），
//! 验证流式转发顺序与自动重试（首次 500、二次成功）。

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use tape_album_assistant_lib::llm::client::{chat_stream, test_connection, ChatMessage, ChatRequest};

/// 启动一次性 mock HTTP 服务：返回给定响应序列，返回 (base_url, 请求计数)。
fn 启动mock(响应序列: Vec<(&'static str, &'static str)>) -> (String, Arc<AtomicU32>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("mock 监听失败");
    let 地址 = 监听.local_addr().unwrap();
    let 计数 = Arc::new(AtomicU32::new(0));
    let 计数克隆 = 计数.clone();
    let 响应克隆: Vec<(&'static str, &'static str)> = 响应序列.clone();
    std::thread::spawn(move || {
        for (第几次, 流) in 监听.incoming().enumerate() {
            let Ok(mut 流) = 流 else { continue };
            // 读完请求头（简化：读到空行）。
            let mut 缓冲 = [0u8; 4096];
            let _ = 流.read(&mut 缓冲);
            let (状态行, 体) = 响应克隆
                .get(第几次)
                .copied()
                .unwrap_or(("HTTP/1.1 500 Internal Server Error", ""));
            let 响应 = format!(
                "{状态行}\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{体}",
                体.len()
            );
            let _ = 流.write_all(响应.as_bytes());
            let _ = 流.flush();
            计数克隆.fetch_add(1, Ordering::SeqCst);
            if 第几次 + 1 >= 响应克隆.len() {
                break;
            }
        }
    });
    (format!("http://{地址}"), 计数)
}

/// 预置 SSE 响应体：三个增量 + [DONE]。
fn sse体() -> &'static str {
    "data: {\"choices\":[{\"delta\":{\"content\":\"曲\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"目\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"一\"}}]}\n\ndata: [DONE]\n\n"
}

#[tokio::test]
async fn 流式转发_增量按序拼接() {
    let (base, _) = 启动mock(vec![("HTTP/1.1 200 OK", sse体())]);
    let 请求 = ChatRequest {
        model: "mock-model".into(),
        messages: vec![ChatMessage::user("hi")],
        temperature: 0.2,
    };
    let 增量 = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let 增量克隆 = 增量.clone();
    let 输出 = chat_stream(&base, "sk-test", &请求, move |delta| {
        增量克隆.lock().unwrap().push(delta.to_string());
    })
    .await
    .expect("流式请求应成功");
    assert_eq!(输出, "曲目一");
    assert_eq!(*增量.lock().unwrap(), vec!["曲", "目", "一"]);
}

#[tokio::test]
async fn 自动重试_首次500二次成功() {
    let (base, 计数) = 启动mock(vec![
        ("HTTP/1.1 500 Internal Server Error", ""),
        ("HTTP/1.1 200 OK", sse体()),
    ]);
    let 请求 = ChatRequest {
        model: "mock-model".into(),
        messages: vec![ChatMessage::user("hi")],
        temperature: 0.2,
    };
    let 输出 = chat_stream(&base, "sk-test", &请求, |_| {}).await;
    assert!(输出.is_ok(), "二次应成功：{:?}", 输出.err());
    assert_eq!(计数.load(Ordering::SeqCst), 2, "应恰好请求两次");
}

#[tokio::test]
async fn 连通性测试_返回延迟与模型输出() {
    let (base, _) = 启动mock(vec![("HTTP/1.1 200 OK", sse体())]);
    let (延迟, 输出) = test_connection(&base, "sk-test", "mock-model").await.expect("连通性测试应成功");
    assert!(延迟 < 5000, "延迟应远小于超时：{延迟}ms");
    assert_eq!(输出, "曲目一");
}

#[tokio::test]
async fn 连接失败_返回中文错误() {
    // 监听后立即关闭，制造连接拒绝。
    let 监听 = TcpListener::bind("127.0.0.1:0").unwrap();
    let 地址 = 监听.local_addr().unwrap();
    drop(监听);
    let base = format!("http://{地址}");
    let 请求 = ChatRequest {
        model: "m".into(),
        messages: vec![ChatMessage::user("hi")],
        temperature: 0.2,
    };
    let 错误 = chat_stream(&base, "", &请求, |_| {}).await.unwrap_err();
    assert!(!错误.message.is_empty(), "错误信息应为中文非空");
    assert!(
        错误.code == "llm" || 错误.code == "llm_unavailable",
        "错误码应为 llm/llm_unavailable：{}",
        错误.code
    );
}

#[tokio::test]
async fn 未配置地址_返回不可用() {
    let 请求 = ChatRequest {
        model: "m".into(),
        messages: vec![],
        temperature: 0.2,
    };
    let 错误 = chat_stream("", "", &请求, |_| {}).await.unwrap_err();
    assert_eq!(错误.code, "llm_unavailable");
}
