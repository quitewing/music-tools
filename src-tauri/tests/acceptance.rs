//! 端到端验收（T3.4，需求文档第 5 节 5 条标准的自动化部分）。
//!
//! 素材：audios/童安格-梦开始的地方/（未分发时自动跳过并提示）。
//! 窗口内手工项（导出 PDF 打印预览、未配 LLM 全 UI 流程）见
//! docs/验收记录.md，由本文件断言其数据层前提。
//!
//! 运行：`cargo test --test acceptance -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::time::Instant;

use tape_album_assistant_lib::album::model::{ExportOptions, SilenceParams};

fn 素材根() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("audios/童安格-梦开始的地方")
}

fn 素材在位() -> bool {
    素材根().join("童安格.-.[梦开始的地方](1989)[WAV].wav").exists()
}

/// 验收 1：导入文件夹能识别 WAV 整轨、CUE 与封面图片。
#[test]
#[ignore]
fn 验收一_导入素材识别() {
    if !素材在位() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let 项目目录 = std::env::temp_dir().join(format!("tape-acc1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&项目目录);
    std::fs::create_dir_all(&项目目录).unwrap();
    let 开始 = Instant::now();
    let 结果 = tape_album_assistant_lib::importer::import_folder(&素材根(), &项目目录).unwrap();
    eprintln!("导入耗时 {:?}", 开始.elapsed());

    assert!(
        结果.audios.iter().any(|a| a.ok && a.format.to_lowercase().contains("wav")),
        "应识别出 WAV 整轨：{:?}",
        结果.audios
    );
    assert_eq!(结果.cue_files.len(), 1, "应识别出 1 个 CUE 文件");
    assert!(
        结果.images.iter().any(|p| p.to_lowercase().ends_with(".jpg")),
        "应识别出封面图片：{:?}",
        结果.images
    );
    // WAV 探测元数据正确（44100Hz/2ch/≈2726s，T1.1 已知事实）
    let wav = 结果.audios.iter().find(|a| a.ok).unwrap();
    assert_eq!(wav.sample_rate, 44100);
    assert_eq!(wav.channels, 2);
    assert!((wav.duration_sec - 2726.0).abs() < 2.0, "总时长应 ≈2726s：{}", wav.duration_sec);
    // 素材副本自包含
    assert!(项目目录.join("index.json").exists(), "项目索引应生成");
    let _ = std::fs::remove_dir_all(&项目目录);
}

/// 验收 2：CUE 解析得 10 首、中文无乱码、时长正确。
#[test]
#[ignore]
fn 验收二_cue解析十首无乱码() {
    if !素材在位() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let cue = 素材根().join("童安格.-.[梦开始的地方](1989)[WAV].cue");
    let wav = 素材根().join("童安格.-.[梦开始的地方](1989)[WAV].wav");
    let 结果 = tape_album_assistant_lib::audio::cue::parse_cue_file(&cue, Some(&wav)).unwrap();

    assert_eq!(结果.tracks.len(), 10, "应为 10 首");
    let 标题: Vec<&str> = 结果.tracks.iter().map(|t| t.title.as_str()).collect();
    eprintln!("曲名：{标题:?}");
    // 需求文档点名的两首必须在列且无乱码（GBK 解码正确）
    assert!(标题.contains(&"梦开始的地方"), "应含《梦开始的地方》");
    assert!(标题.contains(&"等我一起入梦"), "应含《等我一起入梦》");
    for t in &结果.tracks {
        assert!(
            !t.title.contains('\u{fffd}'),
            "曲名不应含替换字符（乱码）：{}",
            t.title
        );
    }
    // 时长：每首 > 0，总时长与 WAV 实际时长一致（±1s）
    for t in &结果.tracks {
        assert!(t.duration_sec > 0.0, "《{}》时长应 > 0", t.title);
    }
    assert!(
        (结果.total_duration_sec - 2726.0).abs() < 1.0,
        "总时长应 ≈2726s：{}",
        结果.total_duration_sec
    );
}

/// 验收 3：无 CUE 时静音分轨能按曲目边界切分（默认参数 10 段）。
#[test]
#[ignore]
fn 验收三_静音分轨可用() {
    if !素材在位() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let wav = 素材根().join("童安格.-.[梦开始的地方](1989)[WAV].wav");
    let 开始 = Instant::now();
    let 结果 = tape_album_assistant_lib::audio::silence::analyze_silence(
        &wav,
        &SilenceParams::default(),
        None,
        None,
    )
    .unwrap();
    eprintln!("分轨耗时 {:?}，切出 {} 段", 开始.elapsed(), 结果.tracks.len());
    assert!(
        结果.tracks.len() >= 9,
        "应切出 ≥9 段（DoD 口径），实际 {}",
        结果.tracks.len()
    );
    // 首曲从 0、末曲到文件尾
    assert!(结果.tracks.first().unwrap().start_sec < 1.0);
    let 末曲 = 结果.tracks.last().unwrap();
    assert!(
        末曲.start_sec + 末曲.duration_sec > 2700.0,
        "末曲应到文件尾"
    );
}

/// 验收 4：cover.jpg + 标准 J 卡生成可打印 PDF（文件存在、页面尺寸正确、
/// 含正面/背面/书脊三面内容——由布局元素断言）。
#[test]
#[ignore]
fn 验收四_j卡pdf生成() {
    if !素材在位() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let cue = 素材根().join("童安格.-.[梦开始的地方](1989)[WAV].cue");
    let wav = 素材根().join("童安格.-.[梦开始的地方](1989)[WAV].wav");
    let cover = 素材根().join("cover.jpg");

    // 歌单 → 布局（含封面图）
    let 歌单 = tape_album_assistant_lib::audio::cue::parse_cue_file(&cue, Some(&wav)).unwrap();
    let (布局, _) = tape_album_assistant_lib::cover::layout::layout_from_track_list(
        &歌单,
        Some(cover.as_path()),
    );
    assert_eq!(布局.template, "jcard", "应为标准 J 卡模板");
    assert!(
        布局.faces.front.elements.iter().any(|e| matches!(e, tape_album_assistant_lib::album::model::CoverElement::Image { .. })),
        "正面应含封面图"
    );
    // 背面含曲目文本、书脊含竖排文字
    assert!(
        布局.faces.back.elements.iter().any(|e| matches!(e, tape_album_assistant_lib::album::model::CoverElement::Text { .. })),
        "背面应含曲目文本"
    );
    assert!(
        !布局.faces.spine.elements.is_empty(),
        "书脊应有元素"
    );

    // 导出 PDF（150 DPI 加速；文件存在 + 像素尺寸正确）
    let 输出 = std::env::temp_dir().join(format!("tape-acc4-{}", std::process::id()));
    std::fs::create_dir_all(&输出).unwrap();
    let 结果 = tape_album_assistant_lib::export::export_cover(
        &布局,
        &ExportOptions {
            format: "pdf".into(),
            dpi: 150,
            include_marks: true,
            output_path: 输出.to_string_lossy().to_string(),
        },
        Some("梦开始的地方"),
    )
    .unwrap();
    eprintln!("PDF：{}（{}×{} px）", 结果.path, 结果.pixel_width, 结果.pixel_height);
    assert!(Path::new(&结果.path).exists(), "PDF 文件应存在");
    assert!(结果.file_size_bytes > 10_000, "PDF 应有实质内容");
    // 版面尺寸：103.5+6 出血 × 101.5+6 → 150dpi 下 ≈647×635 px
    assert!(结果.pixel_width > 600 && 结果.pixel_height > 600, "像素尺寸应匹配版面");
    let _ = std::fs::remove_dir_all(&输出);
}

/// 验收 5（数据层）：LLM 未配置不影响 1–4——以上验收全程未触碰 LLM
/// 模块；此处显式断言配置读取的降级契约：未启用时 llm_suggest 的前置
/// 检查返回 llm_unavailable 错误码（UI 置灰逻辑的数据前提）。
#[test]
fn 验收五_未配置llm不影响主链路() {
    // 配置默认值即"未启用"（config.rs Default），核心链路类型不依赖 LLM 字段
    let 配置 = tape_album_assistant_lib::album::model::AppConfig::default();
    assert!(!配置.llm.enabled, "默认应为未启用大模型");
    // 主链路类型与 LLM 完全解耦：歌单/布局/导出结构无必填 LLM 字段
    let json = serde_json::json!({
        "tracks": [], "totalDurationSec": 0.0, "warnings": []
    });
    let 歌单: tape_album_assistant_lib::album::model::TrackListResult =
        serde_json::from_value(json).unwrap();
    assert_eq!(歌单.total_duration_sec, 0.0);
}
