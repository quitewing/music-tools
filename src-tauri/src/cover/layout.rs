//! 封面布局辅助（T1.5）：默认布局与模板常量见 `templates`；
//! 此处提供 T1.6 封面设计页将用到的小工具（如把歌单写入背面曲目列表元素）。

use crate::album::model::{CoverElement, CoverLayout, TrackListResult};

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
}
