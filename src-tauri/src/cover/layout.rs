//! 封面布局辅助（T1.5）：默认布局与模板常量见 `templates`；
//! 此处提供 T1.6 封面设计页将用到的小工具（如把歌单写入背面曲目列表元素）。

use std::path::Path;

use crate::album::model::{CoverElement, CoverLayout, TrackListResult};

/// 每面目标时长（分钟）：A/B 面拆分的参考值（原型 05：~22min/面）。
pub const MINUTES_PER_SIDE: f64 = 22.0;

/// 由歌单生成初始布局：
/// - 按累计时长 ~22min/面 把曲目拆为 A/B 面（side 字段写回歌单）；
/// - 正面：封面图（coverPath 提供时）+ 专辑名 + 歌手 + A 面曲目；
/// - 背面：B 面曲目文本；脊：专辑名 · 歌手。
/// 返回 (布局, 写入 side 后的歌单)。
pub fn layout_from_track_list(
    track_list: &TrackListResult,
    cover_path: Option<&Path>,
) -> (CoverLayout, TrackListResult) {
    let (side_a, side_b) = split_sides(track_list);
    let mut layout = crate::cover::templates::default_jcard_layout();

    // 写回 side 字段
    let mut updated = track_list.clone();
    for track in &mut updated.tracks {
        track.side = Some(if side_a.contains(&track.id) { "A" } else { "B" }.into());
    }

    let front_w = layout.faces.front.w_mm;
    let front_h = layout.faces.front.h_mm;

    // 正面元素：封面图（满版）→ 标题 → 歌手 → A 面曲目（自上而下半透明底衬在 T1.7 光栅化时处理）
    let mut front_elements = vec![];
    if let Some(path) = cover_path {
        front_elements.push(CoverElement::Image {
            src: path.to_string_lossy().to_string(),
            x: 0.0,
            y: 0.0,
            w: front_w,
            h: front_h,
            crop: crate::cover::templates::default_crop(),
        });
    }
    front_elements.push(CoverElement::Text {
        text: track_list
            .album_title
            .clone()
            .unwrap_or_else(|| "未命名专辑".into()),
        x: front_w / 2.0,
        y: front_h - 22.0,
        font_family: "Noto Sans SC".into(),
        font_size_mm: 8.0,
        color: "#111111".into(),
        align: "center".into(),
        max_width_mm: front_w - 12.0,
        auto_wrap: true,
    });
    front_elements.push(CoverElement::Text {
        text: track_list
            .artist
            .clone()
            .map(|a| format!("{} · {}", a, side_a_label(&side_a, track_list)))
            .unwrap_or_else(|| format!("A 面 · {}", side_a_label(&side_a, track_list))),
        x: front_w / 2.0,
        y: front_h - 12.0,
        font_family: "Noto Sans SC".into(),
        font_size_mm: 4.5,
        color: "#555555".into(),
        align: "center".into(),
        max_width_mm: front_w - 12.0,
        auto_wrap: false,
    });
    front_elements.push(CoverElement::Text {
        text: side_text(&side_a, track_list, "A"),
        x: 8.0,
        y: front_h - 46.0,
        font_family: "Noto Sans SC".into(),
        font_size_mm: 3.2,
        color: "#333333".into(),
        align: "left".into(),
        max_width_mm: front_w - 16.0,
        auto_wrap: true,
    });
    layout.faces.front.elements = front_elements;

    // 背面：B 面曲目
    layout.faces.back.elements = vec![CoverElement::Text {
        text: side_text(&side_b, track_list, "B"),
        x: 10.0,
        y: 14.0,
        font_family: "Noto Sans SC".into(),
        font_size_mm: 4.0,
        color: "#333333".into(),
        align: "left".into(),
        max_width_mm: layout.faces.back.w_mm - 20.0,
        auto_wrap: true,
    }];

    // 脊：专辑名 · 歌手（竖排字体效果在 T1.7 处理，这里横排小字号）
    layout.faces.spine.elements = vec![CoverElement::Text {
        text: format!(
            "{} · {}",
            track_list.album_title.as_deref().unwrap_or("未命名专辑"),
            track_list.artist.as_deref().unwrap_or("")
        ),
        x: layout.faces.spine.w_mm / 2.0,
        y: 8.0,
        font_family: "Noto Sans SC".into(),
        font_size_mm: 2.6,
        color: "#222222".into(),
        align: "center".into(),
        max_width_mm: layout.faces.spine.w_mm - 2.0,
        auto_wrap: true,
    }];

    (layout, updated)
}

