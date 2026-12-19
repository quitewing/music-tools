//! 提示词模板（T2.3 基础 + T2.4/T2.5 场景）：系统模板 + 用户数据，要求 JSON 输出。
//!
//! 四场景（架构 §3.4）：
//! - `track-infer`：无 CUE 时按专辑信息推断曲目名列表；
//! - `track-clean`：清理曲名杂质（来源网站后缀/多余括号）；
//! - `cover-advise`：封面布局建议（T2.5）；
//! - `sides-split`：A/B 面拆分建议（T2.5）。

use serde_json::json;

use crate::llm::client::ChatMessage;

/// 渲染 track-infer 场景消息（系统模板 + 用户数据 JSON）。
/// 输入：歌手/专辑名/年份/曲目数线索；输出要求：JSON 字符串数组。
pub fn track_infer(
    歌手: &str,
    专辑名: &str,
    年份: Option<&str>,
    文件名: Option<&str>,
    时间轴: &[f64],
) -> Vec<ChatMessage> {
    let 系统 = r#"你是一个音乐专辑资料助手。根据用户提供的专辑信息与静音分轨时间轴，推断这张专辑的曲目名称列表。
要求：
1. 只输出 JSON，不要任何解释文字或 markdown 代码围栏；
2. 输出格式为字符串数组，例如 ["曲目一", "曲目二"]；
3. 数组长度必须与时间轴条目数一致（每个切分段一首）；
4. 文件名中通常包含歌手、专辑名与年份，请优先利用这些线索确认你在回忆的是哪张专辑；
5. 如果你记得这张专辑的部分曲目，请把记得的填进去、不记得的用空字符串 "" 占位；即使只记得少数几首也请尽量填写，不要整体留空；
6. 严禁编造：不要用其他专辑、同名歌手其他作品或网络常见曲名凑数；占位符 "" 比错误曲名好得多；
7. 如果开启了联网搜索，请优先用搜索结果核实专辑曲目表（歌手+专辑名+年份通常能搜到唱片资料页），以搜索结果为准；搜索结果与你的记忆冲突时，相信搜索结果。"#;
    let 数据 = json!({
        "artist": 歌手,
        "album": 专辑名,
        "year": 年份,
        "fileName": 文件名,
        "trackStartsSec": 时间轴,
    });
    vec![
        ChatMessage::system(系统),
        ChatMessage::user(format!("请推断曲目列表：{数据}")),
    ]
}

/// 渲染 track-clean 场景消息（系统模板 + 原始曲名列表）。
/// 输出要求：JSON 对象 {"titles": ["清理后曲名", ...]}，与输入一一对应。
pub fn track_clean(原始曲名: &[String]) -> Vec<ChatMessage> {
    let 系统 = r#"你是一个曲名清理助手。用户会给出一批歌曲名称，其中可能混有来源网站后缀（如 [xxx.com]、【xxx】）、论坛括注、乱码等杂质。
要求：
1. 只输出 JSON，不要任何解释文字或 markdown 代码围栏；
2. 输出格式为 {"titles": ["清理后曲名1", "清理后曲名2", ...]}，数组长度与输入严格一致、顺序不变；
3. 只去除明显属于来源/噪声的部分，保留正常括注（如"（我还活着）"这类专辑信息）；
4. 若某条本身已干净，原样返回。"#;
    let 数据 = json!({ "titles": 原始曲名 });
    vec![
        ChatMessage::system(系统),
        ChatMessage::user(format!("请清理以下曲名：{数据}")),
    ]
}

/// 渲染 sides-split 场景消息（T2.5）：输入曲目（序号/曲名/时长秒/当前面），
/// 输出 {"sides": {"1": "A", ...}} 映射（键为 1 起始的曲目序号字符串）。
/// 发送内容最小化：纯文本曲目清单，不含音频与封面图本体。
pub fn sides_split(曲目: &[serde_json::Value]) -> Vec<ChatMessage> {
    let 系统 = r#"你是一个磁带 A/B 面拆分顾问。用户给出一批曲目（含时长与当前 A/B 面归属），请把每首曲目分配到 A 面或 B 面。
要求：
1. 只输出 JSON，不要任何解释文字或 markdown 代码围栏；
2. 输出格式为 {"sides": {"1": "A", "2": "B", ...}}，键为曲目序号（字符串），值为 "A" 或 "B"；
3. 每面容量参考约 22 分钟；优先沿用当前归属，仅在当前拆分明显失衡（如某面过长/过短、另一面几乎为空）时调整；
4. 不跨曲拆分（一首曲目只属于一面）；若无法确定，输出与当前归属一致的结果。"#;
    let 数据 = json!({ "tracks": 曲目 });
    vec![
        ChatMessage::system(系统),
        ChatMessage::user(format!("请拆分 A/B 面：{数据}")),
    ]
}

