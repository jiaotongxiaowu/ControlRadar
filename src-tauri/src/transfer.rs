use crate::config;
use crate::copy::{self, CopyGuard};
use crate::error::AppError;
use crate::models::{SwitchTaskDto, TransferProgressDto};
use crate::scan;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

pub const LIBRARY_TRANSFER_EVENT: &str = "library-transfer-progress";

const EMIT_FILE_STEP: u64 = 32;
const EMIT_INTERVAL_MS: u128 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchMode {
    Copy,
    Move,
}

impl SwitchMode {
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        match raw {
            "copy" => Ok(Self::Copy),
            "move" => Ok(Self::Move),
            _ => Err(AppError::new("INVALID_PATH", "切换模式无效，只能是 copy 或 move")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Move => "move",
        }
    }
}

pub struct SwitchTask {
    pub task_id: String,
    pub target_root: PathBuf,
    pub mode: SwitchMode,
}

impl SwitchTask {
    pub fn to_dto(&self) -> SwitchTaskDto {
        SwitchTaskDto {
            task_id: self.task_id.clone(),
            target_root: self.target_root.to_string_lossy().to_string(),
            mode: self.mode.as_str().to_string(),
        }
    }
}

pub fn validate_target(current: &Path, target: &Path) -> Result<(), AppError> {
    copy::ensure_path_len(target)?;

    if same_path(current, target) {
        return Err(AppError::new("INVALID_PATH", "目标目录与当前库相同"));
    }
    if is_within(target, current) {
        return Err(AppError::new(
            "INVALID_PATH",
            "目标目录不能位于当前库内部",
        ));
    }
    if is_within(current, target) {
        return Err(AppError::new(
            "INVALID_PATH",
            "当前库不能位于目标目录内部",
        ));
    }

    if target.exists() && !is_empty_dir(target)? {
        return Err(AppError::new(
            "LIBRARY_NOT_EMPTY",
            "目标目录必须为空目录，不做合并或覆盖",
        ));
    }

    Ok(())
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn same_path(left: &Path, right: &Path) -> bool {
    normalize(left) == normalize(right)
}

fn is_within(child: &Path, parent: &Path) -> bool {
    normalize(child).starts_with(&format!("{}\\", normalize(parent)))
}

fn is_empty_dir(path: &Path) -> Result<bool, AppError> {
    let mut entries = fs::read_dir(path)
        .map_err(|err| AppError::new("IO_ERROR", format!("读取目标目录失败：{err}")))?;
    Ok(entries.next().is_none())
}

#[derive(Default)]
struct TransferCounter {
    files_done: u64,
    bytes_done: u64,
    files_total: u64,
    bytes_total: u64,
    since_emit: u64,
}

pub fn run_switch_task(app: AppHandle, current_root: PathBuf, task: SwitchTask) {
    let mut counter = TransferCounter::default();
    let outcome = execute(&app, &current_root, &task, &mut counter);

    let totals = (counter.files_total, counter.bytes_total);
    let (files_done, bytes_done) = (counter.files_done, counter.bytes_done);

    match outcome {
        Ok(note) => emit(
            &app,
            &progress(
                "finished",
                totals.0,
                totals.0,
                totals.1,
                totals.1,
                "",
                note,
            ),
        ),
        Err(message) => {
            let residue = fs::remove_dir_all(&task.target_root)
                .err()
                .map(|_| task.target_root.to_string_lossy().to_string());
            let message = match residue {
                Some(path) => format!("{message}；未能清理半成品目录：{path}"),
                None => message,
            };
            emit(
                &app,
                &progress("failed", files_done, totals.0, bytes_done, totals.1, "", Some(message)),
            );
        }
    }

    app.state::<CopyGuard>().finish(&task.task_id);
}

fn execute(
    app: &AppHandle,
    current_root: &Path,
    task: &SwitchTask,
    counter: &mut TransferCounter,
) -> Result<Option<String>, String> {
    emit(app, &progress("scanning", 0, 0, 0, 0, "", None));

    let stat = scan::scan_tree(current_root).map_err(|err| err.message)?;
    counter.files_total = stat.files;
    counter.bytes_total = stat.bytes;
    emit(
        app,
        &progress("copying", 0, stat.files, 0, stat.bytes, "", None),
    );

    let files_total = stat.files;
    let bytes_total = stat.bytes;
    let mut last_emit = Instant::now();

    copy::copy_tree(current_root, &task.target_root, &mut |files, bytes, current| {
        counter.files_done = files;
        counter.bytes_done = bytes;
        counter.since_emit += 1;

        let due = counter.since_emit >= EMIT_FILE_STEP
            || last_emit.elapsed().as_millis() >= EMIT_INTERVAL_MS;
        if due {
            counter.since_emit = 0;
            last_emit = Instant::now();
            emit(
                app,
                &progress("copying", files, files_total, bytes, bytes_total, current, None),
            );
        }
    })
    .map_err(|err| err.message)?;

    let copied = scan::scan_tree(&task.target_root).map_err(|err| err.message)?;
    if copied.files != stat.files || copied.bytes != stat.bytes {
        return Err(format!(
            "复制校验失败：源库 {} 个文件 / {} 字节，新库 {} 个文件 / {} 字节",
            stat.files, stat.bytes, copied.files, copied.bytes
        ));
    }

    let config_path = config::config_path(app).map_err(|err| err.message)?;
    let mut config = config::load_from(&config_path)
        .map_err(|err| err.message)?
        .ok_or_else(|| "库尚未初始化".to_string())?;
    config.library_root = Some(task.target_root.to_string_lossy().to_string());
    config::save_to(&config_path, &config).map_err(|err| err.message)?;

    if task.mode == SwitchMode::Move
        && let Err(err) = fs::remove_dir_all(current_root)
    {
        return Ok(Some(format!(
            "已切换到新库，但原库目录未能删除，请手动清理：{}（{err}）",
            current_root.to_string_lossy()
        )));
    }

    Ok(None)
}

fn progress(
    phase: &str,
    files_done: u64,
    files_total: u64,
    bytes_done: u64,
    bytes_total: u64,
    current_file: &str,
    message: Option<String>,
) -> TransferProgressDto {
    TransferProgressDto {
        phase: phase.to_string(),
        files_done,
        files_total,
        bytes_done,
        bytes_total,
        current_file: current_file.to_string(),
        message,
    }
}

fn emit(app: &AppHandle, dto: &TransferProgressDto) {
    let _ = app.emit(LIBRARY_TRANSFER_EVENT, dto);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-switch-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn mode_parse_accepts_known_values() {
        assert_eq!(SwitchMode::parse("copy").expect("copy"), SwitchMode::Copy);
        assert_eq!(SwitchMode::parse("move").expect("move"), SwitchMode::Move);
        assert_eq!(SwitchMode::parse("merge").expect_err("invalid").code, "INVALID_PATH");
    }

    #[test]
    fn same_path_is_rejected() {
        let dir = temp_dir("same");
        let error = validate_target(&dir, &dir).expect_err("same path");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_path_is_rejected() {
        let dir = temp_dir("nested");
        let inner = dir.join("inner");
        let error = validate_target(&dir, &inner).expect_err("inside source");
        assert_eq!(error.code, "INVALID_PATH");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_empty_target_is_rejected() {
        let root = temp_dir("non-empty");
        let current = root.join("当前库");
        let target = root.join("目标库");
        fs::create_dir_all(current.join("工作区A")).expect("current");
        fs::create_dir_all(&target).expect("target");
        fs::write(target.join("残留.txt"), b"x").expect("file");

        let error = validate_target(&current, &target).expect_err("not empty");
        assert_eq!(error.code, "LIBRARY_NOT_EMPTY");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_target_is_accepted() {
        let root = temp_dir("empty-target");
        let current = root.join("当前库");
        let target = root.join("目标库");
        fs::create_dir_all(&current).expect("current");
        fs::create_dir_all(&target).expect("target");

        validate_target(&current, &target).expect("empty target");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_target_is_accepted() {
        let root = temp_dir("missing-target");
        let current = root.join("当前库");
        fs::create_dir_all(&current).expect("current");

        validate_target(&current, &root.join("新库")).expect("missing target");
        let _ = fs::remove_dir_all(&root);
    }
}
