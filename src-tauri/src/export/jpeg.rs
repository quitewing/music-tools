//! JPG 导出（质量可配，T1.7 落地）：RGBA → RGB 后按质量编码。

use std::path::Path;

pub fn write_jpeg(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), String> {
    // JPG 无 alpha 通道：白底合成（光栅化背景已是白色，这里直接去 alpha）
    let rgb: Vec<u8> = pixels
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .collect();
    let img = image::RgbImage::from_raw(width, height, rgb)
        .ok_or_else(|| "JPG 像素数据与尺寸不匹配".to_string())?;
    // 质量 92：先编码到内存再写文件（image 0.25 的 JpegEncoder 需 Write+Seek 目标）
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
            &mut buffer,
            92, // 默认质量 92（AppConfig.defaults.jpgQuality，T1.7 简化为常量）
        );
        encoder
            .encode(
                img.as_raw(),
                img.width(),
                img.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| format!("编码 JPG 失败：{e}"))?;
    }
    std::fs::write(path, buffer.into_inner()).map_err(|e| format!("写入 JPG 失败：{e}"))
 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 写出后可读回且尺寸一致() {
        let dir = std::env::temp_dir().join(format!(
            "tape-jpg-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.jpg");
        let pixels = [255u8, 0, 0, 255, 0, 255, 0, 255];
        write_jpeg(&path, &pixels, 2, 1).unwrap();
        let loaded = image::open(&path).unwrap().to_rgb8();
        assert_eq!(loaded.width(), 2);
        assert_eq!(loaded.height(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