/// 渲染 cover-advise 场景消息（T2.5）：输入脊背文案候选与规格描述，
/// 输出 {"spineText": "..."} 建议（当前仅落地书脊文案一条建议，
/// 元素位置/字号类建议受默认布局生成逻辑约束，后续扩展）。
pub fn cover_advise(歌手: &str, 专辑名: &str, 当前脊背文案: &str, 规格: &str) -> Vec<ChatMessage> {
    let 系统 = r#"你是一个磁带封面排版顾问。根据专辑信息给出实体磁带书脊（spine）上的文案建议。
要求：
1. 只输出 JSON，不要任何解释文字或 markdown 代码围栏；
2. 输出格式为 {"spineText": "建议的书脊文案"}；
3. 实体磁带惯例：专辑名在前、歌手在后，用「 · 」分隔（如「梦开始的地方 · 童安格」）；
4. 文案要简短（脊背很窄），不要加副标题、年份、版权行等额外内容；
5. 若当前文案已符合惯例，原样返回。"#;
    let 数据 = json!({
        "artist": 歌手,
        "album": 专辑名,
        "currentSpineText": 当前脊背文案,
        "template": 规格,
    });
    vec![
        ChatMessage::system(系统),
        ChatMessage::user(format!("请给出书脊文案建议：{数据}")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_infer_模板_含占位替换与json约束() {
        let 消息 = track_infer(
            "童安格",
            "梦开始的地方",
            Some("1989"),
            Some("demo-album.wav"),
            &[0.0, 281.0, 647.0],
        );
        assert_eq!(消息.len(), 2);
        assert_eq!(消息[0].role, "system");
        assert!(消息[0].content.contains("只输出 JSON"));
        assert!(消息[0].content.contains("时间轴条目数一致"));
        assert!(消息[1].content.contains("童安格"));
        assert!(消息[1].content.contains("梦开始的地方"));
        assert!(消息[1].content.contains("1989"));
        assert!(消息[1].content.contains("demo-album.wav"));
        assert!(消息[1].content.contains("281"));
        assert!(消息[1].content.contains("647"));
    }

    #[test]
    fn track_clean_模板_含曲名与json格式约束() {
        let 原始 = vec!["梦开始的地方 [80wusun.com]".to_string(), "耶利亚女郎".to_string()];
        let 消息 = track_clean(&原始);
        assert!(消息[0].content.contains("只输出 JSON"));
        assert!(消息[0].content.contains("\"titles\""));
        assert!(消息[1].content.contains("80wusun.com"));
        assert!(消息[1].content.contains("耶利亚女郎"));
    }

    #[test]
    fn sides_split_模板_含曲目数据与json约束() {
        let 曲目 = vec![
            json!({"index": 1, "title": "梦开始的地方", "durationSec": 281.0, "side": "A"}),
            json!({"index": 2, "title": "跟我来", "durationSec": 366.0, "side": "A"}),
        ];
        let 消息 = sides_split(&曲目);
        assert_eq!(消息.len(), 2);
        assert!(消息[0].content.contains("只输出 JSON"));
        assert!(消息[0].content.contains("\"sides\""));
        assert!(消息[1].content.contains("281"));
        assert!(消息[1].content.contains("跟我来"));
    }

    #[test]
    fn cover_advise_模板_含专辑信息与json约束() {
        let 消息 = cover_advise("童安格", "梦开始的地方", "梦开始的地方 · 童安格", "磁带 J 卡");
        assert!(消息[0].content.contains("只输出 JSON"));
        assert!(消息[0].content.contains("\"spineText\""));
        assert!(消息[1].content.contains("童安格"));
        assert!(消息[1].content.contains("梦开始的地方"));
    }
}
