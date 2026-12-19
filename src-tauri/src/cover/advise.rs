//! 设计建议应用（T2.5，FR3-4）：把 LLM 的 A/B 面拆分与书脊文案建议
//! 落到歌单 side 字段与封面布局元素上。纯函数，便于单测与撤销
//! （撤销 = 调用方保留应用前的 歌单/布局 快照并恢复）。

use crate::album::model::{BridgeError, CoverElement, CoverLayout, JobErrorCode, TrackListResult};
use crate::cover::layout;

/// sides-split 建议结果：曲目 id → "A"/"B"。
pub type SideMap = Vec<(String, String)>;

/// 校验 sides-split 的 {"sides": {...}} JSON（键为 1 起始序号字符串，
/// 值为 "A"/"B"），并映射回曲目 id。非法输入返回中文错误。
///
/// 容错策略（计划要求覆盖"曲目数不足/超出"边界）：
/// - 序号超出曲目数 → 忽略该键并附警告（不整体失败）；
/// - 某曲目缺少映射 → 保留原 side（不强制），附警告；
/// - sides 为空 / 非对象 / 值非法 → 报错。
pub fn parse_side_map(
    value: &serde_json::Value,
    tracks: &[crate::album::model::Track],
) -> Result<(SideMap, Vec<String>), BridgeError> {
    let sides = value
        .get("sides")
        .and_then(|v| v.as_object())
        .ok_or_else(|| {
            BridgeError::new(
                JobErrorCode::Llm.to_string(),
                "模型返回的 JSON 缺少 sides 对象，无法解析为 A/B 面拆分",
            )
        })?;
    let mut warnings = vec![];
    let mut map: SideMap = vec![];
    let mut seen = std::collections::HashSet::new();
    for (key, val) in sides {
        let side = val
            .as_str()
            .filter(|s| *s == "A" || *s == "B")
            .ok_or_else(|| {
                BridgeError::new(
                    JobErrorCode::Llm.to_string(),
                    format!("sides 中曲目 {key} 的值不是 \"A\" 或 \"B\""),
                )
            })?;
        let index: usize = key.parse().map_err(|_| {
            BridgeError::new(
                JobErrorCode::Llm.to_string(),
                format!("sides 中的键 \"{key}\" 不是曲目序号"),
            )
        })?;
        if index == 0 {
            return Err(BridgeError::new(
                JobErrorCode::Llm.to_string(),
                "sides 中的序号从 1 开始，发现 0",
            ));
        }
        match tracks.iter().find(|t| t.index as usize == index) {
            Some(track) if seen.insert(track.id.clone()) => {
                map.push((track.id.clone(), side.to_string()));
            }
            Some(_) => {
                warnings.push(format!("sides 中曲目 {key} 重复，取首次出现的值"));
            }
            None => {
                warnings.push(format!("sides 中曲目 {key} 超出当前曲目数（共 {} 首），已忽略", tracks.len()));
            }
        }
    }
    if map.is_empty() {
        return Err(BridgeError::new(
            JobErrorCode::Llm.to_string(),
            "模型返回的 A/B 面拆分未覆盖任何曲目",
        ));
    }
    if map.len() < tracks.len() {
        warnings.push(format!(
            "拆分建议只覆盖 {}/{} 首曲目，其余曲目保留原 A/B 面归属",
            map.len(),
            tracks.len()
        ));
    }
    Ok((map, warnings))
}

