//! CoverLayout → SVG 编译器（预览与导出同源，T1.5 落地）。
//!
//! - 单位换算：布局数据为 mm，SVG viewBox 用 px（1mm = 96/25.4 px，CSS 标准），
///   并通过 width/height 属性声明物理毫米尺寸，保证 1:1 打印；
/// - 展开图顺序：背面 | 折线 | 脊 | 折线 | 正面（与实物展开一致）；
/// - 折线/出血标记受 show_marks 控制；
/// - 文本：按 maxWidthMm 估算自动换行（CJK 按字宽、拉丁按 0.55 字宽），
///   支持左/中/右对齐；XML 特殊字符全部转义。

use std::fmt::Write as _;

use crate::album::model::{CoverElement, CoverFace, CoverLayout};
use crate::cover::templates::{jcard_total_height_mm, jcard_total_width_mm};

/// 1mm 对应 px（CSS 参考像素）。
pub const PX_PER_MM: f64 = 96.0 / 25.4;

/// XML 特殊字符转义（曲名含 & < > " ' 时不破坏 SVG）。
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 估算单行像素宽度：CJK 及全角按 fontSizePx，其余按 0.55×。
fn text_width_px(text: &str, font_size_px: f64) -> f64 {
    text.chars()
        .map(|ch| {
            if is_wide(ch) {
                font_size_px
            } else {
                font_size_px * 0.55
            }
        })
        .sum()
}

fn is_wide(ch: char) -> bool {
    matches!(ch as u32,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD
    )
}

