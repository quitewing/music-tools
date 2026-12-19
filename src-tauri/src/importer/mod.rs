//! importer：导入与素材发现（FR1，T1.1 落地）。
//!
//! 职责：
//! - 扫描用户选择的文件夹/多选文件，按扩展名归类（音频/CUE/图片/其他）；
//! - 音频经 lofty 仅探测头部元数据（秒级），失败项 ok=false 不中断整体；
//! - CUE 与图片复制进 `projects/<id>/assets/`，项目自包含；
//! - 重复导入同一文件夹复用已有项目 id（经 projects/index.json 反查）；
//! - 不修改任何原始文件。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::album::model::{AudioProbe, ImportResult};
use crate::audio::metadata::probe_audio;

/// 素材归类结果（导入扫描的中间产物）。
#[derive(Debug, Default, PartialEq)]
pub struct ScanResult {
    pub audios: Vec<PathBuf>,
    pub cues: Vec<PathBuf>,
    pub images: Vec<PathBuf>,
    pub others: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Cue,
    Image,
    Other,
}

/// 扩展名归类（大小写不敏感；.DS_Store 与隐藏/无扩展名文件忽略）。
pub fn classify(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    if name.starts_with('.') {
        return None; // .DS_Store、._* 等隐藏/资源文件
    }
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    Some(match ext.as_str() {
        "wav" | "mp3" | "flac" | "m4a" | "ogg" | "aac" => Kind::Audio,
        "cue" => Kind::Cue,
        "jpg" | "jpeg" | "png" | "webp" => Kind::Image,
        _ => Kind::Other,
    })
}

/// 扫描文件夹（仅一层，不递归），归类素材。目录不存在/不可读时报中文错误。
pub fn scan_folder(folder: &Path) -> Result<ScanResult, String> {
    if !folder.is_dir() {
        return Err(format!("文件夹不存在或不是目录：{}", folder.display()));
    }
    let entries = fs::read_dir(folder).map_err(|e| format!("读取文件夹失败：{e}"))?;
    let mut result = ScanResult::default();
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取文件夹失败：{e}"))?;
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        match classify(&path) {
            Some(Kind::Audio) => result.audios.push(path),
            Some(Kind::Cue) => result.cues.push(path),
            Some(Kind::Image) => result.images.push(path),
            Some(Kind::Other) => result.others.push(path),
            None => {} // 隐藏/无扩展名文件忽略
        }
    }
    Ok(result)
}

/// 扫描多选文件列表，归类素材（文件不存在项跳过并附中文警告）。
pub fn scan_files(paths: &[PathBuf]) -> (ScanResult, Vec<String>) {
    let mut result = ScanResult::default();
    let mut warnings = vec![];
    for path in paths {
        if !path.exists() {
            warnings.push(format!("文件不存在，已跳过：{}", path.display()));
            continue;
        }
        match classify(path) {
            Some(Kind::Audio) => result.audios.push(path.clone()),
            Some(Kind::Cue) => result.cues.push(path.clone()),
            Some(Kind::Image) => result.images.push(path.clone()),
            _ => result.others.push(path.clone()),
        }
    }
    (result, warnings)
}

/// CUE 与音频的同名配对建议（文件名主干一致，大小写不敏感）。
/// 返回 (cue 路径, 配对的音频路径)；无匹配时第二项为 None。
pub fn pair_cue_with_audio<'a>(
    cue: &'a Path,
    audios: &'a [PathBuf],
) -> Option<(PathBuf, Option<PathBuf>)> {
    let stem = cue.file_stem()?.to_string_lossy().to_lowercase();
    let matched = audios.iter().find(|audio| {
        audio
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase() == stem)
            .unwrap_or(false)
    });
    Some((cue.to_path_buf(), matched.cloned()))
}

/// 项目索引条目（重复导入同一文件夹时复用 projectId）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIndexEntry {
    pub project_id: String,
    pub source_folder: String,
}

