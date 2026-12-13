use crate::error::AppError;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanStat {
    pub files: u64,
    pub bytes: u64,
}

pub fn scan_tree(root: &Path) -> Result<ScanStat, AppError> {
    let mut stat = ScanStat::default();
    scan_into(root, &mut stat)?;
    Ok(stat)
}

fn scan_into(dir: &Path, stat: &mut ScanStat) -> Result<(), AppError> {
    let entries = fs::read_dir(dir).map_err(|err| io_error("读取目录失败", dir, &err))?;

    for entry in entries {
        let entry = entry.map_err(|err| io_error("读取目录失败", dir, &err))?;
        let path = entry.path();
        let metadata = entry
            .metadata()
            .map_err(|err| io_error("读取文件信息失败", &path, &err))?;

        if metadata.is_dir() {
            scan_into(&path, stat)?;
        } else {
            stat.files += 1;
            stat.bytes += metadata.len();
        }
    }

    Ok(())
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

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-scan-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn scan_counts_files_and_bytes() {
        let dir = temp_dir("count");
        fs::create_dir_all(dir.join("子目录")).expect("sub dir");
        fs::write(dir.join("a.txt"), b"12345").expect("file a");
        fs::write(dir.join("子目录").join("b.txt"), b"123").expect("file b");

        let stat = scan_tree(&dir).expect("scan");
        assert_eq!(stat.files, 2);
        assert_eq!(stat.bytes, 8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_empty_dir_returns_zero() {
        let dir = temp_dir("empty");
        let stat = scan_tree(&dir).expect("scan");
        assert_eq!(stat, ScanStat::default());
        let _ = fs::remove_dir_all(&dir);
    }
}