/// 按 maxWidthPx 贪心换行；返回行列表（auto_wrap=false 时原样单行）。
pub fn wrap_text(text: &str, max_width_px: f64, font_size_px: f64, auto_wrap: bool) -> Vec<String> {
    // 显式换行符始终生效（书脊逐字竖排依赖此行为，即使 auto_wrap=false）
    if text.contains('\n') {
        return text.split('\n').map(|s| s.to_string()).collect();
    }
    if !auto_wrap || max_width_px <= 0.0 {
        return vec![text.to_string()];
    }
    let mut lines = vec![];
    let mut current = String::new();
    for ch in text.chars() {
        if ch == '\n' {
            lines.push(std::mem::take(&mut current));
            continue;
        }
        let candidate = format!("{current}{ch}");
        if text_width_px(&candidate, font_size_px) > max_width_px && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        current.push(ch);
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// 把布局编译为完整 SVG 字符串。
pub fn layout_to_svg(layout: &CoverLayout) -> String {
    let bleed = layout.bleed_mm.max(0.0);
    let total_w_mm = jcard_total_width_mm(layout) + bleed * 2.0;
    let total_h_mm = jcard_total_height_mm(layout) + bleed * 2.0;
    let scale = PX_PER_MM;
    let width_px = total_w_mm * scale;
    let height_px = total_h_mm * scale;

    let mut svg = String::with_capacity(4096);
    writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" \
         width=\"{total_w_mm:.2}mm\" height=\"{total_h_mm:.2}mm\" \
         viewBox=\"0 0 {width_px:.2} {height_px:.2}\">"
    )
    .unwrap();
    // 背景（出血区外用浅灰标识裁切外区域）
    writeln!(svg, "<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>").unwrap();

    // 各面横向排布（含出血偏移）：背 | 脊 | 正
    let mut x_mm = bleed;
    write_face(&mut svg, &layout.faces.back, x_mm, bleed, layout);
    x_mm += layout.faces.back.w_mm;
    write_face(&mut svg, &layout.faces.spine, x_mm, bleed, layout);
    x_mm += layout.faces.spine.w_mm;
    write_face(&mut svg, &layout.faces.front, x_mm, bleed, layout);

    // 折线（相邻面分界，虚线）
    if layout.show_marks {
        let fold_xs = [
            bleed + layout.faces.back.w_mm,
            bleed + layout.faces.back.w_mm + layout.faces.spine.w_mm,
        ];
        for fold_x in fold_xs {
            writeln!(
                svg,
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" \
                 stroke=\"#999999\" stroke-width=\"0.3\" stroke-dasharray=\"4 3\"/>",
                fold_x * scale,
                bleed * scale,
                fold_x * scale,
                (bleed + total_h_mm - bleed * 2.0) * scale
            )
            .unwrap();
        }
        // 出血线（外框虚线）
        writeln!(
            svg,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" \
             fill=\"none\" stroke=\"#cccccc\" stroke-width=\"0.3\" stroke-dasharray=\"2 2\"/>",
            bleed * scale,
            bleed * scale,
            (total_w_mm - bleed * 2.0) * scale,
            (total_h_mm - bleed * 2.0) * scale
        )
        .unwrap();
    }

    writeln!(svg, "</svg>").unwrap();
    svg
}

/// 写一个面（含其全部元素），坐标平移 (x_offset_mm, y_offset_mm)。
fn write_face(svg: &mut String, face: &CoverFace, x_offset_mm: f64, y_offset_mm: f64, layout: &CoverLayout) {
    let scale = PX_PER_MM;
    let ox = x_offset_mm * scale;
    let oy = y_offset_mm * scale;
    // 面底色（极浅，便于肉眼分辨版面；导出时可后续去除）
    writeln!(
        svg,
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"#fdfdfd\"/>",
        ox,
        oy,
        face.w_mm * scale,
        face.h_mm * scale
    )
    .unwrap();
    for element in &face.elements {
        write_element(svg, element, ox, oy, layout);
    }
}

fn write_element(svg: &mut String, element: &CoverElement, ox: f64, oy: f64, layout: &CoverLayout) {
    let scale = PX_PER_MM;
    match element {
        CoverElement::Image {
            src,
            x,
            y,
            w,
            h,
            crop,
        } => {
            // 图片以 <image> + clipPath 实现裁剪：
            // scale>1 时放大并居中偏移（offsetX/Y 为负向偏移量，mm）。
            let clip_id = format!("clip-{}-{}", escape_id(src), src.len());
            let px = ox + x * scale;
            let py = oy + y * scale;
            let pw = w * scale;
            let ph = h * scale;
            writeln!(
                svg,
                "<defs><clipPath id=\"{clip_id}\"><rect x=\"{px:.2}\" y=\"{py:.2}\" \
                 width=\"{pw:.2}\" height=\"{ph:.2}\"/></clipPath></defs>"
            )
            .unwrap();
            let draw_w = pw * crop.scale;
            let draw_h = ph * crop.scale;
            let draw_x = px + (pw - draw_w) / 2.0 + crop.offset_x * scale;
            let draw_y = py + (ph - draw_h) / 2.0 + crop.offset_y * scale;
            // 预览/导出同源：本地图片读入并转 data URI 内嵌，
            // 否则浏览器内联渲染的 SVG 无法解析磁盘路径（显示破图占位符）。
            let href = image_to_data_uri(src);
            writeln!(
                svg,
                "<image href=\"{}\" x=\"{draw_x:.2}\" y=\"{draw_y:.2}\" \
                 width=\"{draw_w:.2}\" height=\"{draw_h:.2}\" \
                 clip-path=\"url(#{clip_id})\" preserveAspectRatio=\"none\"/>",
                href
            )
            .unwrap();
        }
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
            let font_px = font_size_mm * scale;
            let max_px = max_width_mm * scale;
            let lines = wrap_text(text, max_px, font_px, *auto_wrap);
            let anchor = match align.as_str() {
                "center" => "middle",
                "right" => "end",
                _ => "start",
            };
            let line_height = font_px * 1.35;
            let anchor_x = ox + x * scale;
            let anchor_y = oy + y * scale;
            for (i, line) in lines.iter().enumerate() {
                // 旋转：围绕文本锚点顺时针旋转 rotate 度（-90 = 竖排自上而下）
                let transform = match rotate {
                    Some(angle) if *angle != 0.0 => format!(
                        "transform=\"rotate({angle} {anchor_x:.2} {anchor_y:.2})\""
                    ),
                    _ => String::new(),
                };
                writeln!(
                    svg,
                    "<text x=\"{anchor_x:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{font_px:.2}\" \
                     fill=\"{}\" text-anchor=\"{anchor}\" {transform} \
                     dominant-baseline=\"alphabetic\">{}</text>",
                    anchor_y + i as f64 * line_height,
                    escape_xml(font_family),
                    escape_xml(color),
                    escape_xml(line)
                )
                .unwrap();
            }
        }
        CoverElement::Divider {
            x,
            y,
            length_mm,
            thickness_mm,
        } => {
            writeln!(
                svg,
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"#222222\"/>",
                ox + x * scale,
                oy + y * scale,
                length_mm * scale,
                thickness_mm.max(0.1) * scale
            )
            .unwrap();
        }
    }
    let _ = layout; // 预留：custom 模板差异化渲染
}