/// projects/index.json 的读写（T1.4 的最近项目列表将在此基础上扩展）。
pub fn read_index(projects_dir: &Path) -> Vec<ProjectIndexEntry> {
    fs::read_to_string(projects_dir.join("index.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write_index(projects_dir: &Path, entries: &[ProjectIndexEntry]) -> Result<(), String> {
    fs::create_dir_all(projects_dir).map_err(|e| format!("创建项目目录失败：{e}"))?;
    let text =
        serde_json::to_string_pretty(entries).map_err(|e| format!("序列化项目索引失败：{e}"))?;
    fs::write(projects_dir.join("index.json"), text)
        .map_err(|e| format!("写入项目索引失败：{e}"))
}

/// 生成项目 id：毫秒时间戳 + 文件夹名主干（可读、可辨）。
pub fn make_project_id(source_folder: &Path) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let stem = source_folder
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".into());
    let safe: String = stem
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    format!("{millis:x}-{safe}")
}

/// 把文件复制进项目 assets/（同名冲突时加序号后缀）。返回复制后的路径列表。
pub fn copy_to_assets(project_dir: &Path, files: &[PathBuf]) -> Result<Vec<String>, String> {
    let assets = project_dir.join("assets");
    fs::create_dir_all(&assets).map_err(|e| format!("创建 assets 目录失败：{e}"))?;
    let mut copied = vec![];
    for file in files {
        let name = file
            .file_name()
            .ok_or_else(|| format!("文件名异常：{}", file.display()))?;
        let mut target = assets.join(name);
        if target.exists() {
            let stem = file
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let ext = file
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_default();
            for i in 1..1000 {
                target = assets.join(if ext.is_empty() {
                    format!("{stem}({i})")
                } else {
                    format!("{stem}({i}).{ext}")
                });
                if !target.exists() {
                    break;
                }
            }
        }
        fs::copy(file, &target)
            .map_err(|e| format!("复制素材失败（{}）：{e}", file.display()))?;
        copied.push(target.to_string_lossy().to_string());
    }
    Ok(copied)
}

/// 完整的文件夹导入流程：扫描 → 探测 → 建项目目录 → 复制 CUE/图片 → 组装 ImportResult。
/// `projects_dir` 为 `<应用数据目录>/projects`。
pub fn import_folder(folder: &Path, projects_dir: &Path) -> Result<ImportResult, String> {
    let scan = scan_folder(folder)?;
    build_result(folder, &scan, projects_dir)
}

/// 多选文件导入流程（folder 字段记录为公共父目录，无公共父目录时为 "."）。
pub fn import_files(paths: &[PathBuf], projects_dir: &Path) -> Result<ImportResult, String> {
    let (scan, _warnings) = scan_files(paths);
    let folder = common_parent(paths).unwrap_or_else(|| PathBuf::from("."));
    build_result(&folder, &scan, projects_dir)
}

fn common_parent(paths: &[PathBuf]) -> Option<PathBuf> {
    let first = paths.first()?;
    Some(paths.iter().skip(1).try_fold(first.clone(), |acc, p| {
        common_prefix(&acc, p)
    })?)
}

fn common_prefix(a: &Path, b: &Path) -> Option<PathBuf> {
    let mut acc = PathBuf::new();
    for (x, y) in a.components().zip(b.components()) {
        if x != y {
            break;
        }
        acc.push(x.as_os_str());
    }
    Some(acc)
}

fn build_result(
    folder: &Path,
    scan: &ScanResult,
    projects_dir: &Path,
) -> Result<ImportResult, String> {
    // 重复导入同一文件夹 → 复用已有项目 id
    let folder_str = folder.to_string_lossy().to_string();
    let existing = read_index(projects_dir)
        .into_iter()
        .find(|e| e.source_folder == folder_str);
    let project_id = existing
        .as_ref()
        .map(|e| e.project_id.clone())
        .unwrap_or_else(|| make_project_id(folder));
    let project_dir = projects_dir.join(&project_id);

    // 探测音频（失败项 ok=false，不中断）
    let audios: Vec<AudioProbe> = scan.audios.iter().map(|p| probe_audio(p)).collect();

    // CUE 与图片复制进 assets/（项目自包含）
    let images = copy_to_assets(&project_dir, &scan.images)?;
    let copied_cues = copy_to_assets(&project_dir, &scan.cues)?;

    // 更新项目索引（仅新项目）
    let mut index = read_index(projects_dir);
    if existing.is_none() {
        index.push(ProjectIndexEntry {
            project_id: project_id.clone(),
            source_folder: folder_str.clone(),
        });
        write_index(projects_dir, &index)?;
    }
    // project.json 骨架（T1.4 完善字段）
    crate::album::persist::write_project_skeleton(&project_dir, &project_id, folder)?;

    Ok(ImportResult {
        folder: folder_str,
        audios,
        cue_files: copied_cues,
        images,
        others: scan
            .others
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(name)
    }

    fn temp_base(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tape-import-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn 归类_扩展名大小写与边界() {
        assert_eq!(classify(&p("A.WAV")), Some(Kind::Audio));
        assert_eq!(classify(&p("b.Mp3")), Some(Kind::Audio));
        assert_eq!(classify(&p("c.FLaC")), Some(Kind::Audio));
        assert_eq!(classify(&p("d.m4a")), Some(Kind::Audio));
        assert_eq!(classify(&p("E.CUE")), Some(Kind::Cue));
        assert_eq!(classify(&p("f.JPG")), Some(Kind::Image));
        assert_eq!(classify(&p("g.jpeg")), Some(Kind::Image));
        assert_eq!(classify(&p("h.png")), Some(Kind::Image));
        assert_eq!(classify(&p("i.webp")), Some(Kind::Image));
        assert_eq!(classify(&p("j.txt")), Some(Kind::Other));
        assert_eq!(classify(&p("noext")), None);
        assert_eq!(classify(&p(".DS_Store")), None);
        assert_eq!(classify(&p("._hidden.wav")), None);
    }

    #[test]
    fn 扫描文件夹_忽略子目录与隐藏文件() {
        let dir = temp_base("scan");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.wav"), "").unwrap();
        fs::write(dir.join("b.cue"), "").unwrap();
        fs::write(dir.join("cover.jpg"), "").unwrap();
        fs::write(dir.join(".DS_Store"), "").unwrap();
        fs::write(dir.join("sub/c.wav"), "").unwrap(); // 子目录不递归
        let scan = scan_folder(&dir).unwrap();
        assert_eq!(scan.audios.len(), 1);
        assert_eq!(scan.cues.len(), 1);
        assert_eq!(scan.images.len(), 1);
        assert!(scan.others.is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn 配对_同名大小写差异与无匹配() {
        let audios = vec![p("/x/Album.WAV"), p("/x/other.mp3")];
        let (cue, matched) = pair_cue_with_audio(&p("/x/album.cue"), &audios).unwrap();
        assert_eq!(cue, p("/x/album.cue"));
        assert_eq!(matched, Some(p("/x/Album.WAV")));
        let (_, matched2) = pair_cue_with_audio(&p("/x/missing.cue"), &audios).unwrap();
        assert_eq!(matched2, None);
    }

    #[test]
    fn 扫描不存在的文件夹_返回中文错误() {
        let err = scan_folder(Path::new("/tmp/绝不存在的目录-98765")).unwrap_err();
        assert!(err.contains("文件夹不存在"), "错误应为中文：{err}");
    }

    #[test]
    fn 完整导入流程_素材副本自包含且重复导入复用项目id() {
        let base = temp_base("flow");
        let src = base.join("album");
        let projects = base.join("projects");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("cover.jpg"), "fake-jpeg").unwrap();
        fs::write(src.join("album.cue"), "TITLE \"x\"").unwrap();

        let first = import_folder(&src, &projects).unwrap();
        assert!(first.audios.is_empty());
        assert_eq!(first.cue_files.len(), 1);
        assert_eq!(first.images.len(), 1);
        assert!(Path::new(&first.images[0]).exists());
        let pid = project_id_of(&first);
        assert!(projects.join(&pid).join("project.json").exists());

        // 删除原始素材后副本仍可用（项目自包含）
        fs::remove_file(src.join("cover.jpg")).unwrap();
        assert!(Path::new(&first.images[0]).exists());

        // 重复导入同一文件夹 → 复用项目 id，不新建目录
        fs::write(src.join("cover.jpg"), "fake-jpeg").unwrap();
        let second = import_folder(&src, &projects).unwrap();
        assert_eq!(
            project_id_of(&second), pid,
            "重复导入应复用项目 id"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    /// 空目录导入：audios 为空且不报错
    #[test]
    fn 空文件夹导入_返回空结果() {
        let base = temp_base("empty");
        let src = base.join("emptydir");
        fs::create_dir_all(&src).unwrap();
        let result = import_folder(&src, &base.join("projects")).unwrap();
        assert!(result.audios.is_empty());
        assert!(result.cue_files.is_empty());
        assert!(result.images.is_empty());
        fs::remove_dir_all(&base).unwrap();
    }

    /// 从 ImportResult 的 images 路径反推项目 id（projects/<id>/assets/...）
    fn project_id_of(result: &ImportResult) -> String {
        let path = Path::new(&result.images[0]);
        path.components()
            .rev()
            .nth(2)
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_default()
    }

    /// 集成测试：导入验收素材文件夹（DoD：≤3 秒；1 音频 + 1 CUE + 图片）。
    /// 注意：会在临时目录生成 assets 副本（约 300KB），不动原始素材。
    #[test]
    fn 集成_导入验收素材文件夹() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../audios/童安格-梦开始的地方");
        if !src.exists() {
            return; // 素材未随仓库分发时跳过
        }
        let base = temp_base("acceptance");
        let start = std::time::Instant::now();
        let result = import_folder(&src, &base.join("projects")).unwrap();
        let elapsed = start.elapsed();
        assert!(elapsed.as_secs() <= 3, "导入应在 3 秒内完成，实际 {elapsed:?}");

        // 1 个音频（探测成功，时长≈2726s）+ 1 个 CUE + 2 张图片（cover/back）
        assert_eq!(result.audios.len(), 1);
        let probe = &result.audios[0];
        assert!(probe.ok, "验收 WAV 探测失败：{:?}", probe.error);
        assert_eq!(probe.format, "wav");
        assert!((2725.0..2728.0).contains(&probe.duration_sec));
        assert_eq!(result.cue_files.len(), 1);
        assert_eq!(result.images.len(), 2);
        // CUE 与图片副本已进项目 assets/，原文件夹未被修改
        assert!(Path::new(&result.cue_files[0]).exists());
        for image in &result.images {
            assert!(Path::new(image).exists());
        }
        assert!(src.join("cover.jpg").exists());
        fs::remove_dir_all(&base).unwrap();
    }
}