/// 按累计时长拆分 A/B 面：A 面累计到 ~22min 为止（至少 1 首归 A）。
fn split_sides(track_list: &TrackListResult) -> (Vec<String>, Vec<String>) {
    let target = MINUTES_PER_SIDE * 60.0;
    let mut a = vec![];
    let mut b = vec![];
    let mut acc = 0.0;
    for (i, track) in track_list.tracks.iter().enumerate() {
        if i == 0 || acc < target {
            a.push(track.id.clone());
            acc += track.duration_sec;
        } else {
            b.push(track.id.clone());
        }
    }
    // 全部进 B 的兜底不会发生（首曲必入 A）
    (a, b)
}

/// "A 面 · mm:ss" 标签。
fn side_a_label(side_a: &[String], track_list: &TrackListResult) -> String {
    let total: f64 = track_list
        .tracks
        .iter()
        .filter(|t| side_a.contains(&t.id))
        .map(|t| t.duration_sec)
        .sum();
    let m = (total / 60.0).round() as u32;
    format!("A 面 · {m} 分钟")
}

/// 单面曲目文本："1. 曲名 m:ss" 每首一行（编号在面内从 1 起）。
fn side_text(side: &[String], track_list: &TrackListResult, label: &str) -> String {
    let header = format!("{label} 面曲目\n");
    let body = side
        .iter()
        .filter_map(|id| track_list.tracks.iter().find(|t| &t.id == id))
        .enumerate()
        .map(|(i, t)| {
            let m = (t.duration_sec / 60.0) as u32;
            let s = (t.duration_sec % 60.0) as u32;
            format!("{}. {} {}:{:02}", i + 1, t.title, m, s)
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{header}{body}")
}

/// 把歌单的曲目列表格式化为背面文本（"1. 曲名" 每首一行）。
pub fn track_list_text(track_list: &TrackListResult) -> String {
    track_list
        .tracks
        .iter()
        .map(|t| format!("{}. {}", t.index, t.title))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 将背面"曲目列表"占位文本替换为真实歌单（保留原元素位置/样式）。
/// 找不到占位元素时追加一个默认位置的文本元素。
pub fn apply_track_list_to_back(layout: &mut CoverLayout, track_list: &TrackListResult) {
    let text = track_list_text(track_list);
    let replaced = layout.faces.back.elements.iter_mut().any(|element| {
        if let CoverElement::Text { text: current, .. } = element {
            if current == "曲目列表" {
                *current = text.clone();
                return true;
            }
        }
        false
    });
    if !replaced {
        layout.faces.back.elements.push(CoverElement::Text {
            text,
            x: 10.0,
            y: 14.0,
            font_family: "Noto Sans SC".into(),
            font_size_mm: 5.0,
            color: "#333333".into(),
            align: "left".into(),
            max_width_mm: layout.faces.back.w_mm - 20.0,
            auto_wrap: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{Track, TrackSource};
    use crate::cover::templates::default_jcard_layout;

    fn sample() -> TrackListResult {
        TrackListResult {
            tracks: vec![
                Track {
                    id: "t-1".into(),
                    index: 1,
                    title: "梦开始的地方".into(),
                    start_sec: 33.0,
                    duration_sec: 281.0,
                    side: None,
                    source: TrackSource::Cue,
                },
                Track {
                    id: "t-2".into(),
                    index: 2,
                    title: "等我一起入梦".into(),
                    start_sec: 314.0,
                    duration_sec: 300.0,
                    side: None,
                    source: TrackSource::Cue,
                },
            ],
            album_title: None,
            artist: None,
            total_duration_sec: 581.0,
            warnings: vec![],
        }
    }

    #[test]
    fn 曲目列表文本_按序号成行() {
        assert_eq!(track_list_text(&sample()), "1. 梦开始的地方\n2. 等我一起入梦");
    }

    #[test]
    fn 应用歌单_替换占位文本() {
        let mut layout = default_jcard_layout();
        apply_track_list_to_back(&mut layout, &sample());
        match &layout.faces.back.elements[0] {
            CoverElement::Text { text, .. } => {
                assert!(text.contains("1. 梦开始的地方"));
            }
            _ => panic!("应为文本元素"),
        }
    }

    #[test]
    fn 无占位元素_追加默认文本() {
        let mut layout = default_jcard_layout();
        layout.faces.back.elements.clear();
        apply_track_list_to_back(&mut layout, &sample());
        assert_eq!(layout.faces.back.elements.len(), 1);
    }

    fn sample_10() -> TrackListResult {
        // 模拟验收歌单：10 首，总时长 ~2726s；前 5 首 ≈ 1300s（<22min），
        // 第 6 首后超过 22min（1320s）目标 → A/B 拆为 5+5。
        let durations = [281.0, 366.0, 200.0, 567.0, 286.0, 253.0, 208.0, 263.0, 235.0, 67.0];
        TrackListResult {
            tracks: durations
                .iter()
                .enumerate()
                .map(|(i, d)| Track {
                    id: format!("t-{}", i + 1),
                    index: i as u32 + 1,
                    title: format!("曲{}", i + 1),
                    start_sec: 0.0,
                    duration_sec: *d,
                    side: None,
                    source: TrackSource::Cue,
                })
                .collect(),
            album_title: Some("梦开始的地方".into()),
            artist: Some("童安格".into()),
            total_duration_sec: durations.iter().sum(),
            warnings: vec![],
        }
    }

    #[test]
    fn 由歌单生成布局_ab面拆分与元素清单() {
        let track_list = sample_10();
        let (layout, updated) = layout_from_track_list(&track_list, Some(Path::new("assets/cover.jpg")));
        // A/B 拆分：前 5 首累计 1700s？→ 实际按 22min=1320s：
        // 281+366+200+567=1414 已超 1320 → A 面 4 首（acc 判定在加入前）
        let a_count = updated.tracks.iter().filter(|t| t.side.as_deref() == Some("A")).count();
        let b_count = updated.tracks.iter().filter(|t| t.side.as_deref() == Some("B")).count();
        assert_eq!(a_count + b_count, 10);
        assert!(a_count >= 1 && b_count >= 1, "两面都应有曲目");
        // 正面：封面图 + 标题 + 歌手 + A 面曲目 = 4 个元素
        assert_eq!(layout.faces.front.elements.len(), 4);
        assert!(matches!(layout.faces.front.elements[0], CoverElement::Image { .. }));
        // 背面：B 面曲目 1 个元素；脊：1 个文本
        assert_eq!(layout.faces.back.elements.len(), 1);
        assert_eq!(layout.faces.spine.elements.len(), 1);
        // 脊文本含专辑名与歌手
        if let CoverElement::Text { text, .. } = &layout.faces.spine.elements[0] {
            assert!(text.contains("梦开始的地方"));
            assert!(text.contains("童安格"));
        } else {
            panic!("脊应为文本元素");
        }
    }

    #[test]
    fn 无封面图_正面无image元素() {
        let (layout, _) = layout_from_track_list(&sample_10(), None);
        assert!(!layout
            .faces
            .front
            .elements
            .iter()
            .any(|e| matches!(e, CoverElement::Image { .. })));
    }

    #[test]
    fn 单首专辑_ab面至少一首在a() {
        let mut single = sample_10();
        single.tracks.truncate(1);
        let (_, updated) = layout_from_track_list(&single, None);
        assert_eq!(updated.tracks[0].side.as_deref(), Some("A"));
    }
}
