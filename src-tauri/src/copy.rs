use crate::error::AppError;
use crate::models::{CopyProgressDto, CopyTaskDto};
use crate::scan::ScanStat;
use crate::validate::validate_folder_name;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

pub const COPY_PROGRESS_EVENT: &str = "project-copy-progress";

const COPY_LABEL: &str = "副本";
const MAX_COPY_INDEX: u32 = 999;
const MAX_PATH_CHARS: usize = 240;
const EMIT_FILE_STEP: u64 = 32;
const EMIT_INTERVAL_MS: u128 = 200;

#[derive(Default)]
pub struct CopyGuard {
    current: Mutex<Option<String>>,
}

impl CopyGuard {
    pub fn try_start(&self, task_id: &str) -> Result<(), AppError> {
        let mut current = self.lock()?;
        if current.is_some() {
            return Err(AppError::new(
                "COPY_IN_PROGRESS",
                "已有复制任务正在进行，请稍后再试",
            ));
        }
        *current = Some(task_id.to_string());
        Ok(())
    }

    pub fn finish(&self, task_id: &str) {
        if let Ok(mut current) = self.current.lock()
            && current.as_deref() == Some(task_id)
        {
            *current = None;
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Option<String>>, AppError> {
        self.current
            .lock()
            .map_err(|_| AppError::new("IO_ERROR", "复制任务状态不可用"))
    }
}

pub fn next_task_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("copy-{millis}")
}

pub fn copy_target_name(type_path: &Path, source_name: &str) -> Result<String, AppError> {
    for index in 0..MAX_COPY_INDEX {
        let candidate = if index == 0 {
            format!("{source_name} - {COPY_LABEL}")
        } else {
            format!("{source_name} - {COPY_LABEL} {}", index + 1)
        };

        if type_path.join(&candidate).exists() {
            continue;
        }

        return validate_folder_name(&candidate);
    }

    Err(AppError::new(
        "ALREADY_EXISTS",
        "同名副本已达上限，请先整理已有副本",
    ))
}

pub fn ensure_path_len(path: &Path) -> Result<(), AppError> {
    let text = path.to_string_lossy();
    if text.chars().count() > MAX_PATH_CHARS {
        return Err(AppError::new(
            "PATH_TOO_LONG",
            format!("路径超过 {MAX_PATH_CHARS} 个字符：{text}"),
        ));
    }
    Ok(())
}

pub fn copy_tree(
    source: &Path,
    target: &Path,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<ScanStat, AppError> {
    fs::create_dir_all(target).map_err(|err| io_error("创建目标目录失败", target, &err))?;

    let mut progress = CopyCounter::default();
    copy_dir(source, target, &mut progress, on_progress)?;

    Ok(ScanStat {
        files: progress.files_done,
        bytes: progress.bytes_done,
    })
}

#[derive(Default)]
struct CopyCounter {
    files_done: u64,
    bytes_done: u64,
    since_emit: u64,
    last_emit: Option<Instant>,
}

impl CopyCounter {
    fn emit(&mut self, on_progress: &mut dyn FnMut(u64, u64, &str), current: &str) {
        self.since_emit = 0;
        self.last_emit = Some(Instant::now());
        on_progress(self.files_done, self.bytes_done, current);
    }
}

fn copy_dir(
    source: &Path,
    target: &Path,
    progress: &mut CopyCounter,
    on_progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<(), AppError> {
    let entries = fs::read_dir(source).map_err(|err| io_error("读取源目录失败", source, &err))?;

    for entry in entries {
        let entry = entry.map_err(|err| io_error("读取源目录失败", source, &err))?;
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        ensure_path_len(&target_path)?;

        let metadata = entry
            .metadata()
            .map_err(|err| io_error("读取文件信息失败", &source_path, &err))?;

        if metadata.is_dir() {
            fs::create_dir_all(&target_path)
                .map_err(|err| io_error("创建目标目录失败", &target_path, &err))?;
            copy_dir(&source_path, &target_path, progress, on_progress)?;
        } else {
            fs::copy(&source_path, &target_path)
                .map_err(|err| io_error("复制文件失败", &source_path, &err))?;

            progress.files_done += 1;
            progress.bytes_done += metadata.len();
            progress.since_emit += 1;

            let elapsed = progress
                .last_emit
                .map(|instant| instant.elapsed().as_millis())
                .unwrap_or(u128::MAX);
            if progress.since_emit >= EMIT_FILE_STEP || elapsed >= EMIT_INTERVAL_MS {
                let current = source_path.to_string_lossy().to_string();
                progress.emit(on_progress, &current);
            }
        }
    }

    Ok(())
}

pub struct CopyTask {
    pub task_id: String,
    pub source_name: String,
    pub target_name: String,
    pub source_path: PathBuf,
    pub target_path: PathBuf,
}

#[derive(Default)]
struct CopyStats {
    files_done: u64,
    files_total: u64,
    bytes_done: u64,
    bytes_total: u64,
    current_file: String,
    message: Option<String>,
}

impl CopyTask {
    pub fn to_dto(&self) -> CopyTaskDto {
        CopyTaskDto {
            task_id: self.task_id.clone(),
            source_name: self.source_name.clone(),
            target_name: self.target_name.clone(),
            target_path: self.target_path.to_string_lossy().to_string(),
        }
    }

    fn progress(&self, phase: &str, stats: CopyStats) -> CopyProgressDto {
        CopyProgressDto {
            task_id: self.task_id.clone(),
            source_name: self.source_name.clone(),
            target_name: self.target_name.clone(),
            phase: phase.to_string(),
            files_done: stats.files_done,
            files_total: stats.files_total,
            bytes_done: stats.bytes_done,
            bytes_total: stats.bytes_total,
            current_file: stats.current_file,
            message: stats.message,
        }
    }
}

pub fn run_copy_task(app: AppHandle, task: CopyTask) {
    let files_done = std::cell::Cell::new(0u64);
    let bytes_done = std::cell::Cell::new(0u64);
    let files_total = std::cell::Cell::new(0u64);
    let bytes_total = std::cell::Cell::new(0u64);
    let outcome = execute(
        &app,
        &task,
        &files_done,
        &bytes_done,
        &files_total,
        &bytes_total,
    );

    match outcome {
        Ok(()) => emit_progress(
            &app,
            &task.progress(
                "finished",
                CopyStats {
                    files_done: files_total.get(),
                    files_total: files_total.get(),
                    bytes_done: bytes_total.get(),
                    bytes_total: bytes_total.get(),
                    ..CopyStats::default()
                },
            ),
        ),
        Err(message) => emit_progress(
            &app,
            &task.progress(
                "failed",
                CopyStats {
                    files_done: files_done.get(),
                    files_total: files_total.get(),
                    bytes_done: bytes_done.get(),
                    bytes_total: bytes_total.get(),
                    message: Some(message),
                    ..CopyStats::default()
                },
            ),
        ),
    }

    app.state::<CopyGuard>().finish(&task.task_id);
}

fn execute(
    app: &AppHandle,
    task: &CopyTask,
    files_done: &std::cell::Cell<u64>,
    bytes_done: &std::cell::Cell<u64>,
    files_total: &std::cell::Cell<u64>,
    bytes_total: &std::cell::Cell<u64>,
) -> Result<(), String> {
    emit_progress(app, &task.progress("scanning", CopyStats::default()));

    let stat = crate::scan::scan_tree(&task.source_path).map_err(|err| err.message)?;
    files_total.set(stat.files);
    bytes_total.set(stat.bytes);

    emit_progress(
        app,
        &task.progress(
            "copying",
            CopyStats {
                files_total: stat.files,
                bytes_total: stat.bytes,
                ..CopyStats::default()
            },
        ),
    );

    let copy_result = copy_tree(
        &task.source_path,
        &task.target_path,
        &mut |files, bytes, current| {
            files_done.set(files);
            bytes_done.set(bytes);
            emit_progress(
                app,
                &task.progress(
                    "copying",
                    CopyStats {
                        files_done: files,
                        files_total: stat.files,
                        bytes_done: bytes,
                        bytes_total: stat.bytes,
                        current_file: current.to_string(),
                        ..CopyStats::default()
                    },
                ),
            );
        },
    );

    copy_result.map(|_| ()).map_err(|err| {
        let residue = fs::remove_dir_all(&task.target_path)
            .err()
            .map(|_| task.target_path.to_string_lossy().to_string());
        match residue {
            Some(path) => format!("{}；未能清理残留目录：{path}", err.message),
            None => err.message,
        }
    })
}

fn emit_progress(app: &AppHandle, dto: &CopyProgressDto) {
    let _ = app.emit(COPY_PROGRESS_EVENT, dto);
}

fn io_error(action: &str, path: &Path, err: &std::io::Error) -> AppError {
    AppError::new(
        "IO_ERROR",
        format!("{action}（{}）：{err}", path.to_string_lossy()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-copy-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn copy_name_starts_with_suffix() {
        let dir = temp_dir("name-first");
        let name = copy_target_name(&dir, "项目A").expect("name");
        assert_eq!(name, "项目A - 副本");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_name_increments_when_taken() {
        let dir = temp_dir("name-increment");
        fs::create_dir_all(dir.join("项目A - 副本")).expect("first copy");
        assert_eq!(
            copy_target_name(&dir, "项目A").expect("second"),
            "项目A - 副本 2"
        );

        fs::create_dir_all(dir.join("项目A - 副本 2")).expect("second copy");
        assert_eq!(
            copy_target_name(&dir, "项目A").expect("third"),
            "项目A - 副本 3"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_name_rejects_overlong_result() {
        let dir = temp_dir("name-too-long");
        let source = "项".repeat(60);
        let error = copy_target_name(&dir, &source).expect_err("too long");
        assert_eq!(error.code, "INVALID_NAME");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_tree_preserves_files_and_empty_dirs() {
        let root = temp_dir("copy");
        let source = root.join("源项目");
        let target = root.join("源项目 - 副本");
        fs::create_dir_all(source.join("素材").join("空目录")).expect("source dirs");
        fs::write(source.join("大纲.md"), b"outline").expect("outline");
        fs::write(source.join("素材").join("图.png"), b"png").expect("image");

        let mut last = (0u64, 0u64);
        let stat = copy_tree(&source, &target, &mut |files, bytes, _| {
            last = (files, bytes);
        })
        .expect("copy");

        assert_eq!(stat.files, 2);
        assert_eq!(last.0, 1);
        assert_eq!(fs::read(target.join("大纲.md")).expect("read"), b"outline");
        assert!(target.join("素材").join("空目录").is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn guard_rejects_second_task() {
        let guard = CopyGuard::default();
        guard.try_start("task-1").expect("first task");

        let error = guard.try_start("task-2").expect_err("second task");
        assert_eq!(error.code, "COPY_IN_PROGRESS");

        guard.finish("task-1");
        guard.try_start("task-2").expect("after finish");
    }

    #[test]
    fn overlong_path_is_rejected() {
        let path = PathBuf::from(format!("C:\\{}", "长".repeat(MAX_PATH_CHARS)));
        let error = ensure_path_len(&path).expect_err("too long path");
        assert_eq!(error.code, "PATH_TOO_LONG");
    }
}
