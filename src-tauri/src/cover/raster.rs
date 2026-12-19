//! resvg 光栅化与 SVG 合法性校验（T1.7 落地）。
//!
//! - 字体：fontdb 扫描系统字体目录（macOS/Windows/Linux 常规位置），
///   优先匹配布局中声明的 fontFamily（如 Noto Sans SC / PingFang SC），
///   找不到时回退系统默认 sans-serif；
/// - DPI：SVG 以 mm 声明物理尺寸，resvg 按 96dpi 基准缩放，
///   目标像素 = mm × dpi / 25.4。

use std::sync::Arc;

use resvg::usvg;

/// 校验 SVG 字符串可被 resvg 解析（不实际出图，速度快）。
pub fn validate_svg(svg: &str) -> Result<(), String> {
    let tree = parse_tree(svg)?;
    let _ = resvg::tiny_skia::Pixmap::new(
        tree.size().width().max(1.0) as u32,
        tree.size().height().max(1.0) as u32,
    )
    .ok_or_else(|| "无法创建渲染画布".to_string())?;
    Ok(())
}

/// 构建带系统字体的 usvg 渲染树。
fn parse_tree(svg: &str) -> Result<usvg::Tree, String> {
    let mut fontdb = fontdb::Database::new();
    加载系统字体(&mut fontdb);
    let mut options = usvg::Options::default();
    options.fontdb = std::sync::Arc::new(fontdb);
    usvg::Tree::from_str(svg, &options).map_err(|e| format!("SVG 解析失败：{e}"))
}

/// 扫描常见系统字体目录（不存在时静默跳过）。
fn 加载系统字体(db: &mut fontdb::Database) {
    #[cfg(target_os = "macos")]
    let 用户字体 = std::env::var("HOME")
        .map(|h| format!("{h}/Library/Fonts"))
        .unwrap_or_else(|_| "/nonexistent".into());
    #[cfg(target_os = "macos")]
    let 目录列表 = [
        "/System/Library/Fonts",
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts",
        用户字体.as_str(),
    ];
    #[cfg(target_os = "windows")]
    let 目录列表 = [r"C:\Windows\Fonts"];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let 目录列表 = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
    ];
    for dir in 目录列表 {
        db.load_fonts_dir(dir);
    }
}

/// 把 SVG 按目标 DPI 光栅化为 RGBA 像素（返回像素与宽高）。
#[derive(Debug)]
pub struct Rasterized {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// 从 SVG 声明的物理尺寸（mm）换算目标像素：px = mm × dpi / 25.4。
pub fn mm_to_px(mm: f64, dpi: u32) -> u32 {
    (mm * dpi as f64 / 25.4).round() as u32
}

/// 光栅化：layout 已由 svg.rs 编译为字符串；dpi 决定输出像素。
pub fn rasterize(svg: &str, width_mm: f64, height_mm: f64, dpi: u32) -> Result<Rasterized, String> {
    let tree = parse_tree(svg)?;
    let target_w = mm_to_px(width_mm, dpi);
    let target_h = mm_to_px(height_mm, dpi);
    if target_w == 0 || target_h == 0 {
        return Err("输出像素为 0，请检查 DPI 与版面尺寸".to_string());
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(target_w, target_h)
        .ok_or_else(|| "无法创建渲染画布（尺寸过大？）".to_string())?;
    // SVG viewBox 基于 96dpi；缩放到目标像素：scale = 目标px / (mm × 96/25.4)
    let base = (width_mm * 96.0 / 25.4).max(1.0);
    let scale = target_w as f64 / base;
    {
        let mut target = pixmap.as_mut();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32),
            &mut target,
        );
    }
    Ok(Rasterized {
        pixels: pixmap.take(),
        width: target_w,
        height: target_h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::svg::layout_to_svg;
    use crate::cover::templates::default_jcard_layout;

    /// 集成校验：preview_cover 的产物可被 resvg 解析（DoD 要求）。
    #[test]
    fn 默认j卡svg_可被resvg解析() {
        let svg = layout_to_svg(&default_jcard_layout());
        validate_svg(&svg).expect("SVG 应可被 resvg 解析");
    }

    #[test]
    fn 非法svg_返回中文错误() {
        let err = validate_svg("<svg><unclosed>").unwrap_err();
        assert!(err.contains("SVG 解析失败"), "错误应为中文：{err}");
    }

    #[test]
    fn dpi像素换算_300dpi与265mm() {
        // 265mm × 300 / 25.4 ≈ 3130（开发计划口径 ±1）
        assert!((mm_to_px(265.0, 300) as i64 - 3130).abs() <= 1);
        assert_eq!(mm_to_px(25.4, 300), 300);
        assert_eq!(mm_to_px(0.0, 300), 0);
    }

    #[test]
    fn 光栅化_输出像素尺寸正确() {
        let layout = default_jcard_layout();
        let svg = layout_to_svg(&layout);
        // 262×128mm @ 150dpi（测试用低 DPI 加快速度）
        let result = rasterize(&svg, 262.0, 128.0, 150).unwrap();
        assert_eq!(result.width, mm_to_px(262.0, 150));
        assert_eq!(result.height, mm_to_px(128.0, 150));
        assert_eq!(result.pixels.len(), (result.width * result.height * 4) as usize);
    }

    #[test]
    fn 光栅化_零像素报错中文() {
        let svg = layout_to_svg(&default_jcard_layout());
        let err = rasterize(&svg, 0.0, 10.0, 300).unwrap_err();
        assert!(err.contains("像素为 0"), "错误应为中文：{err}");
    }
}
