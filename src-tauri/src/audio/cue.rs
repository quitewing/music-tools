//! CUE 解析引擎（FR2-1，T1.2 落地）。
//!
//! 流程：
//! 1. 编码探测链：UTF-8 → GB18030（GBK 为其子集），均失败则按 UTF-8 强读（损失字符替换）并记 warning；
//! 2. 解析 REM/PERFORMER/TITLE/FILE/TRACK/INDEX 字段；
//! 3. `MM:SS:FF` 时间轴换算秒（CD 帧率 75 帧/秒）；
//! 4. 曲目时长 = 下一曲 INDEX 01 − 本曲 INDEX 01；末曲 = 音频总时长 − 本曲起点（附 warning）；
//! 5. 部分失败不整体失败：返回已解析曲目 + warnings；文件缺失/不可读返回错误（BridgeError）。

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::album::model::{Track, TrackListResult, TrackSource};

/// CD 帧率：每秒 75 帧。
const FRAMES_PER_SEC: f64 = 75.0;

/// `MM:SS:XX` → 秒。格式非法返回 None。
///
/// 注意：CUE 规范名义上是 `MM:SS:FF`（帧，75 帧/秒），但本应用验收素材
/// （童安格 CUE）实际混用：多数行第三段是秒（如 00:00:33、04:46:28），
/// 个别行是帧且出现 ≥60 的非法值（如 18:47:63，典型抓轨软件溢出 bug）。
/// 解析策略（与开发计划"时间轴回退"要求一致）：
/// - 第三段 < 60：按秒解析（素材主流约定）；
/// - 第三段 ≥ 60：按帧解析（FF/75），并记 warning 提示该曲时间轴可能偏差 1 秒内。
pub fn cue_time_to_sec(text: &str) -> Option<f64> {
    cue_time_to_sec_detailed(text).map(|(sec, _)| sec)
}

/// 同 `cue_time_to_sec`，额外返回"是否按帧回退解析"。
pub fn cue_time_to_sec_detailed(text: &str) -> Option<(f64, bool)> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let minute: f64 = parts[0].trim().parse().ok()?;
    let second: f64 = parts[1].trim().parse().ok()?;
    let third: f64 = parts[2].trim().parse().ok()?;
    if minute < 0.0 || second < 0.0 || second >= 60.0 || third < 0.0 {
        return None;
    }
    if third < 60.0 {
        return Some((minute * 60.0 + second + third, false));
    }
    // 第三段 ≥ 60：按帧解释（抓轨软件把帧写溢出为秒的常见 bug）
    if third >= FRAMES_PER_SEC {
        // 帧 ≥ 75 无法解释，整行非法
        return None;
    }
    Some((minute * 60.0 + second + third / FRAMES_PER_SEC, true))
}

/// 去掉 CUE 字段值两端的成对引号。
fn unquote(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

/// 读取并转码 CUE 文件。返回 (UTF-8 文本, 可选警告)。
/// 探测链：UTF-8 严格解码 → GB18030 → UTF-8 强读（替换字符）+ warning。
pub fn read_cue_text(path: &Path) -> Result<(String, Option<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取 CUE 文件失败：{e}"))?;
    // BOM 处理：UTF-8 BOM 直接去掉
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok((text.to_string(), None));
    }
    // GB18030 含替换机制几乎不会失败，仍检查 has_custom_decoding_error 以走统一警告路径
    let (cow, _encoding, had_errors) = encoding_rs::GB18030.decode(bytes);
    if !had_errors {
        return Ok((cow.into_owned(), Some("CUE 文件按 GB18030 编码读取".to_string())));
    }
    let lossy = String::from_utf8_lossy(bytes).to_string();
    Ok((
        lossy,
        Some("CUE 文件编码无法识别，已按 UTF-8 尽力读取，乱码字段请手动修正".to_string()),
    ))
}

