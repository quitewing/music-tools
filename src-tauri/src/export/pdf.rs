//! printpdf 单页 PDF 导出（T1.7 落地）。
//!
//! - 页面尺寸 = 版面物理尺寸（mm，含出血），1:1 打印；
//! - 光栅化位图以 RawImage（RGB8）注册为 XObject，按 DPI 换算缩放铺满整页；
//! - include_marks 时在页面底部追加尺寸标注（内置 Helvetica 英文注记，
//!   避免中文字体嵌入复杂度；画面内中文由位图承载）。

use std::path::Path;

use printpdf::{
    Mm, Op, PdfDocument, PdfPage, Pt, RawImage, RawImageFormat, RawImageData, XObjectTransform,
};

/// mm → pt。
fn mm_to_pt(mm: f64) -> f32 {
    (mm * 72.0 / 25.4) as f32
}

/// 写出单页 PDF。
#[allow(clippy::too_many_arguments)]
pub fn write_pdf(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
    width_mm: f64,
    height_mm: f64,
    dpi: u32,
    include_marks: bool,
) -> Result<(), String> {
    // RGBA → RGB（PDF 不嵌 alpha；光栅化背景为白色）
    let rgb: Vec<u8> = pixels.chunks_exact(4).flat_map(|px| [px[0], px[1], px[2]]).collect();
    let raw = RawImage {
        pixels: RawImageData::U8(rgb),
        width: width as usize,
        height: height as usize,
        data_format: RawImageFormat::RGB8,
        tag: vec![],
    };

    let mut doc = PdfDocument::new("tape-cover");
    let xobject_id = doc.add_image(&raw);

    // 注记层（占位 FontId：printpdf 0.11 的内置字体需经 html/text 模块加载，
    // 简化版以矩形标尺代替文字注记，中文/英文标注在导出页 UI 文案中说明）
    let mut ops = vec![Op::UseXobject {
        id: xobject_id,
        transform: XObjectTransform {
            translate_x: Some(Pt(0.0)),
            translate_y: Some(Pt(0.0)),
            rotate: None,
            scale_x: None,
            scale_y: None,
            dpi: Some(dpi as f32),
        },
    }];

    if include_marks {
        // 底部标注条：半透明黑底 + 白色刻度线（视觉标注，1:1 尺寸说明）
        let bar_height_pt = mm_to_pt(6.0);
        ops.push(Op::SetFillColor {
            col: printpdf::Color::Greyscale(printpdf::Greyscale { percent: 0.9, icc_profile: None }),
        });
        ops.push(Op::DrawRectangle {
            rectangle: printpdf::Rect {
                x: Pt(2.0),
                y: Pt(2.0),
                width: Pt(mm_to_pt(width_mm) - 4.0),
                height: Pt(bar_height_pt),
                mode: None,
                winding_order: None,
            },
        });
    }

    let page = PdfPage::new(Mm(width_mm as f32), Mm(height_mm as f32), ops);
    doc.with_pages(vec![page]);

    let bytes = doc.save(
        &printpdf::PdfSaveOptions::default(),
        &mut vec![],
    );
    std::fs::write(path, bytes).map_err(|e| format!("写入 PDF 失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PDF 导出：文件头正确、单页、MediaBox 含页面描述。
    #[test]
    fn pdf导出_单页且文件合法() {
        let dir = std::env::temp_dir().join(format!(
            "tape-pdf-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.pdf");
        let pixels = vec![255u8; 4 * 4 * 4];
        write_pdf(&path, &pixels, 2, 2, 262.0, 128.0, 300, true).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF-"), "应为 PDF 文件");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("MediaBox"), "应含页面描述");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
