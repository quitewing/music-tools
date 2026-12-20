//! 共享领域数据结构（架构文档 §4，T0.2 落地）。
//!
//! 所有结构体与 `frontend/src/api/types.ts` 同构：Rust 侧统一
//! `#[serde(rename_all = "camelCase")]`，序列化后字段名与 TS 一致。
//! 新增字段时必须两侧同步修改，并补充/更新本文件底部的往返测试。

use serde::{Deserialize, Serialize};

/// 曲目来源标记：CUE 解析 / 静音分轨 / 大模型推断 / 手动添加。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackSource {
    Cue,
    Silence,
    Llm,
    Manual,
}

/// 曲目（1 起始序号；`side` 为封面 A/B 面分配，可选）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub index: u32,
    pub title: String,
    pub start_sec: f64,
    pub duration_sec: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    pub source: TrackSource,
}

/// 音频文件探测结果（仅读头部元数据；失败时 ok=false 并带原因）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioProbe {
    pub path: String,
    pub format: String,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub channels: u16,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 导入一个文件夹/多选文件后的素材清单（探测失败项也在 audios 中）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub folder: String,
    pub audios: Vec<AudioProbe>,
    pub cue_files: Vec<String>,
    pub images: Vec<String>,
    pub others: Vec<String>,
}

/// 静音分轨参数。
/// 阈值/最短静音/块长沿用架构文档 §4；最短曲目为开发计划 T2.1 要求的
/// 第 4 个可调参数（带默认值，T2.2 参数弹窗会暴露给用户）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SilenceParams {
    pub threshold_db: f64,
    pub min_silence_sec: f64,
    pub chunk_sec: f64,
    #[serde(default = "default_min_track_sec")]
    pub min_track_sec: f64,
}

impl Default for SilenceParams {
    fn default() -> Self {
        Self {
            threshold_db: -40.0,
            min_silence_sec: 2.0,
            chunk_sec: 1.0,
            min_track_sec: 10.0,
        }
    }
}

fn default_min_track_sec() -> f64 {
    10.0
}

/// 歌单结果（CUE 解析 / 静音分轨共用），warnings 面向用户提示。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackListResult {
    pub tracks: Vec<Track>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    pub total_duration_sec: f64,
    pub warnings: Vec<String>,
    /// 静音分轨检测结果（仅 source=silence 的歌单有值）：达标静音段列表，
    /// 供前端时间轴可视化；CUE 解析结果为 None。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub silence: Option<Vec<SilenceSegment>>,
}

/// 检测到的静音段（秒）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SilenceSegment {
    pub start_sec: f64,
    pub end_sec: f64,
}

/// 封面图片裁剪参数。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverCrop {
    pub offset_x: f64,
    pub offset_y: f64,
    pub scale: f64,
}

/// 封面元素（按版面，尺寸单位一律为 mm）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CoverElement {
    Image {
        src: String,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        crop: CoverCrop,
    },
    Text {
        text: String,
        x: f64,
        y: f64,
        /// 字体族名。兼容旧数据：早期 project.json 存的是 snake_case
        /// （alias 供反序列化；序列化经 rename 始终输出 camelCase）。
        #[serde(alias = "font_family", rename = "fontFamily")]
        font_family: String,
        #[serde(alias = "font_size_mm", rename = "fontSizeMm")]
        font_size_mm: f64,
        color: String,
        align: String,
        #[serde(alias = "max_width_mm", rename = "maxWidthMm")]
        max_width_mm: f64,
        #[serde(alias = "auto_wrap", rename = "autoWrap")]
        auto_wrap: bool,
        /// 旋转角度（度，顺时针；-90 = 竖排自上而下，书脊常用）。缺省不旋转。
        #[serde(skip_serializing_if = "Option::is_none", default)]
        rotate: Option<f64>,
    },
    Divider {
        x: f64,
        y: f64,
        length_mm: f64,
        thickness_mm: f64,
    },
}

/// 单个版面（正面/背面/脊）的尺寸与元素列表。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverFace {
    pub w_mm: f64,
    pub h_mm: f64,
    pub elements: Vec<CoverElement>,
}

/// 自定义尺寸（template = "custom" 时使用）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeMm {
    pub width: f64,
    pub height: f64,
}

