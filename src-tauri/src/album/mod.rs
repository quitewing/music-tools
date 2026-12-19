//! album：项目状态与持久化（FR2-4，T1.4 实现）。

use crate::album::model::Track;

pub mod model;
pub mod persist;

/// 歌单校验结果：警告列表（不阻断保存）。
/// 规则：起始时间回退/重叠、空歌单、末曲时长为 0。
pub fn validate_tracks(tracks: &[Track]) -> Vec<String> {
    let mut warnings = vec![];
    if tracks.is_empty() {
        warnings.push("歌单为空，请添加曲目".to_string());
        return warnings;
    }
    for pair in tracks.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if b.start_sec < a.start_sec {
            warnings.push(format!(
                "曲目 {}《{}》起始时间早于前一首，时间轴可能有误",
                b.index, b.title
            ));
        } else if b.start_sec < a.start_sec + a.duration_sec - 0.01 {
            warnings.push(format!(
                "曲目 {}《{}》与前一首时间重叠",
                b.index, b.title
            ));
        }
    }
    if let Some(last) = tracks.last() {
        if last.duration_sec <= 0.0 {
            warnings.push(format!(
                "末曲《{}》时长为 0，请确认 CUE 末尾 INDEX 或手动调整",
                last.title
            ));
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(index: u32, start: f64, duration: f64) -> Track {
        Track {
            id: format!("t-{index}"),
            index,
            title: format!("曲{index}"),
            start_sec: start,
            duration_sec: duration,
            side: None,
            source: crate::album::model::TrackSource::Cue,
        }
    }

    #[test]
    fn 空歌单_提示添加() {
        let warnings = validate_tracks(&[]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("为空"));
    }

    #[test]
    fn 相邻不重叠_无警告() {
        let tracks = vec![track(1, 0.0, 100.0), track(2, 100.0, 90.0)];
        assert!(validate_tracks(&tracks).is_empty());
    }

    #[test]
    fn 重叠_给出警告() {
        let tracks = vec![track(1, 0.0, 100.0), track(2, 80.0, 90.0)];
        let warnings = validate_tracks(&tracks);
        assert!(warnings.iter().any(|w| w.contains("重叠")));
    }

    #[test]
    fn 时间回退_给出警告() {
        let tracks = vec![track(1, 100.0, 50.0), track(2, 50.0, 90.0)];
        let warnings = validate_tracks(&tracks);
        assert!(warnings.iter().any(|w| w.contains("早于")));
    }

    #[test]
    fn 末曲时长为零_提示确认() {
        let tracks = vec![track(1, 0.0, 0.0)];
        let warnings = validate_tracks(&tracks);
        assert!(warnings.iter().any(|w| w.contains("时长为 0")));
    }
}
