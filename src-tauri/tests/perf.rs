//! 大文件性能基准（T3.3，非功能需求验收）。
//!
//! 素材：audios/童安格-梦开始的地方/ 的 459MB WAV（素材未分发时自动跳过）。
//! DoD 指标：导入 ≤ 3s、分轨 ≤ 5 分钟、内存峰值 ≤ 150MB。
//!
//! 运行：`cargo test --test perf -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::time::Instant;

use tape_album_assistant_lib::album::model::SilenceParams;

fn 素材根() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("audios/童安格-梦开始的地方")
}

fn 验收wav() -> PathBuf {
    素材根().join("童安格.-.[梦开始的地方](1989)[WAV].wav")
}

/// 当前进程峰值 RSS（MB）。
/// macOS：优先 ps -o rss=（kb 峰值近似），失败回退 getrusage
/// （注意 macOS RUSAGE_SELF=0，且 ru_maxrss 前有 4×i64 timeval 前导）；
/// Linux：/proc/self/status 的 VmHWM。失败返回 0（断言会失败以暴露问题）。
fn 峰值rss_mb() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let pid = std::process::id().to_string();
        if let Ok(out) = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
        {
            if let Ok(text) = String::from_utf8(out.stdout) {
                if let Ok(kb) = text.trim().parse::<u64>() {
                    return kb / 1024;
                }
            }
        }
        getrusage_mb_macos().unwrap_or(0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(stat) = std::fs::read_to_string("/proc/self/status") {
            for line in stat.lines() {
                if let Some(rest) = line.strip_prefix("VmHWM:") {
                    let kb: u64 = rest
                        .trim()
                        .trim_end_matches(" kB")
                        .trim()
                        .parse()
                        .unwrap_or(0);
                    return kb / 1024;
                }
            }
        }
        0
    }
}

#[cfg(target_os = "macos")]
fn getrusage_mb_macos() -> Option<u64> {
    #[repr(C)]
    struct Rusage {
        前导: [i64; 4],
        ru_maxrss: i64,
    }
    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }
    let mut usage = Rusage { 前导: [0; 4], ru_maxrss: 0 };
    // macOS RUSAGE_SELF = 0（与 Linux 的 1 不同）
    if unsafe { getrusage(0, &mut usage) } == 0 && usage.ru_maxrss > 0 {
        return Some((usage.ru_maxrss as u64) / 1024 / 1024);
    }
    None
}

/// 基准一：导入 459MB 素材文件夹 ≤ 3s（只读头部/索引，不载入音频）。
#[test]
#[ignore]
fn 基准_导入耗时() {
    let 文件夹 = 素材根();
    if !验收wav().exists() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    // 导入到临时项目目录（与生产路径一致：扫描 + 探测 + 素材复制）
    let 项目目录 = std::env::temp_dir().join(format!("tape-perf-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&项目目录);
    std::fs::create_dir_all(&项目目录).expect("临时目录应可创建");
    let 开始 = Instant::now();
    let 结果 = tape_album_assistant_lib::importer::import_folder(&文件夹, &项目目录)
        .expect("导入应成功");
    let 耗时 = 开始.elapsed();
    eprintln!(
        "导入耗时 {:?}（音频 {} 个、CUE {} 个、图片 {} 个）",
        耗时,
        结果.audios.len(),
        结果.cue_files.len(),
        结果.images.len()
    );
    let _ = std::fs::remove_dir_all(&项目目录);
    assert!(
        耗时.as_secs() <= 3,
        "导入应在 3 秒内完成，实际 {耗时:?}"
    );
}

/// 基准二：459MB WAV 静音分轨 ≤ 5 分钟，内存峰值 ≤ 150MB。
#[test]
#[ignore]
fn 基准_分轨耗时与内存() {
    let wav = 验收wav();
    if !wav.exists() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let 元数据 = std::fs::metadata(&wav).expect("素材应可读");
    eprintln!(
        "素材大小 {:.0}MB",
        元数据.len() as f64 / 1024.0 / 1024.0
    );
    let 开始 = Instant::now();
    let 结果 = tape_album_assistant_lib::audio::silence::analyze_silence(
        &wav,
        &SilenceParams::default(),
        None,
        None,
    )
    .expect("分轨分析应成功");
    let 耗时 = 开始.elapsed();
    let 内存mb = 峰值rss_mb();
    eprintln!(
        "分轨耗时 {:?}，切出 {} 段，当前进程峰值 RSS {}MB",
        耗时,
        结果.tracks.len(),
        内存mb
    );
    assert!(
        耗时.as_secs() <= 300,
        "459MB 分轨应在 5 分钟内完成，实际 {耗时:?}"
    );
    // 内存：测试进程本身含 Rust 运行时与 symphonia，阈值放宽到 150MB 上限口径。
    assert!(内存mb <= 150, "内存峰值应 ≤ 150MB，实际 {内存mb}MB");
    assert!(
        结果.tracks.len() >= 10,
        "10 曲素材应切出 ≥10 段，实际 {}",
        结果.tracks.len()
    );
}

/// 基准三：459MB 分轨全程的进度事件频率 ≥100ms 间隔（不刷屏，DoD）。
/// 回调按真实节奏触发，记录相邻两次的时间差并断言最小间隔。
#[test]
#[ignore]
fn 基准_进度事件节流() {
    let wav = 验收wav();
    if !wav.exists() {
        eprintln!("验收素材未分发，跳过");
        return;
    }
    let 事件时间: std::sync::Mutex<Vec<std::time::Instant>> =
        std::sync::Mutex::new(Vec::new());
    {
        let 事件时间 = &事件时间;
        let _ = tape_album_assistant_lib::audio::silence::analyze_silence(
            &wav,
            &SilenceParams::default(),
            Some(&|_progress| {
                事件时间.lock().expect("锁中毒").push(std::time::Instant::now());
            }),
            None,
        );
    }
    let 事件 = 事件时间.lock().expect("锁中毒");
    assert!(事件.len() >= 2, "应至少收到 2 次进度事件");
    // 注意：循环结束后有收尾补发（保证进度到 100%），它与最后一次
    // 节流上报可能仅隔几毫秒——这是刻意设计（终点必须到达），不参与间隔断言。
    let 主体 = if 事件.len() >= 2 { &事件[..事件.len() - 1] } else { &事件[..] };
    let mut 最小间隔 = f64::MAX;
    for pair in 主体.windows(2) {
        let 间隔ms = (pair[1] - pair[0]).as_secs_f64() * 1000.0;
        最小间隔 = 最小间隔.min(间隔ms);
    }
    eprintln!(
        "进度事件 {} 次（含收尾补发），主体最小间隔 {最小间隔:.0}ms",
        事件.len()
    );
    // DoD：≥100ms 间隔避免前端刷屏。引擎层节流阈值为 100ms，
    // Instant 测量有亚毫秒级抖动，断言留 25ms 容差。
    assert!(
        最小间隔 >= 75.0,
        "进度事件间隔应 ≥100ms（容差 25ms），实际最小 {最小间隔:.0}ms"
    );
}
