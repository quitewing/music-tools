//! 音频元数据探测（lofty 封装，T1.1 落地）。
//!
//! 仅读取文件头部/索引元数据，不读取 PCM 内容，
//! 459MB WAV 也能秒级返回；探测失败返回 ok=false + 中文原因，不抛错中断。

use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};

use crate::album::model::AudioProbe;

/// 探测单个音频文件的元数据；失败时返回 ok=false 的探测结果（不中断整体导入）。
pub fn probe_audio(path: &Path) -> AudioProbe {
    let path_str = path.to_string_lossy().to_string();
    let mut probe = AudioProbe {
        path: path_str,
        format: String::new(),
        duration_sec: 0.0,
        sample_rate: 0,
        channels: 0,
        ok: false,
        error: Some("未能识别该音频文件".into()),
    };
    let reader = match lofty::read_from_path(path) {
        Ok(reader) => reader,
        Err(e) => {
            probe.error = Some(format!("无法读取音频文件：{e}"));
            return probe;
        }
    };
    let props = reader.properties();
    probe.format = format_kind(reader.file_type()).to_string();
    probe.duration_sec = props.duration().as_secs_f64();
    probe.sample_rate = props.sample_rate().unwrap_or(0);
    probe.channels = u16::from(props.channels().unwrap_or(0));
    probe.ok = true;
    probe.error = None;
    probe
}

/// 把 lofty 的容器类型映射为面向用户的格式名（与前端展示一致）。
fn format_kind(file_type: lofty::file::FileType) -> &'static str {
    match file_type {
        lofty::file::FileType::Wav => "wav",
        lofty::file::FileType::Mpeg => "mp3",
        lofty::file::FileType::Flac => "flac",
        lofty::file::FileType::Mp4 => "m4a",
        lofty::file::FileType::Vorbis | lofty::file::FileType::Opus | lofty::file::FileType::Speex => "ogg",
        lofty::file::FileType::Aac => "aac",
        lofty::file::FileType::Ape => "ape",
        lofty::file::FileType::Aiff => "aiff",
        lofty::file::FileType::WavPack => "wv",
        lofty::file::FileType::Mpc => "mpc",
        lofty::file::FileType::Custom(_) => "other",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 探测不存在的文件_返回ok为false与中文错误() {
        let probe = probe_audio(Path::new("/tmp/绝不存在的音频-12345.wav"));
        assert!(!probe.ok);
        let error = probe.error.unwrap();
        assert!(error.contains("无法读取"), "错误应为中文：{error}");
    }

    /// 用验收素材（仓库内 audios/）做真实探测：仅读头部，应秒级返回完整参数。
    #[test]
    fn 探测验收素材wav_返回完整元数据() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../audios/童安格-梦开始的地方/童安格.-.[梦开始的地方](1989)[WAV].wav");
        if !path.exists() {
            return; // 素材未随仓库分发时跳过
        }
        let start = std::time::Instant::now();
        let probe = probe_audio(&path);
        assert!(start.elapsed().as_secs() < 3, "459MB WAV 探测应在 3 秒内");
        assert!(probe.ok, "探测失败：{:?}", probe.error);
        assert_eq!(probe.format, "wav");
        assert_eq!(probe.sample_rate, 44100);
        assert_eq!(probe.channels, 2);
        // 实测素材 data 块 480944016 字节 ÷ (44100×2ch×16bit) ≈ 2726.4s（约 45:26）。
        // 注意：开发计划中"54:20/3260s"与素材实际不符，以文件真实数据为准。
        assert!(
            (2725.0..2728.0).contains(&probe.duration_sec),
            "时长应≈2726s，实际 {}",
            probe.duration_sec
        );
    }
}