/// 封面布局：封面设计的唯一事实源，预览与导出共用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverLayout {
    pub template: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_size_mm: Option<SizeMm>,
    /// 自定义尺寸下三面的各自宽度（正面/内折页/书脊，mm）。
    /// customSizeMm 只存总宽，无法还原三面拆分；此字段让尺寸面板
    /// 重进页面时精确回显用户输入值（jcard 模板为 None）。
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub custom_face_widths_mm: Option<FaceWidthsMm>,
    pub bleed_mm: f64,
    pub show_marks: bool,
    pub faces: CoverFaces,
}

/// 自定义尺寸的三面宽度（mm）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceWidthsMm {
    pub front: f64,
    pub back: f64,
    pub spine: f64,
}

/// 封面三个版面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverFaces {
    pub front: CoverFace,
    pub back: CoverFace,
    pub spine: CoverFace,
}

/// 导出选项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: String,
    pub dpi: u32,
    pub include_marks: bool,
    pub output_path: String,
}

/// 导出结果（warnings 如低分辨率源图警告）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub pixel_width: u32,
    pub pixel_height: u32,
    /// 输出文件大小（字节）；导出结果卡展示用（T3.2）。
    pub file_size_bytes: u64,
    pub warnings: Vec<String>,
}

/// 大模型配置段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmConfig {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub temperature: f64,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            model: String::new(),
            temperature: 0.3,
        }
    }
}

/// 导出默认值段。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultsConfig {
    pub export_dpi: u32,
    pub jpg_quality: u8,
}

impl Default for DefaultsConfig {
    fn default() -> Self {
        Self {
            export_dpi: 300,
            jpg_quality: 92,
        }
    }
}

/// 应用配置（config.json，不含任何密钥）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub llm: LlmConfig,
    pub defaults: DefaultsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig::default(),
            defaults: DefaultsConfig::default(),
        }
    }
}

/// 静音检测进度（job://progress 中 kind = "silence" 的载荷）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SilenceProgress {
    pub current_sec: f64,
    pub total_sec: f64,
    pub found_splits: u32,
}

/// 长任务进度事件载荷（job://progress，架构文档 §5.2）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgressPayload {
    pub job_id: String,
    pub kind: String,
    pub progress: f64,
    pub message: Option<String>,
}

/// 任务完成事件载荷（job://done，result 为 command 返回值的 JSON）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDonePayload {
    pub job_id: String,
    pub result: serde_json::Value,
}

/// 任务失败/取消事件载荷（job://error）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobErrorPayload {
    pub job_id: String,
    pub error: BridgeError,
}

/// 长任务统一错误码（前端 BridgeError.code 与之对应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobErrorCode {
    Cancelled,
    Io,
    Audio,
    Config,
    Llm,
    Export,
    Unknown,
}

/// LLM 不可用（未启用/未配置/服务不可达）的统一错误码（FR5 降级）。
pub const LLM_UNAVAILABLE_CODE: &str = "llm_unavailable";

impl std::fmt::Display for JobErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            JobErrorCode::Cancelled => "cancelled",
            JobErrorCode::Io => "io",
            JobErrorCode::Audio => "audio",
            JobErrorCode::Config => "config",
            JobErrorCode::Llm => "llm",
            JobErrorCode::Export => "export",
            JobErrorCode::Unknown => "unknown",
        };
        f.write_str(s)
    }
}

/// LLM 流式 token 事件载荷（llm://token）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmTokenEvent {
    pub request_id: String,
    pub delta: String,
}

/// LLM 请求完成事件载荷（llm://done）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmDoneEvent {
    pub request_id: String,
    /// 模型完整输出（最终 JSON 字符串或文本）。
    pub content: String,
}

/// LLM 请求失败事件载荷（llm://error）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmErrorEvent {
    pub request_id: String,
    pub error: BridgeError,
}

/// 连通性测试结果（test_llm_connection 返回值）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmConnectionTest {
    pub ok: bool,
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_info: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 结构化错误（跨 IPC 边界统一格式，message 必须为中文）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeError {
    pub code: String,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

impl BridgeError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
        }
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for BridgeError {}

/// 长任务样板命令的载荷。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoJobRequest {
    pub steps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_at_step: Option<u32>,
}

