//! export：PNG / JPG / PDF 导出（FR4，T1.7 落地）。
//!
//! 统一入口 `export_cover`：CoverLayout + ExportOptions → 光栅化（cover::raster）
//! → 按格式编码写出。文件名规则：`<专辑名>-封面-<规格>-<DPI>dpi.<ext>`。

use std::path::Path;

use crate::album::model::{CoverLayout, ExportOptions, ExportResult};

pub mod jpeg;
pub mod pdf;
pub mod png;

/// 文件名清洗：路径分隔符与非法字符替换为下划线，去首尾空白与点。
pub fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => ch,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    if trimmed.is_empty() {
        "未命名".to_string()
    } else {
        trimmed
    }
}

/// 规格名（文件名用）：jcard → "J卡"，custom → "自定义"。
pub fn template_label(layout: &CoverLayout) -> &'static str {
    match layout.template.as_str() {
        "jcard" => "J卡",
        _ => "自定义",
    }
}

/// 导出文件名（不含目录）：`<专辑名>-封面-<规格>-<DPI>dpi.<ext>`。
pub fn export_filename(layout: &CoverLayout, album_title: Option<&str>, dpi: u32, ext: &str) -> String {
    let album = sanitize_filename(album_title.unwrap_or("未命名专辑"));
    format!("{album}-封面-{}-{dpi}dpi.{ext}", template_label(layout))
}

/// 版面总尺寸（mm，含出血）。
pub fn total_size_mm(layout: &CoverLayout) -> (f64, f64) {
    let width = layout.faces.back.w_mm + layout.faces.spine.w_mm + layout.faces.front.w_mm
        + layout.bleed_mm * 2.0;
    let height = layout
        .faces
        .front
        .h_mm
        .max(layout.faces.back.h_mm)
        .max(layout.faces.spine.h_mm)
        + layout.bleed_mm * 2.0;
    (width, height)
}

/// 收集低分辨率源图警告（T3.2，FR4-3）：不阻断导出，仅提示。
fn 导出前校验(layout: &CoverLayout, dpi: u32) -> Vec<String> {
    crate::cover::quality::校验布局图片(layout, dpi)
}