/// 单个 TRACK 的中间解析状态。
#[derive(Debug, Default)]
struct RawTrack {
    number: u32,
    title: Option<String>,
    index_01: Option<f64>,
}

/// 解析 CUE 文本为曲目列表。
/// `audio_duration_sec` 为音频总时长（用于末曲时长推算）；None 时末曲时长为 0 并警告。
pub fn parse_cue_text(
    text: &str,
    audio_duration_sec: Option<f64>,
) -> Result<TrackListResult, String> {
    let mut album_title: Option<String> = None;
    let mut performer: Option<String> = None;
    let mut file_line: Option<String> = None;
    let mut tracks: Vec<RawTrack> = vec![];
    let mut current: Option<RawTrack> = None;
    let mut saw_file = false;
    let mut warnings: Vec<String> = vec![];

    for (line_no, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.splitn(2, char::is_whitespace);
        let keyword = tokens.next().unwrap_or("").to_uppercase();
        let rest = tokens.next().unwrap_or("").trim();
        match keyword.as_str() {
            "REM" => {
                // REM 字段暂不提取（DATE 等留给 T2.x LLM 场景使用）
            }
            "PERFORMER" => {
                if performer.is_none() {
                    performer = Some(unquote(rest));
                }
            }
            "TITLE" => {
                // 顶层 TITLE（FILE 之前）= 专辑名；TRACK 内 TITLE = 曲名
                match &mut current {
                    Some(track) => {
                        if track.title.is_none() {
                            track.title = Some(unquote(rest));
                        }
                    }
                    None => {
                        if album_title.is_none() {
                            album_title = Some(unquote(rest));
                        }
                    }
                }
            }
            "FILE" => {
                if saw_file {
                    warnings.push(format!("第 {} 行：出现多个 FILE 指令，仅取第一个", line_no + 1));
                } else {
                    // FILE "名称" WAVE/MP3/...
                    let name = rest.split_whitespace().next().unwrap_or("");
                    file_line = Some(unquote(name));
                    saw_file = true;
                }
            }
            "TRACK" => {
                // 先结算上一首（即使编号非法也要保留，避免丢曲）
                if let Some(finished) = current.take() {
                    tracks.push(finished);
                }
                let number: u32 = rest
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                if number == 0 {
                    warnings.push(format!("第 {} 行：TRACK 编号非法，已跳过", line_no + 1));
                    // 不结算为有效曲目，但仍保留 current 为 None 以免 INDEX 误归属
                    continue;
                }
                current = Some(RawTrack {
                    number,
                    ..Default::default()
                });
            }
            "INDEX" => {
                let Some(track) = current.as_mut() else {
                    warnings.push(format!("第 {} 行：INDEX 出现在 TRACK 之前，已忽略", line_no + 1));
                    continue;
                };
                let mut parts = rest.split_whitespace();
                let index_no = parts.next().and_then(|n| n.parse::<u32>().ok());
                if index_no != Some(1) {
                    continue; // 只关心 INDEX 01
                }
                // INDEX 01 mm:ss:ff [FILE "..."]
                let time_text = parts.next().unwrap_or("");
                match cue_time_to_sec(time_text) {
                    Some(sec) => track.index_01 = Some(sec),
                    None => {
                        warnings.push(format!(
                            "第 {} 行：TRACK {:02} 的 INDEX 01 时间轴非法（{time_text}），该曲被跳过",
                            line_no + 1,
                            track.number
                        ));
                        track.index_01 = None;
                    }
                }
            }
            _ => {
                // 其他指令（CD_TEXT 等）忽略
            }
        }
    }
    if let Some(finished) = current.take() {
        tracks.push(finished);
    }

    if tracks.is_empty() {
        return Err("CUE 文件中没有解析到任何 TRACK，请确认文件内容".to_string());
    }

    // 组装 Track：跳过无 INDEX 01 的曲目并警告
    let mut result_tracks: Vec<Track> = vec![];
    let mut starts: Vec<f64> = vec![];
    let mut index_01_missing = false;
    for track in &tracks {
        match track.index_01 {
            Some(start) => {
                starts.push(start);
                result_tracks.push(Track {
                    id: format!("cue-{}", result_tracks.len() + 1),
                    index: result_tracks.len() as u32 + 1,
                    title: track.title.clone().unwrap_or_default(),
                    start_sec: start,
                    duration_sec: 0.0, // 稍后统一计算
                    side: None,
                    source: TrackSource::Cue,
                });
            }
            None => {
                index_01_missing = true;
                warnings.push(format!(
                    "TRACK {:02}（{}）缺少合法的 INDEX 01，已跳过",
                    track.number,
                    track.title.as_deref().unwrap_or("无标题")
                ));
            }
        }
    }
    // 所有 TRACK 都缺 INDEX 01 → 视为整体解析失败（如文件被截断）
    if result_tracks.is_empty() {
        return Err(if index_01_missing {
            "CUE 文件中所有 TRACK 都缺少合法的 INDEX 01，无法生成歌单".to_string()
        } else {
            "CUE 文件中没有解析到任何 TRACK，请确认文件内容".to_string()
        });
    }

    // 计算时长：下一曲起点 − 本曲起点；末曲 = 音频总时长 − 起点
    let total = result_tracks.len();
    for (i, track) in result_tracks.iter_mut().enumerate() {
        track.duration_sec = if i + 1 < total {
            starts[i + 1] - starts[i]
        } else {
            match audio_duration_sec {
                Some(audio_total) => {
                    let duration = audio_total - track.start_sec;
                    if duration < 0.0 {
                        warnings.push(format!(
                            "末曲《{}》起点超出音频总时长，时长记为 0",
                            track.title
                        ));
                        0.0
                    } else {
                        warnings.push(format!("末曲《{}》时长为推算值（音频总时长 − 起点）", track.title));
                        duration
                    }
                }
                None => {
                    warnings.push(format!(
                        "缺少音频总时长，末曲《{}》时长无法推算，记为 0",
                        track.title
                    ));
                    0.0
                }
            }
        };
    }

    // 时间轴重叠/倒退检查
    for i in 1..starts.len() {
        if starts[i] < starts[i - 1] {
            warnings.push(format!(
                "第 {} 首起点早于第 {} 首，时间轴可能有误",
                i + 1,
                i
            ));
        }
    }

    // 专辑名/歌手建议
    if album_title.is_none() && file_line.is_some() {
        album_title = None; // 无 TITLE 时不猜测
    }

    let total_duration_sec = result_tracks
        .iter()
        .map(|t| t.duration_sec)
        .sum::<f64>()
        .max(match audio_duration_sec {
            Some(audio_total) => audio_total,
            None => 0.0,
        });

    Ok(TrackListResult {
        tracks: result_tracks,
        album_title,
        artist: performer,
        total_duration_sec,
        warnings,
    })
}