/// 应用 A/B 面拆分：按映射写回各 Track.side，并重新生成内折页
/// A/B 曲目文本元素（复用 layout 的 side_text 排版）。
/// 返回 (新布局, 新歌单, 警告列表)。输入不被修改。
pub fn apply_side_map(
    layout_in: &CoverLayout,
    track_list: &TrackListResult,
    map: &SideMap,
) -> (CoverLayout, TrackListResult, Vec<String>) {
    let mut updated = track_list.clone();
    let map_lookup = |id: &str| -> Option<&str> {
        map.iter().find(|(tid, _)| tid == id).map(|(_, s)| s.as_str())
    };
    for track in &mut updated.tracks {
        if let Some(side) = map_lookup(&track.id) {
            track.side = Some(side.to_string());
        }
    }

    let side_a: Vec<String> = updated
        .tracks
        .iter()
        .filter(|t| t.side.as_deref() == Some("A"))
        .map(|t| t.id.clone())
        .collect();
    let side_b: Vec<String> = updated
        .tracks
        .iter()
        .filter(|t| t.side.as_deref() != Some("A"))
        .map(|t| t.id.clone())
        .collect();

    let mut out = layout_in.clone();
    let inner_w = out.faces.back.w_mm;
    let inner_h = out.faces.back.h_mm;
    let font_mm = 2.4;
    let line_h = font_mm * 1.3;
    let max_w = inner_w - 7.0;
    let a_text = layout::side_text(&side_a, &updated, "A", &updated);
    let b_text = layout::side_text(&side_b, &updated, "B", &updated);
    let a_visual = layout::visual_lines(&a_text, max_w, font_mm);
    let b_visual = layout::visual_lines(&b_text, max_w, font_mm);
    let copyright_y = inner_h - 8.0;
    let b_y = (10.0 + a_visual * line_h + 3.0).min(copyright_y - b_visual * line_h - 3.0);

    // 更新内折页的两个曲目文本元素（保留版权行等其他元素）；
    // B 段起点随 A 段视觉高度联动（与 layout_from_track_list 同公式）。
    let mut text_slots = 0usize;
    for element in &mut out.faces.back.elements {
        if let CoverElement::Text { text, y, .. } = element {
            text_slots += 1;
            match text_slots {
                1 => *text = a_text.clone(),
                2 => {
                    *text = b_text.clone();
                    *y = b_y;
                }
                _ => {}
            }
        }
    }
    // 若内折页文本元素不足（用户删过），按默认位置补一个 A/B 合并文本。
    if text_slots < 2 {
        let combined = format!("{a_text}\n\n{b_text}");
        let font = 2.4;
        let visual = layout::visual_lines(&combined, max_w, font);
        let y = (10.0_f64).min((inner_h - 8.0) - visual * font * 1.3 - 3.0).max(4.0);
        out.faces.back.elements.push(CoverElement::Text {
            text: combined,
            x: 3.5,
            y,
            font_family: "Noto Sans SC".into(),
            font_size_mm: font,
            color: "#222222".into(),
            align: "left".into(),
            max_width_mm: max_w,
            auto_wrap: true,
            rotate: None,
        });
    }
    (out, updated, vec![])
}