/// 统一导出入口。`album_title` 用于文件名；输出目录不可写等错误映射为中文。
pub fn export_cover(
    layout: &CoverLayout,
    options: &ExportOptions,
    album_title: Option<&str>,
) -> Result<ExportResult, String> {
    let (width_mm, height_mm) = total_size_mm(layout);
    let svg = crate::cover::svg::layout_to_svg(layout);
    let raster = crate::cover::raster::rasterize(&svg, width_mm, height_mm, options.dpi)?;

    // 输出路径：options.outputPath 为目录时按文件名规则生成
    let out = Path::new(&options.output_path);
    let target = if out.is_dir() {
        let ext = options.format.as_str();
        out.join(export_filename(layout, album_title, options.dpi, ext))
    } else {
        out.to_path_buf()
    };
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(format!("输出目录不存在：{}", parent.display()));
        }
    }

    match options.format.as_str() {
        "png" => png::write_png(&target, &raster.pixels, raster.width, raster.height)?,
        "jpg" => jpeg::write_jpeg(&target, &raster.pixels, raster.width, raster.height)?,
        "pdf" => pdf::write_pdf(
            &target,
            &raster.pixels,
            raster.width,
            raster.height,
            width_mm,
            height_mm,
            options.dpi,
            options.include_marks,
        )?,
        other => return Err(format!("不支持的导出格式：{other}")),
    }

    let file_size_bytes = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);

    Ok(ExportResult {
        path: target.to_string_lossy().to_string(),
        pixel_width: raster.width,
        pixel_height: raster.height,
        file_size_bytes,
        warnings: 导出前校验(layout, options.dpi),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::templates::default_jcard_layout;

    #[test]
    fn 文件名清洗_非法字符替换() {
        assert_eq!(sanitize_filename("梦开始的地方"), "梦开始的地方");
        assert_eq!(sanitize_filename("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize_filename("..."), "未命名");
        assert_eq!(sanitize_filename("  两端空白  "), "两端空白");
        assert_eq!(sanitize_filename("..隐藏.."), "隐藏");
    }

    #[test]
    fn 导出文件名_规则正确() {
        let layout = default_jcard_layout();
        assert_eq!(
            export_filename(&layout, Some("梦开始的地方"), 300, "pdf"),
            "梦开始的地方-封面-J卡-300dpi.pdf"
        );
        assert_eq!(
            export_filename(&layout, None, 150, "png"),
            "未命名专辑-封面-J卡-150dpi.png"
        );
    }

    #[test]
    fn 版面总尺寸_含出血() {
        let layout = default_jcard_layout();
        let (w, h) = total_size_mm(&layout);
        // 磁带三折页：3 + 25 + 13.5 + 65 + 3 = 109.5；3 + 101.5 + 3 = 107.5
        assert!((w - 109.5).abs() < 0.01);
        assert!((h - 107.5).abs() < 0.01);
    }

    #[test]
    fn 不支持的格式_中文错误() {
        let layout = default_jcard_layout();
        let options = ExportOptions {
            format: "tiff".into(),
            dpi: 72,
            include_marks: false,
            output_path: "/tmp".into(),
        };
        let err = export_cover(&layout, &options, None).unwrap_err();
        assert!(err.contains("不支持的导出格式"), "错误应为中文：{err}");
    }

    /// 集成测试：PNG/PDF 导出文件存在、像素尺寸正确（低 DPI 加速）。
    #[test]
    fn 集成_png与pdf导出() {
        let dir = std::env::temp_dir().join(format!(
            "tape-export-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let layout = default_jcard_layout();
        for format in ["png", "pdf"] {
            let options = ExportOptions {
                format: format.into(),
                dpi: 96,
                include_marks: true,
                output_path: dir.to_string_lossy().to_string(),
            };
            let result = export_cover(&layout, &options, Some("测试专辑")).unwrap();
            assert!(std::path::Path::new(&result.path).exists(), "{format} 文件应存在");
            assert!(result.pixel_width > 0 && result.pixel_height > 0);
            assert!(result.file_size_bytes > 0, "{format} 应报告非零文件大小");
            let expected_w = (109.5f64 * 96.0 / 25.4).round() as u32;
            assert_eq!(result.pixel_width, expected_w, "{format} 像素宽应正确");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 集成测试（T3.2）：低分辨率源图导出仍成功且返回 warnings。
    #[test]
    fn 集成_低分辨率源图导出成功并附警告() {
        let dir = std::env::temp_dir().join(format!(
            "tape-export-lowdpi-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // 100×100 PNG 放在 107mm 宽的图片位 → 有效 DPI ≈ 23.7，远低于 300
        let 图 = dir.join("low.jpg");
        let img = image::RgbImage::from_pixel(100, 100, image::Rgb([10u8, 20, 30]));
        img.save_with_format(&图, image::ImageFormat::Jpeg).unwrap();

        let mut layout = default_jcard_layout();
        layout.faces.front.elements.push(crate::album::model::CoverElement::Image {
            src: 图.to_string_lossy().to_string(),
            x: 4.0,
            y: 4.0,
            w: 107.0,
            h: 100.0,
            crop: crate::album::model::CoverCrop { offset_x: 0.0, offset_y: 0.0, scale: 1.0 },
        });

        let options = ExportOptions {
            format: "png".into(),
            dpi: 300,
            include_marks: false,
            output_path: dir.to_string_lossy().to_string(),
        };
        let result = export_cover(&layout, &options, Some("低分测试")).unwrap();
        assert!(std::path::Path::new(&result.path).exists(), "低分图导出仍应成功");
        assert!(!result.warnings.is_empty(), "应附低分辨率警告");
        assert!(result.warnings[0].contains("low.jpg"), "警告应含文件名");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
