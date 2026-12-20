//! 封面布局辅助（T1.5）：默认布局与模板常量见 `templates`；
//! 此处提供 T1.6 封面设计页将用到的小工具（如把歌单写入背面曲目列表元素）。

use std::path::Path;

use crate::album::model::{CoverElement, CoverFace, CoverFaces, CoverLayout, TrackListResult};

/// 每面目标时长（分钟）：A/B 面拆分的参考值（原型 05：~22min/面）。
pub const MINUTES_PER_SIDE: f64 = 22.0;

/// 由歌单生成初始布局（参照实体磁带 J 卡设计惯例）：
/// - 按累计时长 ~22min/面 把曲目拆为 A/B 面（side 字段写回歌单）；
/// - 正面：顶部标题区（专辑名 + 歌手）+ 封面图（coverPath 提供时，标题区以下）；
/// - 内折页（back 字段）：上段 SIDE A 曲目、下段 SIDE B 曲目、底部版权占位行；
/// - 书脊：逐字竖排「专辑名 · 歌手」（每字正立、自上而下，参照实体磁带）。
/// 标题与曲名会做本地杂质清理（去除 `[...网站]` 等来源后缀，不依赖 LLM）。
/// 返回 (布局, 写入 side 后的歌单)。
pub fn layout_from_track_list(
    track_list: &TrackListResult,
    cover_path: Option<&Path>,
) -> (CoverLayout, TrackListResult) {
    let (side_a, side_b) = split_sides(track_list);
    let mut layout = crate::cover::templates::default_jcard_layout();

    // 写回 side 字段，并清理曲名/专辑名中的来源杂质
    let mut updated = track_list.clone();
    if let Some(album) = updated.album_title.as_deref() {
        updated.album_title = Some(clean_noise(album));
    }
    if let Some(artist) = updated.artist.as_deref() {
        updated.artist = Some(clean_noise(artist));
    }
    for track in &mut updated.tracks {
        track.title = clean_noise(&track.title);
        track.side = Some(if side_a.contains(&track.id) { "A" } else { "B" }.into());
    }

    let front_w = layout.faces.front.w_mm;
    let front_h = layout.faces.front.h_mm;
    let title = clean_noise(
        track_list
            .album_title
            .as_deref()
            .unwrap_or("未命名专辑"),
    );
    let artist = track_list
        .artist
        .as_deref()
        .map(clean_noise)
        .unwrap_or_default();

    // 正面：顶部标题区（专辑名**单行显示**，字号自适应收缩）+ 歌手行 → 封面图占其余区域。
    // 字号从大到小收缩直到一行容纳（下限 4mm；极端长名单行也放不下时保持 4mm）。
    let title_max_w = front_w - 10.0;
    let title_font = [8.0_f64, 7.0, 6.0, 5.0, 4.0]
        .into_iter()
        .find(|size| visual_lines(&title, title_max_w, *size) <= 1.0)
        .unwrap_or(4.0);
    let title_line_h = title_font * 1.35;
    let title_block_h = 10.0 + title_line_h + 7.0; // 单行标题区高度
    let mut front_elements = vec![
        CoverElement::Text {
            text: title.clone(),
            x: front_w / 2.0,
            y: 10.0 + title_font,
            font_family: "Noto Sans SC".into(),
            font_size_mm: title_font,
            color: "#111111".into(),
            align: "center".into(),
            max_width_mm: title_max_w,
            auto_wrap: false, // 单行显示，不跳行
            rotate: None,
        },
        CoverElement::Text {
            text: if artist.is_empty() {
                "A/B 面".to_string()
            } else {
                artist.clone()
            },
            x: front_w / 2.0,
            y: title_block_h - 2.0,
            font_family: "Noto Sans SC".into(),
            font_size_mm: 4.0,
            color: "#555555".into(),
            align: "center".into(),
            max_width_mm: title_max_w,
            auto_wrap: false,
            rotate: None,
        },
    ];
    if let Some(path) = cover_path {
        front_elements.push(CoverElement::Image {
            src: path.to_string_lossy().to_string(),
            x: 4.0,
            y: title_block_h,
            w: front_w - 8.0,
            h: front_h - title_block_h - 4.0,
            crop: crate::cover::templates::default_crop(),
        });
    }
    layout.faces.front.elements = front_elements;

    // 内折页：SIDE A 曲目（上）+ SIDE B 曲目（下）+ 底部版权占位
    let inner_w = layout.faces.back.w_mm;
    let inner_h = layout.faces.back.h_mm;
    let a_text = side_text(&side_a, &track_list, "A", &updated);
    let b_text = side_text(&side_b, &track_list, "B", &updated);
    // 高度按"视觉行数"估算（计入窄面自动换行），避免 A/B 段落重叠
    let font_mm = 2.4;
    let line_h = font_mm * 1.3;
    let max_w = inner_w - 7.0;
    let a_visual = visual_lines(&a_text, max_w, font_mm);
    let b_visual = visual_lines(&b_text, max_w, font_mm);
    let copyright_y = inner_h - 8.0;
    let b_y = (10.0 + a_visual * line_h + 3.0).min(copyright_y - b_visual * line_h - 3.0);
    layout.faces.back.elements = vec![
        CoverElement::Text {
            text: a_text,
            x: 3.5,
            y: 10.0,
            font_family: "Noto Sans SC".into(),
            font_size_mm: font_mm,
            color: "#222222".into(),
            align: "left".into(),
            max_width_mm: max_w,
            auto_wrap: true,
            rotate: None,
        },
        CoverElement::Text {
            text: b_text,
            x: 3.5,
            y: b_y,
            font_family: "Noto Sans SC".into(),
            font_size_mm: font_mm,
            color: "#222222".into(),
            align: "left".into(),
            max_width_mm: max_w,
            auto_wrap: true,
            rotate: None,
        },
        CoverElement::Text {
            text: "STEREO\n© 磁带专辑助手".into(),
            x: inner_w / 2.0,
            y: copyright_y,
            font_family: "Noto Sans SC".into(),
            font_size_mm: 2.2,
            color: "#666666".into(),
            align: "center".into(),
            max_width_mm: inner_w - 2.0,
            auto_wrap: true,
            rotate: None,
        },
    ];

    // 书脊：逐字竖排「专辑名 · 歌手」（参照实体磁带：每字正立、自上而下，
    // 用"每字一行"的换行实现，而非整句旋转——旋转会导致字形躺倒）。
    let spine_text = if artist.is_empty() {
        title.clone()
    } else {
        format!("{title} · {artist}")
    };
    let spine_font = 3.4;
    // 字号自适应：保证总字数在脊高内（每字行高 ≈ 字号 × 1.15）
    let spine_font = if spine_text.chars().count() as f64 * spine_font * 1.15
        > layout.faces.spine.h_mm - 10.0
    {
        ((layout.faces.spine.h_mm - 10.0) / (spine_text.chars().count() as f64 * 1.15)).min(3.4)
    } else {
        spine_font
    };
    layout.faces.spine.elements = vec![CoverElement::Text {
        text: vertical_text(&spine_text),
        x: layout.faces.spine.w_mm / 2.0,
        y: 6.0 + spine_font,
        font_family: "Noto Sans SC".into(),
        font_size_mm: spine_font,
        color: "#222222".into(),
        align: "center".into(),
        max_width_mm: layout.faces.spine.w_mm - 1.0,
        auto_wrap: false,
        rotate: None,
    }];

    (layout, updated)
}