/// 长任务样板命令的结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoJobResult {
    pub job_id: String,
    pub steps_done: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 示例 Track 的 JSON 样例：与前端 types.ts 对照的"契约样例"。
    fn track_json() -> serde_json::Value {
        serde_json::json!({
            "id": "t-1",
            "index": 1,
            "title": "梦开始的地方",
            "startSec": 0.0,
            "durationSec": 326.5,
            "side": "A",
            "source": "cue"
        })
    }

    #[test]
    fn track_序列化往返_与契约样例一致() {
        let track = Track {
            id: "t-1".into(),
            index: 1,
            title: "梦开始的地方".into(),
            start_sec: 0.0,
            duration_sec: 326.5,
            side: Some("A".into()),
            source: TrackSource::Cue,
        };
        assert_eq!(serde_json::to_value(&track).unwrap(), track_json());
        let back: Track = serde_json::from_value(serde_json::to_value(&track).unwrap()).unwrap();
        assert_eq!(back, track);
    }

    #[test]
    fn track_side缺省时序列化省略该字段() {
        let track = Track {
            id: "t-2".into(),
            index: 2,
            title: "午后的公园".into(),
            start_sec: 326.5,
            duration_sec: 280.0,
            side: None,
            source: TrackSource::Silence,
        };
        let value = serde_json::to_value(&track).unwrap();
        assert!(value.get("side").is_none());
        // 反序列化时 side 缺失 → None
        let back: Track = serde_json::from_value(value).unwrap();
        assert_eq!(back, track);
        assert_eq!(back.source, TrackSource::Silence);
    }

    #[test]
    fn audio_probe_往返_error缺省省略() {
        let probe = AudioProbe {
            path: "/tmp/a.wav".into(),
            format: "wav".into(),
            duration_sec: 3260.4,
            sample_rate: 44100,
            channels: 2,
            ok: true,
            error: None,
        };
        let value = serde_json::to_value(&probe).unwrap();
        assert_eq!(value["sampleRate"], 44100);
        assert!(value.get("error").is_none());
        let back: AudioProbe = serde_json::from_value(value).unwrap();
        assert_eq!(back, probe);
    }

    #[test]
    fn import_result_往返() {
        let result = ImportResult {
            folder: "/tmp/album".into(),
            audios: vec![],
            cue_files: vec!["/tmp/album/a.cue".into()],
            images: vec!["/tmp/proj/assets/cover.jpg".into()],
            others: vec![".DS_Store".into()],
        };
        let back: ImportResult =
            serde_json::from_value(serde_json::to_value(&result).unwrap()).unwrap();
        assert_eq!(back, result);
    }

    #[test]
    fn track_list_result_往返_可选字段缺省() {
        let result = TrackListResult {
            tracks: vec![],
            album_title: None,
            artist: None,
            total_duration_sec: 0.0,
            warnings: vec!["末曲时长为推算值".into()],
            silence: None,
        };
        let value = serde_json::to_value(&result).unwrap();
        assert!(value.get("albumTitle").is_none());
        assert!(value.get("artist").is_none());
        let back: TrackListResult = serde_json::from_value(value).unwrap();
        assert_eq!(back, result);
    }

    #[test]
    fn cover_layout_带标签联合往返() {
        let layout = CoverLayout {
            template: "jcard".into(),
            custom_size_mm: None,
            custom_face_widths_mm: None,
            bleed_mm: 3.0,
            show_marks: true,
            faces: CoverFaces {
                front: CoverFace {
                    w_mm: 122.0,
                    h_mm: 122.0,
                    elements: vec![
                        CoverElement::Image {
                            src: "cover.jpg".into(),
                            x: 0.0,
                            y: 0.0,
                            w: 122.0,
                            h: 122.0,
                            crop: CoverCrop {
                                offset_x: 0.0,
                                offset_y: 0.0,
                                scale: 1.0,
                            },
                        },
                        CoverElement::Text {
                            text: "梦开始的地方".into(),
                            x: 10.0,
                            y: 100.0,
                            font_family: "PingFang SC".into(),
                            font_size_mm: 8.0,
                            color: "#111111".into(),
                            align: "center".into(),
                            max_width_mm: 100.0,
                            auto_wrap: true,
                            rotate: None,
                        },
                        CoverElement::Divider {
                            x: 5.0,
                            y: 95.0,
                            length_mm: 112.0,
                            thickness_mm: 0.3,
                        },
                    ],
                },
                back: CoverFace {
                    w_mm: 122.0,
                    h_mm: 122.0,
                    elements: vec![],
                },
                spine: CoverFace {
                    w_mm: 12.0,
                    h_mm: 122.0,
                    elements: vec![],
                },
            },
        };
        let value = serde_json::to_value(&layout).unwrap();
        assert_eq!(value["faces"]["front"]["elements"][0]["kind"], "image");
        assert_eq!(value["faces"]["front"]["elements"][1]["kind"], "text");
        assert_eq!(value["faces"]["front"]["elements"][2]["kind"], "divider");
        let back: CoverLayout = serde_json::from_value(value).unwrap();
        assert_eq!(back, layout);
    }

    #[test]
    fn export_相关结构往返() {
        let options = ExportOptions {
            format: "pdf".into(),
            dpi: 300,
            include_marks: true,
            output_path: "/tmp/out.pdf".into(),
        };
        let result = ExportResult {
            path: "/tmp/out.pdf".into(),
            pixel_width: 3056,
            pixel_height: 1512,
            file_size_bytes: 12345,
            warnings: vec![],
        };
        let back_o: ExportOptions =
            serde_json::from_value(serde_json::to_value(&options).unwrap()).unwrap();
        let back_r: ExportResult =
            serde_json::from_value(serde_json::to_value(&result).unwrap()).unwrap();
        assert_eq!(back_o, options);
        assert_eq!(back_r, result);
    }

    #[test]
    fn app_config_往返_与默认值() {
        let config = AppConfig {
            llm: LlmConfig {
                enabled: true,
                base_url: "https://api.example.com/v1".into(),
                model: "gpt-4o-mini".into(),
                temperature: 0.2,
            },
            defaults: DefaultsConfig::default(),
        };
        let value = serde_json::to_value(&config).unwrap();
        assert_eq!(value["llm"]["baseUrl"], "https://api.example.com/v1");
        assert_eq!(value["defaults"]["exportDpi"], 300);
        let back: AppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(back, config);
        // 默认配置可序列化且 llm.enabled = false（FR5 降级）
        let default = AppConfig::default();
        assert!(!default.llm.enabled);
    }

    #[test]
    fn 事件与错误载荷往返() {
        let progress = JobProgressPayload {
            job_id: "j-1".into(),
            kind: "demo".into(),
            progress: 0.5,
            message: None,
        };
        let done = JobDonePayload {
            job_id: "j-1".into(),
            result: serde_json::json!({ "stepsDone": 4 }),
        };
        let error = JobErrorPayload {
            job_id: "j-1".into(),
            error: BridgeError {
                code: JobErrorCode::Cancelled.to_string().into(),
                message: "任务已取消".into(),
                details: None,
            },
        };
        for payload in [
            serde_json::to_value(&progress).unwrap(),
            serde_json::to_value(&done).unwrap(),
            serde_json::to_value(&error).unwrap(),
        ] {
            let round: serde_json::Value = serde_json::from_str(&payload.to_string()).unwrap();
            assert_eq!(round, payload);
        }
        assert_eq!(progress.job_id, "j-1");
        assert_eq!(JobErrorCode::Cancelled.to_string(), "cancelled");
    }
}

