use crate::error::AppError;
use crate::library::{AUDIO_EXTS, IMAGE_EXTS, display_path};
use crate::models::{DownloadFileDto, DownloadInboxDto, PasteResultDto};
use crate::validate::validate_folder_name;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 收件箱只列文件，忽略这些系统占位文件。
const IGNORED_NAMES: [&str; 3] = ["desktop.ini", "thumbs.db", ".ds_store"];

pub fn list_files(dir: &Path) -> Result<DownloadInboxDto, AppError> {
    let mut files = Vec::new();
    if dir.is_dir()
        && let Ok(entries) = fs::read_dir(dir)
    {
        files = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                let metadata = entry.metadata().ok()?;
                if !metadata.is_file() {
                    return None;
                }

                let name = path.file_name()?.to_string_lossy().to_string();
                let lower = name.to_lowercase();
                if name.starts_with('.') || IGNORED_NAMES.contains(&lower.as_str()) {
                    return None;
                }

                let ext = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|value| value.to_lowercase())
                    .unwrap_or_default();

                Some(DownloadFileDto {
                    name,
                    path: path.to_string_lossy().to_string(),
                    is_image: IMAGE_EXTS.contains(&ext.as_str()),
                    is_audio: AUDIO_EXTS.contains(&ext.as_str()),
                    ext,
                    size_bytes: metadata.len(),
                    modified_at: modified_ms(&path),
                })
            })
            .collect();
    }

    files.sort_by(|left, right| {
        right
            .modified_at
            .cmp(&left.modified_at)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(DownloadInboxDto {
        dir: display_path(dir),
        files,
    })
}

/// 把下载目录里的文件复制 / 剪切到工作区内的目标目录。
/// 剪切会先复制并校验大小一致，再删除源文件；任一步失败都不会丢源文件。
pub fn paste(
    library_root: &Path,
    download_dir: &Path,
    raw_workspace: &str,
    raw_target: &str,
    sources: &[String],
    mode: &str,
) -> Result<PasteResultDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace = library_root.join(&workspace_name);
    if !workspace.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }
    if sources.is_empty() {
        return Err(AppError::new("NO_FILES", "剪贴板里没有文件"));
    }

    let cut = match mode {
        "copy" => false,
        "cut" => true,
        _ => return Err(AppError::new("INVALID_MODE", "未知的粘贴模式")),
    };

    let canonical_workspace = fs::canonicalize(&workspace)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取工作区失败：{err}")))?;
    let canonical_download = fs::canonicalize(download_dir)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取下载目录失败：{err}")))?;

    let target = PathBuf::from(raw_target.trim());
    if !target.is_absolute() {
        return Err(AppError::new("INVALID_PATH", "粘贴目标必须是绝对路径"));
    }
    fs::create_dir_all(&target)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建目标目录失败：{err}")))?;
    let canonical_target = fs::canonicalize(&target)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取目标目录失败：{err}")))?;
    if !canonical_target.starts_with(&canonical_workspace) {
        return Err(AppError::new("INVALID_PATH", "只能粘贴到当前工作区内"));
    }

    let mut copied = Vec::new();
    let mut removed = Vec::new();

    for source in sources {
        let source_path = fs::canonicalize(source.trim()).map_err(|_| {
            AppError::new("INVALID_PATH", format!("源文件不存在：{}", source.trim()))
        })?;

        if !source_path.starts_with(&canonical_download) {
            return Err(AppError::new("INVALID_PATH", "只能导入下载目录里的文件"));
        }
        if !source_path.is_file() {
            return Err(AppError::new("INVALID_PATH", "只支持导入文件"));
        }

        let name = source_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .ok_or_else(|| AppError::new("INVALID_PATH", "文件名无效"))?;
        let dest = unique_target(&canonical_target, &name);

        fs::copy(&source_path, &dest).map_err(|err| {
            AppError::new(
                "IO_ERROR",
                format!("复制「{name}」失败：{err}；已成功 {} 个", copied.len()),
            )
        })?;

        let source_len = fs::metadata(&source_path).map(|meta| meta.len()).unwrap_or(0);
        let dest_len = fs::metadata(&dest).map(|meta| meta.len()).unwrap_or(0);
        if source_len != dest_len {
            let _ = fs::remove_file(&dest);
            return Err(AppError::new(
                "IO_ERROR",
                format!(
                    "复制「{name}」校验失败，已回滚该文件；已成功 {} 个",
                    copied.len()
                ),
            ));
        }

        copied.push(display_path(&dest));

        if cut {
            fs::remove_file(&source_path).map_err(|err| {
                AppError::new(
                    "IO_ERROR",
                    format!("已复制「{name}」但删除源文件失败：{err}"),
                )
            })?;
            removed.push(display_path(&source_path));
        }
    }

    Ok(PasteResultDto {
        target_dir: display_path(&canonical_target),
        copied,
        removed,
    })
}

fn unique_target(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();

    let mut index = 2;
    loop {
        let next = dir.join(format!("{stem} ({index}){ext}"));
        if !next.exists() {
            return next;
        }
        index += 1;
    }
}

