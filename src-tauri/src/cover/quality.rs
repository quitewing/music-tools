//! 封面源图分辨率校验（T3.2，FR4-3/4-4）。
//!
//! 有效 DPI = 图片像素宽 ÷ 版面放置宽(mm) × 25.4。低于导出 DPI 时
//! 打印会放大模糊——给出建议 DPI 上限的警告但**不阻断导出**。
//! 图片读取失败/不存在不报错（静默跳过校验，主链路不受影响）。

use crate::album::model::{CoverElement, CoverLayout};

/// 单张源图的校验结果。
/// 计算源图有效 DPI：像素宽 ÷ 放置宽(mm) × 25.4。
/// 放置宽 ≤ 0 或像素宽为 0 返回 None（不校验）。
pub fn 有效dpi(像素宽: u32, 放置宽mm: f64) -> Option<f64> {
    if 放置宽mm <= 0.0 || 像素宽 == 0 {
        return None;
    }
    Some(像素宽 as f64 / 放置宽mm * 25.4)
}

/// 低于导出 DPI 时的中文警告文案（含建议上限）。
pub fn 低分辨率警告(文件名: &str, 有效dpi值: f64, 导出dpi: u32) -> String {
    format!(
        "封面图「{文件名}」有效分辨率约 {有效:.0} DPI，低于导出的 {导出dpi} DPI，放大后可能模糊；建议导出 DPI 不超过 {有效整:.0}。仍将继续导出。",
        文件名 = 文件名,
        有效 = 有效dpi值,
        有效整 = 有效dpi值.floor() as u32,
        导出dpi = 导出dpi,
    )
}

/// 校验布局中全部图片元素；返回低于导出 DPI 的警告列表（不阻断）。
/// 图片文件不存在/读取失败时静默跳过。
pub fn 校验布局图片(layout: &CoverLayout, 导出dpi: u32) -> Vec<String> {
    let mut warnings = vec![];
    for 面 in [
        &layout.faces.back,
        &layout.faces.spine,
        &layout.faces.front,
    ] {
        for 元素 in &面.elements {
            let CoverElement::Image { src, w, .. } = 元素 else {
                continue;
            };
            let Some(像素宽) = 图片像素宽(src) else {
                continue;
            };
            let Some(dpi) = 有效dpi(像素宽, *w) else {
                continue;
            };
            if dpi < 导出dpi as f64 {
                let 文件名 = std::path::Path::new(src)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| src.to_string());
                warnings.push(低分辨率警告(&文件名, dpi, 导出dpi));
            }
        }
    }
    warnings
}

/// 读图片像素宽（image crate 支持 png/jpeg/webp 等）；失败返回 None。
fn 图片像素宽(src: &str) -> Option<u32> {
    let reader = image::ImageReader::open(src).ok()?;
    let 信息 = reader.into_dimensions().ok()?;
    Some(信息.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成纯色 PNG（指定宽高），返回路径。
    fn 生成png(路径: &std::path::Path, 宽: u32, 高: u32) {
        let img = image::RgbaImage::from_pixel(宽, 高, image::Rgba([200u8, 100, 100, 255]));
        img.save_with_format(路径, image::ImageFormat::Png).unwrap();
        let _ = std::fs::metadata(路径);
    }

    fn 临时目录(名: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tape-quality-{}-{}", 名, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn 有效dpi_计算正确_868px_107mm约206() {
        // 开发计划 T3.2 用例：868px / 107mm × 25.4 ≈ 206
        let dpi = 有效dpi(868, 107.0).unwrap();
        assert!((dpi - 206.0).abs() < 0.5, "868px/107mm 应约 206 DPI，实际 {dpi}");
    }

    #[test]
    #[allow(non_snake_case)]
    fn 有效dpi_零宽或非正放置宽返回None() {
        assert_eq!(有效dpi(0, 100.0), None);
        assert_eq!(有效dpi(868, 0.0), None);
        assert_eq!(有效dpi(868, -5.0), None);
    }

    #[test]
    fn 低分辨率警告_含文件名与建议上限() {
        let w = 低分辨率警告("cover.jpg", 206.4, 300);
        assert!(w.contains("cover.jpg"), "应含文件名");
        assert!(w.contains("206"), "应含有效 DPI（向下取整）");
        assert!(w.contains("300"), "应含导出 DPI");
        assert!(w.contains("建议"), "应含建议措辞");
    }

    #[test]
    fn 校验布局_低分图产生警告_高分图无警告() {
        let dir = 临时目录("layout");
        let 低分 = dir.join("low.png");
        let 高分 = dir.join("high.png");
        生成png(&低分, 428, 500); // 428px / 107mm ≈ 101 DPI < 300
        生成png(&高分, 2000, 2000); // 2000px / 107mm ≈ 474 DPI ≥ 300

        let mut 布局 = crate::cover::templates::default_jcard_layout();
        布局.faces.front.elements.push(CoverElement::Image {
            src: 低分.to_string_lossy().to_string(),
            x: 4.0,
            y: 4.0,
            w: 107.0,
            h: 107.0,
            crop: crate::album::model::CoverCrop { offset_x: 0.0, offset_y: 0.0, scale: 1.0 },
        });
        let 警告 = 校验布局图片(&布局, 300);
        assert_eq!(警告.len(), 1, "低分图应产生 1 条警告");
        assert!(警告[0].contains("low.png"));

        let mut 布局2 = crate::cover::templates::default_jcard_layout();
        布局2.faces.front.elements.push(CoverElement::Image {
            src: 高分.to_string_lossy().to_string(),
            x: 4.0,
            y: 4.0,
            w: 107.0,
            h: 107.0,
            crop: crate::album::model::CoverCrop { offset_x: 0.0, offset_y: 0.0, scale: 1.0 },
        });
        let 警告2 = 校验布局图片(&布局2, 300);
        assert!(警告2.is_empty(), "高分图不应产生警告");
    }

    #[test]
    fn 校验布局_图片不存在静默跳过() {
        let layout = crate::cover::templates::default_jcard_layout();
        // 默认布局无图片元素；手动塞一个不存在的图不应 panic 也不产警告
        let mut 布局 = layout.clone();
        布局.faces.front.elements.push(CoverElement::Image {
            src: "/不/存在/cover.png".into(),
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
            crop: crate::album::model::CoverCrop { offset_x: 0.0, offset_y: 0.0, scale: 1.0 },
        });
        let 警告 = 校验布局图片(&布局, 300);
        assert!(警告.is_empty(), "缺失图片应静默跳过");
    }

    #[test]
    fn 校验布局_阈值边界_等于导出dpi不警告() {
        let dir = 临时目录("edge");
        // 恰好 300 DPI：300 × 107 / 25.4 = 1263.78 → 取 1264px（≈300.06 DPI ≥ 300）
        let 图 = dir.join("edge.png");
        生成png(&图, 1264, 1264);
        let dpi = 有效dpi(1264, 107.0).unwrap();
        assert!(dpi >= 300.0, "1264px/107mm 应 ≥ 300 DPI，实际 {dpi}");
        let mut 布局 = crate::cover::templates::default_jcard_layout();
        布局.faces.front.elements.push(CoverElement::Image {
            src: 图.to_string_lossy().to_string(),
            x: 0.0,
            y: 0.0,
            w: 107.0,
            h: 107.0,
            crop: crate::album::model::CoverCrop { offset_x: 0.0, offset_y: 0.0, scale: 1.0 },
        });
        assert!(校验布局图片(&布局, 300).is_empty(), "等于阈值不应警告");
    }
}