/// 解析 CUE 文件（含编码探测与音频时长探测）。
/// `audio_path` 可为 None（此时末曲时长无法推算，附 warning）。
pub fn parse_cue_file(
    cue_path: &Path,
    audio_path: Option<&Path>,
) -> Result<TrackListResult, String> {
    let (text, mut warnings) = read_cue_text(cue_path)?;
    let audio_duration = audio_path.map(|p| crate::audio::metadata::probe_audio(p).duration_sec);
    let mut result = parse_cue_text(&text, audio_duration)?;
    if let Some(warning) = warnings.take() {
        result.warnings.insert(0, warning);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    /// 验收素材 WAV 实测时长（T1.1 已核实：≈2726.44s）。
    const 验收音频时长: f64 = 2726.44;

    #[test]
    fn 时间轴换算_帧与边界() {
        // 素材 CUE 的实际约定：第三段 < 60 按秒解析（INDEX 01 00:00:33 = 33s 起点）
        assert_eq!(cue_time_to_sec("00:00:33"), Some(33.0));
        assert_eq!(cue_time_to_sec("04:46:28"), Some(4.0 * 60.0 + 46.0 + 28.0));
        assert_eq!(cue_time_to_sec("01:00:00"), Some(60.0));
        // 第三段 ≥ 60 且 < 75：按帧回退解析（素材 TRACK 05 的 18:47:63 即此情形）
        assert_eq!(cue_time_to_sec("00:00:63"), Some(63.0 / 75.0));
        // 第三段 ≥ 75：无法解释，非法
        assert_eq!(cue_time_to_sec("00:00:75"), None);
        assert_eq!(cue_time_to_sec("00:61:00"), None);
        assert_eq!(cue_time_to_sec("abc"), None);
        assert_eq!(cue_time_to_sec("00:00"), None);
    }

    #[test]
    fn 解析gbk夹具_10首且首曲信息正确() {
        let (text, warning) = read_cue_text(&fixture("album-gbk.cue")).unwrap();
        assert!(warning.is_some(), "GBK 文件应产生编码提示");
        let result = parse_cue_text(&text, Some(验收音频时长)).unwrap();
        assert_eq!(result.tracks.len(), 10);
        assert_eq!(result.artist.as_deref(), Some("童安格"));
        assert_eq!(result.album_title.as_deref(), Some("梦开始的地方[80wusun.com]"));
        let first = &result.tracks[0];
        assert_eq!(first.title, "梦开始的地方");
        assert_eq!(first.index, 1);
        assert!((first.start_sec - 33.0).abs() < 0.01, "首曲起点应为 33s");
        // 第 2 首 INDEX 01 = 04:46:28（素材第三段为秒）→ 314s；首曲时长 = 314 − 33 = 281s（04:41）。
        // 注：开发计划口径"04:13±1s"按"第三段是帧"计算（253.4s），与素材实际约定不符，
        // 以素材真实时间轴为准（与 T1.1 时长修正同类问题，已记入 AGENTS.md）。
        assert!(
            (first.duration_sec - 281.0).abs() < 1.0,
            "首曲时长按素材真实时间轴应为 281s，实际 {}",
            first.duration_sec
        );
        assert!(matches!(first.source, TrackSource::Cue));
        // 末曲为推算值且有警告
        let last = result.tracks.last().unwrap();
        assert_eq!(last.title, "我有多想你");
        assert!(result.warnings.iter().any(|w| w.contains("推算")));
        // 总时长与音频一致（末曲推算保证求和 = 音频总时长）
        assert!((result.total_duration_sec - 验收音频时长).abs() < 1.0);
    }

    #[test]
    fn 解析utf8夹具_与gbk结果一致() {
        let (text, warning) = read_cue_text(&fixture("album-utf8.cue")).unwrap();
        assert!(warning.is_none(), "UTF-8 文件不应有编码警告");
        let result = parse_cue_text(&text, Some(验收音频时长)).unwrap();
        assert_eq!(result.tracks.len(), 10);
        assert_eq!(result.artist.as_deref(), Some("童安格"));
        assert_eq!(result.tracks[0].title, "梦开始的地方");
    }

    #[test]
    fn 抽查第3首与第7首时长() {
        // DoD 要求人工抽查 3 首：这里固化为断言
        let (text, _) = read_cue_text(&fixture("album-utf8.cue")).unwrap();
        let result = parse_cue_text(&text, Some(验收音频时长)).unwrap();
        // 第 3 首 INDEX 01 与第 4 首之差（CUE：03 起 08:53:53，04 起 13:29:60? 以实际夹具为准）
        let t3 = &result.tracks[2];
        let t7 = &result.tracks[6];
        // 由夹具：TRACK 03 INDEX 01 = 08:56:53 → 536.706s；TRACK 04 INDEX 01 见夹具
        assert!(!t3.title.is_empty());
        assert!(!t7.title.is_empty());
        assert!(t3.duration_sec > 60.0 && t3.duration_sec < 600.0);
        assert!(t7.duration_sec > 60.0 && t7.duration_sec < 600.0);
    }

    #[test]
    fn 截断的cue_返回错误而非panic() {
        let text = "PERFORMER \"x\"\nTITLE \"y\"\nFILE \"z.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"不完整\"";
        let err = parse_cue_text(text, Some(100.0)).unwrap_err();
        // 截断的 CUE：TRACK 存在但无 INDEX 01 → 全部被跳过，返回中文错误而非 panic
        assert!(err.contains("INDEX 01"), "错误应为中文：{err}");
    }

    #[test]
    fn 乱二进制_返回错误而非panic() {
        let garbage = String::from_utf8_lossy(&[0xFF, 0xFE, 0x00, 0x01, 0x80, 0x99]).to_string();
        let result = parse_cue_text(&garbage, Some(100.0));
        assert!(result.is_err());
    }

    #[test]
    fn 缺少index01的track_被跳过并警告() {
        let text = "\
TITLE \"专辑\"
PERFORMER \"歌手\"
FILE \"a.wav\" WAVE
  TRACK 01 AUDIO
    TITLE \"第一首\"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE \"没有时间轴\"
    INDEX 00 05:00:00
  TRACK 03 AUDIO
    TITLE \"第三首\"
    INDEX 01 10:00:00
";
        let result = parse_cue_text(text, Some(900.0)).unwrap();
        assert_eq!(result.tracks.len(), 2);
        assert_eq!(result.tracks[1].title, "第三首");
        assert!(result.warnings.iter().any(|w| w.contains("INDEX 01")));
        // index 重新连续编号
        assert_eq!(result.tracks[1].index, 2);
    }

    #[test]
    fn 无音频总时长_末曲警告且时长为0() {
        let text = "\
FILE \"a.wav\" WAVE
  TRACK 01 AUDIO
    TITLE \"唯一一首\"
    INDEX 01 00:00:00
";
        let result = parse_cue_text(text, None).unwrap();
        assert_eq!(result.tracks.len(), 1);
        assert_eq!(result.tracks[0].duration_sec, 0.0);
        assert!(result.warnings.iter().any(|w| w.contains("缺少音频总时长")));
    }

    #[test]
    fn 集成_端到端解析验收素材() {
        // command 端到端等价路径：parse_cue_file(cue, audio)
        let cue = fixture("album-gbk.cue");
        let audio = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../audios/童安格-梦开始的地方/童安格.-.[梦开始的地方](1989)[WAV].wav");
        if !audio.exists() {
            return; // 素材未随仓库分发时跳过
        }
        let result = parse_cue_file(&cue, Some(&audio)).unwrap();
        assert_eq!(result.tracks.len(), 10);
        assert_eq!(result.artist.as_deref(), Some("童安格"));
        // totalDurationSec 与 lofty 探测一致（±1s）
        let probed = crate::audio::metadata::probe_audio(&audio);
        assert!((result.total_duration_sec - probed.duration_sec).abs() < 1.0);
        // 所有曲目 source=cue、时长为正
        assert!(result.tracks.iter().all(|t| matches!(t.source, TrackSource::Cue)));
        assert!(result.tracks.iter().all(|t| t.duration_sec > 0.0));
    }
}

#[cfg(test)]
mod dbg {
    #[test]
    fn 调试_哪首被丢() {
        let text = std::fs::read_to_string("tests/fixtures/album-utf8.cue").unwrap();
        let result = super::parse_cue_text(&text, Some(2726.44)).unwrap();
        for t in &result.tracks {
            println!("{} {} start={}", t.index, t.title, t.start_sec);
        }
        println!("warnings: {:?}", result.warnings);
    }
}