fn modified_ms(path: &Path) -> u64 {
    path.metadata()
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-inbox-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write(path: &Path, content: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, content).expect("write");
    }

    #[test]
    fn list_skips_directories_and_system_files() {
        let dir = temp_dir("list");
        write(&dir.join("封面.png"), b"image");
        write(&dir.join("bgm.mp3"), b"audio");
        write(&dir.join("说明.txt"), b"text");
        write(&dir.join("desktop.ini"), b"x");
        fs::create_dir_all(dir.join("子目录")).expect("folder");

        let inbox = list_files(&dir).expect("list");
        let files = inbox.files;
        let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(files.len(), 3);
        assert!(names.contains(&"封面.png"));
        assert!(names.contains(&"bgm.mp3"));
        assert!(names.contains(&"说明.txt"));

        let image = files.iter().find(|file| file.name == "封面.png").unwrap();
        assert!(image.is_image);
        assert!(!image.is_audio);
        let audio = files.iter().find(|file| file.name == "bgm.mp3").unwrap();
        assert!(audio.is_audio);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_returns_empty_for_missing_directory() {
        let dir = temp_dir("missing");
        let inbox = list_files(&dir.join("不存在")).expect("list");
        assert!(inbox.files.is_empty());
        assert!(inbox.dir.ends_with("不存在"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_copy_keeps_source_and_renames_conflicts() {
        let dir = temp_dir("copy");
        let library = dir.join("库");
        let downloads = dir.join("下载");
        let workspace = library.join("工作区A");
        fs::create_dir_all(&workspace).expect("workspace");

        let source = downloads.join("封面.png");
        write(&source, b"one");

        let target = workspace.join("资产").join("角色");
        let first = paste(
            &library,
            &downloads,
            "工作区A",
            &target.to_string_lossy(),
            &[source.to_string_lossy().to_string()],
            "copy",
        )
        .expect("paste");
        assert_eq!(first.copied.len(), 1);
        assert!(first.removed.is_empty());
        assert!(target.join("封面.png").is_file());
        assert!(source.is_file(), "复制不应删除源文件");

        let second = paste(
            &library,
            &downloads,
            "工作区A",
            &target.to_string_lossy(),
            &[source.to_string_lossy().to_string()],
            "copy",
        )
        .expect("paste again");
        assert!(second.copied[0].ends_with("封面 (2).png"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_cut_removes_source_after_copy() {
        let dir = temp_dir("cut");
        let library = dir.join("库");
        let downloads = dir.join("下载");
        let workspace = library.join("工作区A");
        fs::create_dir_all(&workspace).expect("workspace");

        let source = downloads.join("人物-01.png");
        write(&source, b"avatar");

        let target = workspace.join("资产").join("角色").join("image");
        let result = paste(
            &library,
            &downloads,
            "工作区A",
            &target.to_string_lossy(),
            &[source.to_string_lossy().to_string()],
            "cut",
        )
        .expect("paste");

        assert_eq!(result.copied.len(), 1);
        assert_eq!(result.removed.len(), 1);
        assert!(target.join("人物-01.png").is_file());
        assert!(!source.exists(), "剪切应删除源文件");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_rejects_target_outside_workspace() {
        let dir = temp_dir("outside-target");
        let library = dir.join("库");
        let downloads = dir.join("下载");
        fs::create_dir_all(library.join("工作区A")).expect("workspace");
        let source = downloads.join("a.png");
        write(&source, b"x");

        let error = paste(
            &library,
            &downloads,
            "工作区A",
            &dir.join("别处").to_string_lossy(),
            &[source.to_string_lossy().to_string()],
            "copy",
        )
        .expect_err("outside");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_rejects_source_outside_downloads() {
        let dir = temp_dir("outside-source");
        let library = dir.join("库");
        let downloads = dir.join("下载");
        let workspace = library.join("工作区A");
        fs::create_dir_all(&workspace).expect("workspace");
        fs::create_dir_all(&downloads).expect("downloads");
        let outside = dir.join("外部.png");
        write(&outside, b"x");

        let error = paste(
            &library,
            &downloads,
            "工作区A",
            &workspace.join("资产").to_string_lossy(),
            &[outside.to_string_lossy().to_string()],
            "copy",
        )
        .expect_err("outside source");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paste_rejects_unknown_mode_and_empty_selection() {
        let dir = temp_dir("bad-mode");
        let library = dir.join("库");
        let downloads = dir.join("下载");
        let workspace = library.join("工作区A");
        fs::create_dir_all(&workspace).expect("workspace");
        fs::create_dir_all(&downloads).expect("downloads");

        let empty = paste(
            &library,
            &downloads,
            "工作区A",
            &workspace.to_string_lossy(),
            &[],
            "copy",
        )
        .expect_err("empty");
        assert_eq!(empty.code, "NO_FILES");

        let source = downloads.join("a.png");
        write(&source, b"x");
        let bad = paste(
            &library,
            &downloads,
            "工作区A",
            &workspace.to_string_lossy(),
            &[source.to_string_lossy().to_string()],
            "move",
        )
        .expect_err("bad mode");
        assert_eq!(bad.code, "INVALID_MODE");
        let _ = fs::remove_dir_all(&dir);
    }
}