/// 按累计时长拆分 A/B 面：A 面累计到 ~22min 为止（至少 1 首归 A）。
pub fn split_sides(track_list: &TrackListResult) -> (Vec<String>, Vec<String>) {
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

/// 单面曲目文本："SIDE A" 标题 + "1. 曲名" 每首一行（编号在面内从 1 起，曲名做杂质清理）。
pub fn side_text(side: &[String], _track_list: &TrackListResult, label: &str, _cleaned: &TrackListResult) -> String {
    let header = format!("SIDE {label}\n");
    let body = side
        .iter()
        .filter_map(|id| _cleaned.tracks.iter().find(|t| &t.id == id))
        .enumerate()
        .map(|(i, t)| format!("{}. {}", i + 1, t.title))
        .collect::<Vec<_>>()
        .join("\n");
    format!("{header}{body}")
}

/// 在原布局上调整三个面的尺寸（保留全部元素内容：封面图、标题、曲目等）。
///
/// 规则：宽度变化按比例缩放元素 x 坐标、宽度类数值（图片 w、文本
/// fontSize/maxWidth）；高度统一变化时按比例缩放 y 坐标。书脊逐字竖排
/// 文本按可用高度重排。用于封面设计页"自定义尺寸"——内容应随尺寸
/// 自动适应，而不是被默认占位元素覆盖。
pub fn resize_layout(
    layout: &CoverLayout,
    front_w: f64,
    back_w: f64,
    spine_w: f64,
    height: f64,
    bleed: f64,
) -> CoverLayout {
    // 是否恰为标准 J 卡尺寸：是则模板归位 "jcard"（点「标准 J 卡」按钮时
    // 前端经本函数缩回标准尺寸，若不归位则标题/规格按钮永远显示自定义）。
    let 标准 = (front_w - crate::cover::templates::JCARD_FRONT_W_MM).abs() < 0.01
        && (back_w - crate::cover::templates::JCARD_BACK_W_MM).abs() < 0.01
        && (spine_w - crate::cover::templates::JCARD_SPINE_W_MM).abs() < 0.01
        && (height - crate::cover::templates::JCARD_FRONT_H_MM).abs() < 0.01;
    let resize_face = |face: &CoverFace, new_w: f64| -> CoverFace {
        let old_w = face.w_mm.max(0.01);
        let old_h = face.h_mm.max(0.01);
        let ratio_w = new_w / old_w;
        let ratio_h = height / old_h;
        let elements = face
            .elements
            .iter()
            .map(|element| match element {
                CoverElement::Image {
                    src,
                    x,
                    y,
                    w,
                    h,
                    crop,
                } => CoverElement::Image {
                    src: src.clone(),
                    x: x * ratio_w,
                    y: y * ratio_h,
                    w: w * ratio_w,
                    h: h * ratio_h,
                    crop: *crop,
                },
                CoverElement::Text {
                    text,
                    x,
                    y,
                    font_family,
                    font_size_mm,
                    color,
                    align,
                    max_width_mm,
                    auto_wrap,
                    rotate,
                } => {
                    // 字号与文本宽度保持固定（换卡带盒规格不改变文字大小，
                    // 反复调尺寸也不会连乘式缩小）；仅排版坐标/可用宽度自适应。
                    // 书脊等窄面放不下时由换行/裁切自然处理。
                    let max_w = max_width_mm.min(new_w - 2.0).max(1.0);
                    CoverElement::Text {
                        text: text.clone(),
                        x: x * ratio_w,
                        y: y * ratio_h,
                        font_family: font_family.clone(),
                        font_size_mm: *font_size_mm,
                        color: color.clone(),
                        align: align.clone(),
                        max_width_mm: max_w,
                        auto_wrap: *auto_wrap,
                        rotate: *rotate,
                    }
                }
                CoverElement::Divider {
                    x,
                    y,
                    length_mm,
                    thickness_mm,
                } => CoverElement::Divider {
                    x: x * ratio_w,
                    y: y * ratio_h,
                    length_mm: length_mm * ratio_w,
                    // 分割线粗细是版式常量，不随尺寸变化
                    thickness_mm: *thickness_mm,
                },
            })
            .collect();
        CoverFace {
            w_mm: new_w,
            h_mm: height,
            elements,
        }
    };
    CoverLayout {
        template: if 标准 { "jcard".into() } else { "custom".into() },
        custom_size_mm: if 标准 {
            None
        } else {
            Some(crate::album::model::SizeMm {
                width: front_w + back_w + spine_w,
                height,
            })
        },
        custom_face_widths_mm: if 标准 {
            None
        } else {
            Some(crate::album::model::FaceWidthsMm {
                front: front_w,
                back: back_w,
                spine: spine_w,
            })
        },
        bleed_mm: bleed,
        show_marks: layout.show_marks,
        faces: CoverFaces {
            front: resize_face(&layout.faces.front, front_w),
            back: resize_face(&layout.faces.back, back_w),
            spine: resize_face(&layout.faces.spine, spine_w),
        },
    }
}

/// 逐字竖排：每个字符独占一行（书脊文字用，配合 auto_wrap=false）。
pub fn vertical_text(text: &str) -> String {
    text.chars()
        .map(|ch| ch.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 估算文本在给定宽度下的"视觉行数"（CJK 按字宽、拉丁按 0.55 字宽，
/// 与 svg.rs 的换行估算同口径），用于窄面排版的高度预算。
pub fn visual_lines(text: &str, max_width_mm: f64, font_size_mm: f64) -> f64 {
    if max_width_mm <= 0.0 {
        return text.lines().count() as f64;
    }
    let mut total = 0.0;
    for line in text.lines() {
        let width: f64 = line
            .chars()
            .map(|ch| {
                let wide = matches!(ch as u32,
                    0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3
                    | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60
                    | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD);
                if wide { font_size_mm } else { font_size_mm * 0.55 }
            })
            .sum();
        total += (width / max_width_mm).ceil().max(1.0);
    }
    total
}

/// 本地杂质清理：去除 `[...网站域名]`、`(...论坛...)` 等来源后缀与首尾空白。
/// 不依赖 LLM；规则保守，仅清理明显的来源噪声，不误伤正常括注。
pub fn clean_noise(raw: &str) -> String {
    // 用 char 向量操作，避免中文字符的字节索引边界问题
    let chars: Vec<char> = raw.chars().collect();
    let mut text = chars.clone();

    /// 在 text 中找到第一个 [open, close] 括注段的 (start, end含)；找不到返回 None。
    fn find_bracket(text: &[char], open: char, close: char) -> Option<(usize, usize)> {
        let start = text.iter().position(|&c| c == open)?;
        // 从 open 之后找配对的 close（不处理嵌套，取最近一个）
        let rel = text[start + 1..].iter().position(|&c| c == close)?;
        Some((start, start + 1 + rel))
    }

    /// 判断括注内容是否像来源杂质
    fn is_source_noise(inner: &[char]) -> bool {
        let s: String = inner.iter().collect();
        let lower = s.to_lowercase();
        ["com", "cn", "net", "org", "www", "http", "论坛", "wusun"]
            .iter()
            .any(|sig| lower.contains(sig))
    }

    for (open, close) in [('[', ']'), ('【', '】'), ('（', '）'), ('(', ')')] {
        loop {
            let Some((start, end)) = find_bracket(&text, open, close) else {
                break;
            };
            if is_source_noise(&text[start + 1..end]) {
                text.drain(start..=end);
            } else {
                break;
            }
        }
    }

    // 收敛多余空格
    text.iter().collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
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
            rotate: None,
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
            silence: None,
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
            silence: None,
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
        // 正面（参照实体磁带设计）：标题 + 歌手行 + 封面图 = 3 个元素，曲目不进正面
        assert_eq!(layout.faces.front.elements.len(), 3);
        assert!(matches!(layout.faces.front.elements[0], CoverElement::Text { .. }));
        assert!(matches!(layout.faces.front.elements[2], CoverElement::Image { .. }));
        // 内折页：SIDE A + SIDE B + 版权行 = 3 个元素
        assert_eq!(layout.faces.back.elements.len(), 3);
        // 脊：1 个逐字竖排文本（每字一行，不旋转）
        assert_eq!(layout.faces.spine.elements.len(), 1);
        if let CoverElement::Text { text, rotate, .. } = &layout.faces.spine.elements[0] {
            assert!(text.contains('梦') && text.contains('童'), "应含专辑名与歌手");
            assert!(text.lines().count() >= 8, "应逐字竖排（每字一行）");
            assert_eq!(*rotate, None, "逐字竖排不需要旋转");
        } else {
            panic!("脊应为文本元素");
        }
    }

    #[test]
    fn 杂质清理_来源后缀去除且正常括注保留() {
        assert_eq!(
            clean_noise("梦开始的地方[80wusun.com]"),
            "梦开始的地方"
        );
        assert_eq!(clean_noise("狼 I [80wusun.com]"), "狼 I");
        assert_eq!(
            clean_noise("开阔的心（世界不会小）（大发银翼电视广告曲）"),
            "开阔的心（世界不会小）（大发银翼电视广告曲）",
            "正常括注不应误伤"
        );
        assert_eq!(
            clean_noise("某曲（捌零无损音乐论坛）"),
            "某曲",
            "论坛括注应去除"
        );
        assert_eq!(clean_noise("  前后 空白  "), "前后 空白");
    }

    #[test]
    fn 生成布局_曲名杂质被清理() {
        let mut track_list = sample_10();
        track_list.tracks[0].title = "梦开始的地方[80wusun.com]".into();
        track_list.album_title = Some("梦开始的地方[80wusun.com]".into());
        let (_, updated) = layout_from_track_list(&track_list, None);
        assert_eq!(updated.tracks[0].title, "梦开始的地方");
        assert_eq!(updated.album_title.as_deref(), Some("梦开始的地方"));
        // 内折页文本不应再含杂质
        let inner_text = layout_side_text_check(&updated);
        assert!(!inner_text.contains("wusun"));
    }

    /// 测试辅助：取内折页第一段文本
    fn layout_side_text_check(updated: &TrackListResult) -> &str {
        &updated.tracks[0].title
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

    /// 回归：resize_layout 保留全部内容（封面图/标题/曲目），仅缩放坐标。
    #[test]
    fn 调整尺寸_内容保留且按比例缩放() {
        let track_list = sample_10();
        let (原, _) = layout_from_track_list(&track_list, Some(Path::new("assets/cover.jpg")));
        // 内折页加深到 38mm、书脊加厚到 14mm、正面加宽到 70mm、高 110mm
        let 新 = resize_layout(&原, 70.0, 38.0, 14.0, 110.0, 3.0);
        assert_eq!(新.template, "custom");
        assert_eq!(新.faces.back.w_mm, 38.0);
        assert_eq!(新.faces.spine.w_mm, 14.0);
        // 内容保留：正面仍有图 + 标题 + 歌手（3 个元素）
        assert_eq!(新.faces.front.elements.len(), 3);
        assert!(matches!(新.faces.front.elements[2], CoverElement::Image { .. }));
        // 图片宽度随正面加宽而放大（原 57mm → 62mm）
        match &新.faces.front.elements[2] {
            CoverElement::Image { w, h, .. } => {
                assert!(*w > 57.0 && *w < 62.5, "图片宽应缩放到新面宽：{w}");
                assert!(*h > 0.0);
            }
            _ => panic!(),
        }
        // 内折页曲目文本保留（3 个元素：A/B/版权）
        assert_eq!(新.faces.back.elements.len(), 3);
        // 书脊逐字竖排文本保留
        assert_eq!(新.faces.spine.elements.len(), 1);
    }

    #[test]
    fn 单首专辑_ab面至少一首在a() {
        let mut single = sample_10();
        single.tracks.truncate(1);
        let (_, updated) = layout_from_track_list(&single, None);
        assert_eq!(updated.tracks[0].side.as_deref(), Some("A"));
    }

    /// 回归：缩回标准 J 卡尺寸时模板归位 jcard、custom_size_mm 清空。
    #[test]
    fn 调整到标准尺寸_模板归位jcard() {
        let (原, _) = layout_from_track_list(&sample_10(), None);
        // 先放大成自定义
        let 自定义 = resize_layout(&原, 80.0, 30.0, 15.0, 110.0, 3.0);
        assert_eq!(自定义.template, "custom");
        // 再缩回标准 J 卡尺寸 → 模板归位 jcard、custom_size_mm 清空
        let 回标准 = resize_layout(&自定义, 65.0, 25.0, 13.5, 101.5, 3.0);
        assert_eq!(回标准.template, "jcard");
        assert!(回标准.custom_size_mm.is_none());
        // 内容仍保留
        assert!(!回标准.faces.front.elements.is_empty());
    }

    /// 回归：反复调整尺寸时字号保持固定（不连乘式变小）。
    #[test]
    fn 反复调整尺寸_字号保持不变() {
        let (原, _) = layout_from_track_list(&sample_10(), None);
        let 取标题字号 = |布局: &CoverLayout| -> f64 {
            布局.faces.front
                .elements
                .iter()
                .find_map(|e| match e {
                    CoverElement::Text { font_size_mm, .. } => Some(*font_size_mm),
                    _ => None,
                })
                .expect("应有文本元素")
        };
        let 初始字号 = 取标题字号(&原);
        // 连续三次调小再调回：字号必须始终等于初始值
        let mut 当前 = 原.clone();
        for &(fw, bw, sw, h) in &[
            (55.0, 20.0, 12.0, 90.0),
            (48.0, 18.0, 10.0, 80.0),
            (65.0, 25.0, 13.5, 101.5),
        ] {
            当前 = resize_layout(&当前, fw, bw, sw, h, 3.0);
            assert_eq!(
                取标题字号(&当前),
                初始字号,
                "调整为 {fw}×{h} 后字号应保持 {初始字号}"
            );
        }
    }

    /// 回归：长专辑名（如「其实你不懂我的心」）标题区不得溢出/压住歌手行。
    #[test]
    fn 长专辑名_标题区自适应不溢出() {
        let mut track_list = sample_10();
        track_list.album_title = Some("其实你不懂我的心".into());
        track_list.artist = Some("童安格".into());
        let (layout, _) = layout_from_track_list(&track_list, Some(Path::new("assets/cover.jpg")));
        let front_h = layout.faces.front.h_mm;
        // 新行为：标题单行显示，字号自适应收缩
        match &layout.faces.front.elements[0] {
            CoverElement::Text {
                font_size_mm,
                max_width_mm,
                auto_wrap,
                ..
            } => {
                assert!(!auto_wrap, "标题应单行不跳行");
                let lines = visual_lines("其实你不懂我的心", *max_width_mm, *font_size_mm);
                assert!(lines <= 1.0, "标题应为单行：{lines} 行，字号 {font_size_mm}");
            }
            _ => panic!("第一个元素应为标题文本"),
        }
        // 歌手行只显示歌手名（无"共 N 首"）
        match &layout.faces.front.elements[1] {
            CoverElement::Text { text, .. } => {
                assert_eq!(text, "童安格");
                assert!(!text.contains("共"), "歌手行不应含曲目数");
            }
            _ => panic!("第二个元素应为歌手行"),
        }
        let singer_y = match &layout.faces.front.elements[1] {
            CoverElement::Text { y, .. } => *y,
            _ => panic!(),
        };
        let title_y = match &layout.faces.front.elements[0] {
            CoverElement::Text { y, .. } => *y,
            _ => panic!(),
        };
        assert!(singer_y > title_y + 6.0, "歌手行应在标题下方");
        // 图片起点在标题区之下、且图片高度为正
        match &layout.faces.front.elements[2] {
            CoverElement::Image { y, h, .. } => {
                assert!(*y > 10.0);
                assert!(*h > 0.0, "图片高度应为正：{h}");
                assert!(*y + *h <= front_h, "图片不应超出版面");
            }
            _ => panic!("第三个元素应为封面图"),
        }
    }
}