#[cfg(test)]
mod 旧数据兼容测试 {
    use super::*;

    /// 回归：早期 project.json 里文本元素存的是 snake_case 字段名
    /// （font_family/font_size_mm/max_width_mm/auto_wrap），反序列化必须兼容，
    /// 否则前端收到的元素缺 fontSizeMm → 属性面板不显示字号/字体选项。
    #[test]
    fn 旧snake_case文本元素_反序列化兼容() {
        let json = r##"{
            "kind": "text",
            "text": "测试",
            "x": 1.0, "y": 2.0,
            "font_family": "Noto Sans SC",
            "font_size_mm": 7.0,
            "color": "#111111",
            "align": "center",
            "max_width_mm": 50.0,
            "auto_wrap": true
        }"##;
        let element: CoverElement = serde_json::from_str(json).unwrap();
        // 序列化输出必须是 camelCase（前端契约）
        let value = serde_json::to_value(&element).unwrap();
        assert!(
            value.get("fontSizeMm").is_some(),
            "序列化应为 camelCase：{value}"
        );
        assert!(value.get("font_size_mm").is_none());
        match element {
            CoverElement::Text { font_family, font_size_mm, max_width_mm, auto_wrap, .. } => {
                assert_eq!(font_family, "Noto Sans SC");
                assert_eq!(font_size_mm, 7.0);
                assert_eq!(max_width_mm, 50.0);
                assert!(auto_wrap);
            }
            _ => panic!("应为文本元素"),
        }
    }
}