/// 把图片路径转为 data URI（base64 内嵌）。
/// 读文件失败时回退原始路径转义串（导出链路 resvg 仍可读磁盘路径；
/// 浏览器预览链路失败时显示破图，由调用方提示）。
pub fn image_to_data_uri(src: &str) -> String {
    use base64::Engine as _;
    let path = std::path::Path::new(src);
    let Ok(bytes) = std::fs::read(path) else {
        return escape_xml(src);
    };
    let mime = match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// 把任意字符串转为合法 SVG id（仅字母数字与连字符）。
fn escape_id(input: &str) -> String {
    input
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::model::{CoverFaces, SizeMm};
    use crate::cover::templates::{custom_layout, default_jcard_layout};

    #[test]
    fn xml转义_特殊字符不破坏结构() {
        assert_eq!(escape_xml("A & B"), "A &amp; B");
        assert_eq!(escape_xml("<script>"), "&lt;script&gt;");
        assert_eq!(escape_xml("\"quoted\" 'x'"), "&quot;quoted&quot; &apos;x&apos;");
    }

    #[test]
    fn 文本换行_cjk与拉丁混排() {
        // 10px 字号：CJK 宽 10，拉丁约 5.5
        let lines = wrap_text("专辑名称很长需要换行abc", 50.0, 10.0, true);
        assert!(lines.len() >= 2, "应换行：{lines:?}");
        for line in &lines {
            assert!(text_width_px(line, 10.0) <= 50.0 + 10.0);
        }
        // auto_wrap=false 不换行
        assert_eq!(wrap_text("一段很长的文字", 10.0, 10.0, false).len(), 1);
        // 显式换行符
        assert_eq!(wrap_text("甲\n乙", 100.0, 10.0, true), vec!["甲", "乙"]);
    }

    #[test]
    fn 默认j卡svg_结构正确() {
        let layout = default_jcard_layout();
        let svg = layout_to_svg(&layout);
        assert!(svg.starts_with("<svg"));
        assert!(svg.ends_with("</svg>\n"));
        // 三个面底色矩形（白底 + 3 个面）
        assert_eq!(svg.matches("fill=\"#fdfdfd\"").count(), 3);
        // show_marks=true：2 条折线 + 1 个出血框
        assert_eq!(svg.matches("stroke-dasharray").count(), 3);
        // 中文专辑名正常输出（不转码为乱码）
        assert!(svg.contains("专辑名"));
        // 总尺寸声明（磁带三折页）：宽 = 3+25+13.5+65+3 = 109.5mm，高 = 3+101.5+3 = 107.5mm
        assert!(svg.contains("width=\"109.50mm\""));
        assert!(svg.contains("height=\"107.50mm\""));
    }

    #[test]
    fn 折线开关差异() {
        let mut layout = default_jcard_layout();
        let with_marks = layout_to_svg(&layout);
        layout.show_marks = false;
        let without = layout_to_svg(&layout);
        assert!(with_marks.matches("stroke-dasharray").count() > without.matches("stroke-dasharray").count());
        assert_eq!(without.matches("stroke-dasharray").count(), 0);
    }

    #[test]
    fn 含特殊字符曲名_转义后svg合法() {
        let mut layout = default_jcard_layout();
        layout.faces.front.elements[0] = CoverElement::Text {
            text: "Rock & Roll <live>".into(),
            x: 61.0,
            y: 108.0,
            font_family: "Noto Sans SC".into(),
            font_size_mm: 7.0,
            color: "#111111".into(),
            align: "center".into(),
            max_width_mm: 110.0,
            auto_wrap: true,
            rotate: None,
        };
        let svg = layout_to_svg(&layout);
        assert!(svg.contains("Rock &amp; Roll &lt;live&gt;"));
        assert!(!svg.contains("Roll <live>"));
    }

    #[test]
    fn custom模板_尺寸生效() {
        let layout = custom_layout(140.0, 100.0, 3.0);
        let svg = layout_to_svg(&layout);
        // 宽 = 3+100(背脊重算：back140+spine12+front140)+3 → 258? 见 jcard_total_width_mm
        let expected_w = 3.0 + layout.faces.back.w_mm + layout.faces.spine.w_mm + layout.faces.front.w_mm + 3.0;
        assert!(svg.contains(&format!("width=\"{expected_w:.2}mm\"")));
        assert!(svg.contains(&format!("height=\"{:.2}mm\"", 3.0 + 100.0 + 3.0)));
        // customSize 记录在布局中
        assert!(layout.custom_size_mm == Some(SizeMm { width: 140.0, height: 100.0 }));
    }

    #[test]
    fn 图片与分割线元素_正常编译() {
        let mut layout = default_jcard_layout();
        layout.faces.front.elements.push(CoverElement::Image {
            src: "assets/cover.jpg".into(),
            x: 0.0,
            y: 0.0,
            w: 122.0,
            h: 122.0,
            crop: crate::cover::templates::default_crop(),
        });
        layout.faces.front.elements.push(CoverElement::Divider {
            x: 5.0,
            y: 100.0,
            length_mm: 112.0,
            thickness_mm: 0.4,
        });
        let svg = layout_to_svg(&layout);
        assert!(svg.contains("<image href=\"assets/cover.jpg\""));
        assert!(svg.contains("clip-path="));
        assert!(svg.contains("<rect") && svg.matches("<rect").count() >= 5);
    }

    #[test]
    fn 图片路径转data_uri_真实文件内嵌成功() {
        let dir = std::env::temp_dir().join(format!(
            "tape-svg-datauri-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny.png");
        // 1×1 透明 PNG
        let png: [u8; 67] = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156, 99, 0, 1, 0,
            0, 5, 0, 1, 13, 10, 45, 180, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        std::fs::write(&path, png).unwrap();
        let uri = image_to_data_uri(&path.to_string_lossy());
        assert!(uri.starts_with("data:image/png;base64,"), "应为 PNG data URI");
        // 不存在的文件回退为转义路径（不 panic）
        let fallback = image_to_data_uri("/tmp/不存在的图-12345.png");
        assert!(fallback.contains("不存在的图"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 空面布局_不panic且svg闭合() {
        let layout = CoverLayout {
            template: "custom".into(),
            custom_size_mm: None,
            custom_face_widths_mm: None,
            bleed_mm: 0.0,
            show_marks: false,
            faces: CoverFaces {
                front: crate::album::model::CoverFace {
                    w_mm: 10.0,
                    h_mm: 10.0,
                    elements: vec![],
                },
                back: crate::album::model::CoverFace {
                    w_mm: 10.0,
                    h_mm: 10.0,
                    elements: vec![],
                },
                spine: crate::album::model::CoverFace {
                    w_mm: 5.0,
                    h_mm: 10.0,
                    elements: vec![],
                },
            },
        };
        let svg = layout_to_svg(&layout);
        assert!(svg.ends_with("</svg>\n"));
    }
}