/// 应用书脊文案建议：替换书脊面第一个文本元素为新的逐字竖排文案。
/// 书脊面无文本元素时按默认位置追加。返回新布局（输入不修改）。
pub fn apply_spine_text(layout_in: &CoverLayout, spine_text: &str) -> CoverLayout {
    let mut out = layout_in.clone();
    let spine_w = out.faces.spine.w_mm;
    let spine_h = out.faces.spine.h_mm;
    let text = layout::vertical_text(spine_text);
    // 与 layout_from_track_list 同口径的字号自适应（脊高内放下全部字符）。
    let mut font = 3.4;
    if spine_text.chars().count() as f64 * font * 1.15 > spine_h - 10.0 {
        font = ((spine_h - 10.0) / (spine_text.chars().count() as f64 * 1.15)).min(3.4);
    }
    let element = CoverElement::Text {
        text,
        x: spine_w / 2.0,
        y: 6.0 + font,
        font_family: "Noto Sans SC".into(),
        font_size_mm: font,
        color: "#222222".into(),
        align: "center".into(),
        max_width_mm: spine_w - 1.0,
        auto_wrap: false,
        rotate: None,
    };
    let replaced = out.faces.spine.elements.iter_mut().any(|e| {
        if matches!(e, CoverElement::Text { .. }) {
            *e = element.clone();
            true
        } else {
            false
        }
    });
    if !replaced {
        out.faces.spine.elements.push(element);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{Track, TrackSource};

    fn sample_tracks() -> Vec<Track> {
        (1..=10)
            .map(|i| Track {
                id: format!("t{i}"),
                index: i,
                title: format!("曲目{i}"),
                start_sec: 0.0,
                duration_sec: 200.0,
                side: Some(if i <= 5 { "A" } else { "B" }.into()),
                source: TrackSource::Silence,
            })
            .collect()
    }

    #[test]
    fn 拆分映射_正常解析为id映射() {
        let tracks = sample_tracks();
        let value = serde_json::json!({"sides": {"1": "A", "6": "A", "7": "B", "10": "B"}});
        let (map, warnings) = parse_side_map(&value, &tracks).unwrap();
        assert_eq!(map.len(), 4);
        assert!(map.contains(&( "t1".into(), "A".into())));
        assert!(warnings.iter().any(|w| w.contains("只覆盖")));
    }

    #[test]
    fn 拆分映射_序号超出被忽略并警告() {
        let tracks = sample_tracks();
        let value = serde_json::json!({"sides": {"1": "A", "99": "B"}});
        let (map, warnings) = parse_side_map(&value, &tracks).unwrap();
        assert_eq!(map.len(), 1);
        assert!(warnings.iter().any(|w| w.contains("超出")));
    }

    #[test]
    fn 拆分映射_非法值报错() {
        let tracks = sample_tracks();
        let value = serde_json::json!({"sides": {"1": "C"}});
        let err = parse_side_map(&value, &tracks).unwrap_err();
        assert_eq!(err.code, "llm");
        assert!(err.message.contains("不是"));
    }

    #[test]
    fn 拆分映射_缺少sides或为空报错() {
        let tracks = sample_tracks();
        assert!(parse_side_map(&serde_json::json!({}), &tracks).is_err());
        assert!(parse_side_map(&serde_json::json!({"sides": {}}), &tracks).is_err());
    }

    #[test]
    fn 应用拆分_side写回且内折页文本更新() {
        let tracks = sample_tracks();
        let track_list = TrackListResult {
            tracks,
            album_title: Some("测试专辑".into()),
            artist: Some("测试歌手".into()),
            total_duration_sec: 2000.0,
            warnings: vec![],
            silence: None,
        };
        let (layout, _) = layout::layout_from_track_list(&track_list, None);
        // 把第 6 曲挪到 A 面。
        let map = vec![("t6".to_string(), "A".to_string())];
        let (out_layout, out_tracks, _) = apply_side_map(&layout, &track_list, &map);
        let t6 = out_tracks.tracks.iter().find(|t| t.id == "t6").unwrap();
        assert_eq!(t6.side.as_deref(), Some("A"));
        // 内折页文本应包含第 6 曲于 A 段（SIDE A 标题之后、第二个文本元素之前）。
        let texts: Vec<_> = out_layout
            .faces
            .back
            .elements
            .iter()
            .filter_map(|e| match e {
                CoverElement::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts[0].contains("曲目6"), "A 段应含曲目6");
        assert!(!texts[1].contains("曲目6"), "B 段不应再含曲目6");
        assert!(texts[1].contains("曲目7"));
    }

    #[test]
    fn 应用书脊文案_替换第一个文本元素() {
        let tracks = sample_tracks();
        let track_list = TrackListResult {
            tracks,
            album_title: Some("测试专辑".into()),
            artist: Some("测试歌手".into()),
            total_duration_sec: 2000.0,
            warnings: vec![],
            silence: None,
        };
        let (layout, _) = layout::layout_from_track_list(&track_list, None);
        let out = apply_spine_text(&layout, "新文案 · 歌手");
        assert_eq!(out.faces.spine.elements.len(), 1);
        if let CoverElement::Text { text, .. } = &out.faces.spine.elements[0] {
            assert_eq!(text, "新\n文\n案\n \n·\n \n歌\n手");
        } else {
            panic!("书脊应为文本");
        }
    }
}
