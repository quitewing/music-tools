//! resvg 光栅化与 SVG 合法性校验（T1.5 先落地"SVG 可被 resvg 解析"的集成校验，
//! 完整位图光栅化与字体嵌入在 T1.7 实现）。

/// 校验 SVG 字符串可被 resvg 解析（为 T1.7 导出铺路）。
/// 只构建渲染树并尝试创建画布，不实际出图，速度快。
pub fn validate_svg(svg: &str) -> Result<(), String> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options)
        .map_err(|e| format!("SVG 解析失败：{e}"))?;
    let _ = resvg::tiny_skia::Pixmap::new(
        tree.size().width().max(1.0) as u32,
        tree.size().height().max(1.0) as u32,
    )
    .ok_or_else(|| "无法创建渲染画布".to_string())?;
    Ok(())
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
}
