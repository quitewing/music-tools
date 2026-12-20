//! 磁带 J 卡（三折页）模板常量（尺寸集中单点维护，T1.5 落地、2026-12-19 规格修正）。
//!
//! 默认规格（2026-12-19 用户提供精确尺寸）：磁带标准三折页——
//! 展开 103.5×101.5mm = 内折页/曲目单 25mm + 书脊 13.5mm + 正面 65mm，
//! 高 101.5mm，加 3mm 出血后 109.5×107.5mm。
//! 变体（加厚书脊 14mm、加深内折页 35–40mm）可用封面设计页自定义尺寸。
//! （CoverLayout.template = "custom" + customSizeMm）。

use crate::album::model::{CoverCrop, CoverElement, CoverFace, CoverFaces, CoverLayout};

/// 正面封面（右侧主图，mm）。
pub const JCARD_FRONT_W_MM: f64 = 65.0;
pub const JCARD_FRONT_H_MM: f64 = 101.5;
/// 书脊（中间窄条，mm；加厚卡带盒为 14）。
pub const JCARD_SPINE_W_MM: f64 = 13.5;
pub const JCARD_SPINE_H_MM: f64 = 101.5;
/// 内折页/曲目单（左侧，mm；较深卡带盒可延伸至 35–40）。
/// 数据结构中沿用 `back` 字段名（历史原因），语义为内折页。
pub const JCARD_BACK_W_MM: f64 = 25.0;
pub const JCARD_BACK_H_MM: f64 = 101.5;
/// 出血（mm）。
pub const BLEED_MM: f64 = 3.0;

/// 生成磁带 J 卡（三折页）默认布局（template = "jcard"）。
///
/// 展开图顺序：内折页 | 折线 | 书脊 | 折线 | 正面（与实物展开一致：
/// 印刷时正面在右、书脊在中、内折页在左）。元素坐标系为各面独立坐标，
/// 原点在该面左上角（SVG 编译时再平移）。
pub fn default_jcard_layout() -> CoverLayout {
    CoverLayout {
        template: "jcard".into(),
        custom_size_mm: None,
        custom_face_widths_mm: None,
        bleed_mm: BLEED_MM,
        show_marks: true,
        faces: CoverFaces {
            front: CoverFace {
                w_mm: JCARD_FRONT_W_MM,
                h_mm: JCARD_FRONT_H_MM,
                elements: vec![CoverElement::Text {
                    text: "专辑名".into(),
                    x: JCARD_FRONT_W_MM / 2.0,
                    y: JCARD_FRONT_H_MM - 14.0,
                    font_family: "Noto Sans SC".into(),
                    font_size_mm: 7.0,
                    color: "#111111".into(),
                    align: "center".into(),
                    max_width_mm: JCARD_FRONT_W_MM - 12.0,
                    auto_wrap: true,
                    rotate: None,
                }],
            },
            back: CoverFace {
                w_mm: JCARD_BACK_W_MM,
                h_mm: JCARD_BACK_H_MM,
                elements: vec![CoverElement::Text {
                    text: "曲目列表".into(),
                    x: 4.0,
                    y: 10.0,
                    font_family: "Noto Sans SC".into(),
                    font_size_mm: 3.0,
                    color: "#333333".into(),
                    align: "left".into(),
                    max_width_mm: JCARD_BACK_W_MM - 8.0,
                    auto_wrap: true,
                    rotate: None,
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

/// 按用户自定义尺寸生成布局（template = "custom"）：三个面可分别指定宽高。
///
/// 参数顺序与封面设计页面板一致：正面、内折页（back）、书脊、统一高度、出血。
/// 高度对三个面统一（磁带三折页各面等高是常态）；如需各面异高，生成后在
/// 属性面板微调。元素沿用默认 J 卡的占位内容（封面设计页可重置/编辑）。
pub fn custom_layout_faces(
    front_w_mm: f64,
    back_w_mm: f64,
    spine_w_mm: f64,
    height_mm: f64,
    bleed_mm: f64,
) -> CoverLayout {
    let base = default_jcard_layout();
    CoverLayout {
        template: "custom".into(),
        custom_size_mm: Some(crate::album::model::SizeMm {
            width: front_w_mm + back_w_mm + spine_w_mm,
            height: height_mm,
        }),
        custom_face_widths_mm: Some(crate::album::model::FaceWidthsMm {
            front: front_w_mm,
            back: back_w_mm,
            spine: spine_w_mm,
        }),
        bleed_mm,
        show_marks: base.show_marks,
        faces: CoverFaces {
            front: CoverFace {
                w_mm: front_w_mm,
                h_mm: height_mm,
                elements: base.faces.front.elements,
            },
            back: CoverFace {
                w_mm: back_w_mm,
                h_mm: height_mm,
                elements: base.faces.back.elements,
            },
            spine: CoverFace {
                w_mm: spine_w_mm,
                h_mm: height_mm,
                elements: base.faces.spine.elements,
            },
        },
    }
}

/// 兼容旧调用：三个面共用同一宽高的自定义布局。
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
        custom_face_widths_mm: Some(crate::album::model::FaceWidthsMm {
            front: width_mm,
            back: width_mm,
            spine: width_mm,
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
                rotate: None,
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
        // 磁带三折页：正 65 + 脊 13.5 + 内折页 25 = 103.5mm，高 101.5mm
        assert_eq!(layout.faces.front.w_mm, 65.0);
        assert_eq!(layout.faces.front.h_mm, 101.5);
        assert_eq!(layout.faces.spine.w_mm, 13.5);
        assert_eq!(layout.faces.back.w_mm, 25.0);
        assert!((layout.bleed_mm - 3.0).abs() < f64::EPSILON);
        assert!(layout.show_marks);
        // 总宽校验：103.5mm（不含出血）
        assert!((jcard_total_width_mm(&layout) - 103.5).abs() < 0.01);
        assert!((jcard_total_height_mm(&layout) - 101.5).abs() < 0.01);
    }

    #[test]
    fn 三面独立自定义_尺寸分别生效() {
        let layout = custom_layout_faces(65.0, 30.0, 14.0, 105.0, 3.0);
        assert_eq!(layout.template, "custom");
        assert_eq!(layout.faces.front.w_mm, 65.0);
        assert_eq!(layout.faces.back.w_mm, 30.0, "加深内折页 30mm");
        assert_eq!(layout.faces.spine.w_mm, 14.0, "加厚书脊 14mm");
        assert_eq!(layout.faces.front.h_mm, 105.0);
        assert_eq!(layout.faces.back.h_mm, 105.0);
        let size = layout.custom_size_mm.unwrap();
        assert!((size.width - 109.0).abs() < 0.01);
        assert_eq!(size.height, 105.0);
    }

    #[test]
    fn 自定义布局_尺寸生效且脊宽受控() {
        let layout = custom_layout(140.0, 140.0, 3.0);
        assert_eq!(layout.template, "custom");
        let size = layout.custom_size_mm.unwrap();
        assert_eq!(size.width, 140.0);
        assert_eq!(size.height, 140.0);
        assert_eq!(layout.faces.front.w_mm, 140.0);
        // 脊宽 = min(13.5, 140/4) = 13.5
        assert_eq!(layout.faces.spine.w_mm, 13.5);
        // 极窄自定义：脊宽收缩
        let tiny = custom_layout(40.0, 40.0, 2.0);
        assert_eq!(tiny.faces.spine.w_mm, 10.0);
    }
}
