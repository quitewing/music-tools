//! PNG 导出（T1.7 落地）：RGBA 像素直接编码写出。

use std::path::Path;

pub fn write_png(path: &Path, pixels: &[u8], width: u32, height: u32) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(width, height, pixels.to_vec())
        .ok_or_else(|| "PNG 像素数据与尺寸不匹配".to_string())?;
    img.save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("写入 PNG 失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 写出后可读回且尺寸一致() {
        let dir = std::env::temp_dir().join(format!(
            "tape-png-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.png");
        // 2×1 红色像素
        let pixels = [255u8, 0, 0, 255, 0, 255, 0, 255];
        write_png(&path, &pixels, 2, 1).unwrap();
        let loaded = image::open(&path).unwrap().to_rgba8();
        assert_eq!(loaded.width(), 2);
        assert_eq!(loaded.height(), 1);
        assert_eq!(loaded.get_pixel(0, 0).0, [255, 0, 0, 255]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
