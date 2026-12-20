//! 字体列表查询（任务外改进）：为封面设计页的「字体」下拉框
//! 提供系统已安装的中文字体清单。
//!
//! 扫描逻辑与光栅化（raster.rs）共用 `加载系统字体`，保证
//! 「下拉框里能选到的字体 = 导出时能渲染的字体」。

use std::collections::BTreeSet;

/// 常用中文字体优先展示（匹配 family 名中包含这些关键词的）。
const 中文优先关键词: &[&str] = &[
    "PingFang", "苹方", "Hiragino", "冬青", "Songti", "宋", "Heiti", "黑",
    "Kaiti", "楷", "Yuanti", "圆", "Noto Sans CJK", "Noto Serif CJK",
    "Source Han", "思源", "Microsoft YaHei", "微软雅黑", "SimSun", "SimHei",
    "WenQuanYi", "文泉驿",
];

/// 查询系统可用字体族名（去重、排序；中文字体排前，其余按名称排）。
#[tauri::command]
pub fn list_system_fonts() -> Vec<String> {
    let mut db = fontdb::Database::new();
    crate::cover::raster::加载系统字体(&mut db);

    let mut cn_fonts = BTreeSet::new();
    let mut other_fonts = BTreeSet::new();
    for face in db.faces() {
        // family 列表取首个（英文 US 名）
        let Some((name, _lang)) = face.families.first() else {
            continue;
        };
        // 过滤明显非字体的噪声条目（空名/纯符号）
        if name.trim().is_empty() || name.len() > 64 {
            continue;
        }
        let is_cn = 中文优先关键词.iter().any(|k| name.contains(k));
        if is_cn {
            cn_fonts.insert(name.clone());
        } else {
            other_fonts.insert(name.clone());
        }
    }
    let mut result: Vec<String> = cn_fonts.into_iter().collect();
    result.extend(other_fonts);
    result
}
