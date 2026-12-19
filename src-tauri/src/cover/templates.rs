//! J 卡等封面模板常量（尺寸集中单点维护，T1.5 落地）。
//!
//! 默认规格（2026-12-19 用户确认）：正面 122×122mm + 脊 12×122mm +
//! 背面 122×122mm + 3mm 出血；用户可在封面设计页改用自定义尺寸
//! （CoverLayout.template = "custom" + customSizeMm）。

use crate::album::model::{CoverCrop, CoverElement, CoverFace, CoverFaces, CoverLayout};

/// 标准 J 卡正面（mm）。
pub const JCARD_FRONT_W_MM: f64 = 122.0;
pub const JCARD_FRONT_H_MM: f64 = 122.0;
/// 标准 J 卡脊（mm）。
pub const JCARD_SPINE_W_MM: f64 = 12.0;
pub const JCARD_SPINE_H_MM: f64 = 122.0;
/// 标准 J 卡背面（mm）。
pub const JCARD_BACK_W_MM: f64 = 122.0;
pub const JCARD_BACK_H_MM: f64 = 122.0;
/// 出血（mm）。
pub const BLEED_MM: f64 = 3.0;

/// 生成标准 J 卡默认布局（template = "jcard"）。
///
/// 展开图顺序：背面 | 折线 | 脊 | 折线 | 正面（与实物展开一致：
/// 印刷时正面在右、脊在中、背面在左）。元素坐标系为各面独立坐标，
/// 原点在该面左上角（SVG 编译时再平移）。
pub fn default_jcard_layout() -> CoverLayout {
    CoverLayout {
        template: "jcard".into(),
        custom_size_mm: None,
        bleed_mm: BLEED_MM,
        show_marks: true,
        faces: CoverFaces {
            front: CoverFace {
                w_mm: JCARD_FRONT_W_MM,
                h_mm: JCARD_FRONT_H_MM,
                elements: vec![CoverElement::Text {
                    text: "专辑名".into(),
                    x: 61.0,
                    y: 108.0,
                    font_family: "Noto Sans SC".into(),
                    font_size_mm: 7.0,
                    color: "#111111".into(),
                    align: "center".into(),
                    max_width_mm: 110.0,
                    auto_wrap: true,
                }],
            },
            back: CoverFace {
                w_mm: JCARD_BACK_W_MM,
                h_mm: JCARD_BACK_H_MM,
                elements: vec![CoverElement::Text {
                    text: "曲目列表".into(),
                    x: 10.0,
                    y: 14.0,
                    font_family: "Noto Sans SC".into(),
                    font_size_mm: 5.0,
                    color: "#333333".into(),
                    align: "left".into(),
                    max_width_mm: 102.0,
                    auto_wrap: true,
                }],
            },
            spine: CoverFace {
                w_mm: JCARD_SPINE_W_MM,
                h_mm: JCARD_SPINE_H_MM,
                elements: vec![],
            },
        },
    }
}

/// 按用户自定义尺寸生成布局（template = "custom"）。
/// 三个面共用同一宽高（脊宽固定 12mm 由调用方在 faces 中调整，或整体等比）。
pub fn custom_layout(width_mm: f64, height_mm: f64, bleed_mm: f64) -> CoverLayout {
    let face = |elements: Vec<CoverElement>| CoverFace {
        w_mm: width_mm,
        h_mm: height_mm,
        elements,
    };
    CoverLayout {
        template: "custom".into(),
        custom_size_mm: Some(crate::album::model::SizeMm {
            width: width_mm,
            height: height_mm,
        }),
        bleed_mm,
        show_marks: true,
        faces: CoverFaces {
            front: face(vec![CoverElement::Text {
                text: "专辑名".into(),
                x: width_mm / 2.0,
                y: height_mm - 14.0,
                font_family: "Noto Sans SC".into(),
                font_size_mm: 7.0,
                color: "#111111".into(),
                align: "center".into(),
                max_width_mm: width_mm - 12.0,
                auto_wrap: true,
            }]),
            back: face(vec![]),
            spine: CoverFace {
                w_mm: JCARD_SPINE_W_MM.min(width_mm / 4.0),
                h_mm: height_mm,
                elements: vec![],
            },
        },
    }
}

/// 展开图总宽（mm，不含出血）：背 + 脊 + 正。
pub fn jcard_total_width_mm(layout: &CoverLayout) -> f64 {
    layout.faces.back.w_mm + layout.faces.spine.w_mm + layout.faces.front.w_mm
}

/// 展开图总高（mm，不含出血）。
pub fn jcard_total_height_mm(layout: &CoverLayout) -> f64 {
    layout
        .faces
        .front
        .h_mm
        .max(layout.faces.back.h_mm)
        .max(layout.faces.spine.h_mm)
}

/// 图片元素的默认裁剪参数（居中、不缩放）。
pub fn default_crop() -> CoverCrop {
    CoverCrop {
        offset_x: 0.0,
        offset_y: 0.0,
        scale: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 默认j卡_尺寸与确认规格一致() {
        let layout = default_jcard_layout();
        assert_eq!(layout.template, "jcard");
        assert_eq!(layout.faces.front.w_mm, 122.0);
        assert_eq!(layout.faces.front.h_mm, 122.0);
        assert_eq!(layout.faces.spine.w_mm, 12.0);
        assert_eq!(layout.faces.back.w_mm, 122.0);
        assert!((layout.bleed_mm - 3.0).abs() < f64::EPSILON);
        assert!(layout.show_marks);
    }

    #[test]
    fn 自定义布局_尺寸生效且脊宽受控() {
        let layout = custom_layout(140.0, 140.0, 3.0);
        assert_eq!(layout.template, "custom");
        let size = layout.custom_size_mm.unwrap();
        assert_eq!(size.width, 140.0);
        assert_eq!(size.height, 140.0);
        assert_eq!(layout.faces.front.w_mm, 140.0);
        // 脊宽 = min(12, 140/4) = 12
        assert_eq!(layout.faces.spine.w_mm, 12.0);
        // 极窄自定义：脊宽收缩
        let tiny = custom_layout(40.0, 40.0, 2.0);
        assert_eq!(tiny.faces.spine.w_mm, 10.0);
    }
}
