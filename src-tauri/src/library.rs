use crate::error::AppError;
use crate::models::{self, ProjectDto, WorkspaceContentDto, WorkspaceDto};
use crate::scan;
use crate::templates;
use crate::validate::validate_folder_name;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// v0.5 ~ v0.9 的旧布局会在工作区下自动建这三类目录；迁移时只处理这三个名字。
pub const LEGACY_TYPES: [&str; 3] = ["小说", "漫剧", "微信公众号"];

pub fn normalize_root(input: &str) -> Result<PathBuf, AppError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::new("INVALID_PATH", "库根目录不能为空"));
    }

    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppError::new(
            "INVALID_PATH",
            "请选择绝对路径作为库根目录",
        ));
    }

    Ok(path)
}

pub fn ensure_library(root: &Path) -> Result<(), AppError> {
    fs::create_dir_all(root)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建库根目录失败：{err}")))
}

pub fn list_workspaces(root: &Path) -> Result<Vec<WorkspaceDto>, AppError> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let mut workspaces: Vec<WorkspaceDto> = list_subdirs(root)
        .into_iter()
        .map(|path| {
            let name = file_name(&path);
            models::workspace_dto(root, &name)
        })
        .collect();

    workspaces.sort_by_key(|workspace| workspace.name.to_lowercase());
    Ok(workspaces)
}

pub fn workspace_exists(root: &Path, raw_name: &str) -> Result<bool, AppError> {
    let name = validate_folder_name(raw_name)?;
    Ok(root.join(name).is_dir())
}

pub fn ensure_workspace(root: &Path, raw_name: &str) -> Result<WorkspaceDto, AppError> {
    let name = validate_folder_name(raw_name)?;
    let workspace_path = root.join(&name);

    if workspace_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "工作区已存在"));
    }

    fs::create_dir_all(&workspace_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建工作区失败：{err}")))?;

    Ok(models::workspace_dto(root, &name))
}

pub fn rename_workspace(
    root: &Path,
    raw_old: &str,
    raw_new: &str,
) -> Result<WorkspaceDto, AppError> {
    let old_name = validate_folder_name(raw_old)?;
    let new_name = validate_folder_name(raw_new)?;
    let source = root.join(&old_name);

    if !source.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }
    if old_name == new_name {
        return Ok(models::workspace_dto(root, &new_name));
    }

    let target = root.join(&new_name);
    if target.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "同名工作区已存在"));
    }

    fs::rename(&source, &target)
        .map_err(|err| AppError::new("IO_ERROR", format!("重命名工作区失败：{err}")))?;

    Ok(models::workspace_dto(root, &new_name))
}

pub fn workspace_content(
    root: &Path,
    raw_workspace: &str,
) -> Result<WorkspaceContentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let mut projects = Vec::new();
    let mut legacy_count = 0;

    for project_path in list_subdirs(&workspace_path) {
        let name = file_name(&project_path);
        if LEGACY_TYPES.contains(&name.as_str()) {
            legacy_count += 1;
        }

        let stat = scan::scan_tree(&project_path).unwrap_or_default();
        projects.push(ProjectDto {
            name,
            path: project_path.to_string_lossy().to_string(),
            modified_at: modified_ms(&project_path),
            file_count: stat.files,
            size_bytes: stat.bytes,
        });
    }

    projects.sort_by(|left, right| {
        right
            .modified_at
            .cmp(&left.modified_at)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(WorkspaceContentDto {
        workspace: models::workspace_dto(root, &workspace_name),
        projects,
        has_legacy_layout: legacy_count >= 2,
    })
}

pub fn create_project(
    root: &Path,
    raw_workspace: &str,
    raw_project: &str,
    template_id: &str,
) -> Result<ProjectDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let project_name = validate_folder_name(raw_project)?;
    let template = templates::find(template_id)
        .ok_or_else(|| AppError::new("TEMPLATE_NOT_FOUND", "项目模板不存在"))?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let project_path = workspace_path.join(&project_name);
    if project_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "项目已存在"));
    }

    fs::create_dir_all(&project_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建项目失败：{err}")))?;
    templates::apply(template, &project_path)?;

    let stat = scan::scan_tree(&project_path).unwrap_or_default();

    Ok(ProjectDto {
        name: project_name,
        path: project_path.to_string_lossy().to_string(),
        modified_at: modified_ms(&project_path),
        file_count: stat.files,
        size_bytes: stat.bytes,
    })
}

pub fn rename_project(
    root: &Path,
    raw_workspace: &str,
    raw_old: &str,
    raw_new: &str,
) -> Result<ProjectDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let old_name = validate_folder_name(raw_old)?;
    let new_name = validate_folder_name(raw_new)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let source = workspace_path.join(&old_name);
    if !source.is_dir() {
        return Err(AppError::new("PROJECT_NOT_FOUND", "项目不存在"));
    }

    let target = workspace_path.join(&new_name);
    if old_name != new_name {
        if target.exists() {
            return Err(AppError::new("ALREADY_EXISTS", "同名项目已存在"));
        }

        fs::rename(&source, &target)
            .map_err(|err| AppError::new("IO_ERROR", format!("重命名项目失败：{err}")))?;
    }

    let stat = scan::scan_tree(&target).unwrap_or_default();

    Ok(ProjectDto {
        name: new_name,
        path: target.to_string_lossy().to_string(),
        modified_at: modified_ms(&target),
        file_count: stat.files,
        size_bytes: stat.bytes,
    })
}

pub fn migrate_legacy_layout(
    root: &Path,
    raw_workspace: &str,
) -> Result<WorkspaceContentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    for type_name in LEGACY_TYPES {
        let type_path = workspace_path.join(type_name);
        if !type_path.is_dir() {
            continue;
        }

        for project_path in list_subdirs(&type_path) {
            let target = unique_target(&workspace_path, &file_name(&project_path));
            fs::rename(&project_path, &target).map_err(|err| {
                AppError::new(
                    "IO_ERROR",
                    format!(
                        "迁移「{}」失败：{err}",
                        project_path.to_string_lossy()
                    ),
                )
            })?;
        }

        // 只剩空目录时移除；里面还有普通文件则保留，等待用户自行处理。
        let _ = fs::remove_dir(&type_path);
    }

    workspace_content(root, &workspace_name)
}

fn unique_target(parent: &Path, name: &str) -> PathBuf {
    let mut candidate = parent.join(name);
    let mut index = 2;

    while candidate.exists() {
        candidate = parent.join(format!("{name} - {index}"));
        index += 1;
    }

    candidate
}

fn list_subdirs(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };

    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|entry_path| entry_path.is_dir())
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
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

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "controlradar-library-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn ensure_library_creates_root_only() {
        let dir = temp_root("root-only");
        ensure_library(&dir).expect("ensure library");
        assert!(dir.is_dir());
        assert!(list_workspaces(&dir).expect("workspaces").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_workspace_creates_empty_directory() {
        let dir = temp_root("workspace");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let workspace_path = dir.join("工作区A");
        assert!(workspace_path.is_dir());
        assert_eq!(
            fs::read_dir(&workspace_path).expect("read dir").count(),
            0,
            "工作区下不应自动创建类型目录"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_is_listed_directly_under_workspace() {
        let dir = temp_root("project");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert_eq!(content.projects.len(), 1);
        assert_eq!(content.projects[0].name, "项目A");
        assert!(!content.has_legacy_layout);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_with_template_creates_preset_content() {
        let dir = temp_root("template");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let project_path = dir.join("工作区A").join("项目B");

        let project = create_project(&dir, "工作区A", "项目B", "novel").expect("project");
        assert!(project_path.join("正文").is_dir());
        assert!(project_path.join("大纲.md").is_file());
        assert_eq!(project.file_count, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_template_is_rejected() {
        let dir = temp_root("unknown-template");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error = create_project(&dir, "工作区A", "项目C", "unknown").expect_err("bad template");
        assert_eq!(error.code, "TEMPLATE_NOT_FOUND");
        assert!(!dir.join("工作区A").join("项目C").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_stats_count_files_and_bytes() {
        let dir = temp_root("stats");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");
        let project_path = dir.join("工作区A").join("项目A");
        fs::create_dir_all(project_path.join("素材")).expect("sub dir");
        fs::write(project_path.join("a.txt"), b"12345").expect("file a");
        fs::write(project_path.join("素材").join("b.txt"), b"123").expect("file b");

        let content = workspace_content(&dir, "工作区A").expect("content");
        let project = content
            .projects
            .iter()
            .find(|project| project.name == "项目A")
            .expect("project listed");
        assert_eq!(project.file_count, 2);
        assert_eq!(project.size_bytes, 8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_layout_is_detected() {
        let dir = temp_root("legacy");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        for type_name in LEGACY_TYPES {
            fs::create_dir_all(dir.join("工作区A").join(type_name)).expect("type dir");
        }

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(content.has_legacy_layout);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn single_type_named_project_is_not_legacy() {
        let dir = temp_root("not-legacy");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "小说", "blank").expect("project");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(!content.has_legacy_layout, "单个同名项目不应判定为旧布局");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_lifts_projects_and_removes_empty_types() {
        let dir = temp_root("migrate");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let legacy_project = dir.join("工作区A").join("小说").join("旧项目");
        fs::create_dir_all(&legacy_project).expect("legacy project");
        fs::create_dir_all(dir.join("工作区A").join("漫剧")).expect("empty type");
        fs::create_dir_all(dir.join("工作区A").join("微信公众号")).expect("empty type");

        let content = migrate_legacy_layout(&dir, "工作区A").expect("migrate");
        assert!(dir.join("工作区A").join("旧项目").is_dir());
        assert!(!dir.join("工作区A").join("小说").exists());
        assert!(!dir.join("工作区A").join("漫剧").exists());
        assert!(!content.has_legacy_layout);
        assert_eq!(content.projects.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_keeps_non_empty_type_directory() {
        let dir = temp_root("migrate-keep");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let type_path = dir.join("工作区A").join("小说");
        fs::create_dir_all(type_path.join("项目X")).expect("project");
        fs::write(type_path.join("散落文件.txt"), b"x").expect("loose file");

        let content = migrate_legacy_layout(&dir, "工作区A").expect("migrate");
        assert!(dir.join("工作区A").join("项目X").is_dir());
        assert!(type_path.join("散落文件.txt").is_file());
        assert!(type_path.is_dir(), "含散落文件的类型目录应保留");
        assert!(
            content.projects.iter().any(|project| project.name == "小说"),
            "残留的类型目录会作为项目展示"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_moves_directory() {
        let dir = temp_root("rename");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        fs::create_dir_all(dir.join("工作区A").join("项目A")).expect("project");

        let renamed = rename_workspace(&dir, "工作区A", "工作区B").expect("rename");
        assert_eq!(renamed.name, "工作区B");
        assert!(dir.join("工作区B").join("项目A").is_dir());
        assert!(!dir.join("工作区A").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_rejects_duplicate() {
        let dir = temp_root("rename-dup");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        ensure_workspace(&dir, "工作区B").expect("workspace");

        let error = rename_workspace(&dir, "工作区A", "工作区B").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_moves_directory() {
        let dir = temp_root("rename-project");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "novel").expect("project");
        let workspace_path = dir.join("工作区A");

        let renamed = rename_project(&dir, "工作区A", "项目A", "项目B").expect("rename");
        assert_eq!(renamed.name, "项目B");
        assert!(workspace_path.join("项目B").join("大纲.md").is_file());
        assert!(!workspace_path.join("项目A").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_rejects_duplicate() {
        let dir = temp_root("rename-project-dup");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "项目A", "blank").expect("project");
        create_project(&dir, "工作区A", "项目B", "blank").expect("project");

        let error =
            rename_project(&dir, "工作区A", "项目A", "项目B").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        assert!(dir.join("工作区A").join("项目A").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_project_rejects_missing() {
        let dir = temp_root("rename-project-missing");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error =
            rename_project(&dir, "工作区A", "不存在", "新名字").expect_err("missing");
        assert_eq!(error.code, "PROJECT_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_workspace_rejects_missing() {
        let dir = temp_root("rename-missing");
        let error = rename_workspace(&dir, "不存在", "新名字").expect_err("missing");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_workspace_is_rejected() {
        let dir = temp_root("duplicate");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let error = ensure_workspace(&dir, "工作区A").expect_err("duplicate");
        assert_eq!(error.code, "ALREADY_EXISTS");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_workspace_returns_error() {
        let dir = temp_root("missing-workspace");
        let error = workspace_content(&dir, "不存在").expect_err("missing");
        assert_eq!(error.code, "WORKSPACE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_name_is_rejected() {
        let dir = temp_root("invalid-name");
        let error = ensure_workspace(&dir, "a/b").expect_err("invalid");
        assert_eq!(error.code, "INVALID_NAME");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_root_rejects_empty() {
        let error = normalize_root("   ").expect_err("empty root");
        assert_eq!(error.code, "INVALID_PATH");
    }

    #[test]
    fn normalize_root_rejects_relative_path() {
        let error = normalize_root("relative/path").expect_err("relative root");
        assert_eq!(error.code, "INVALID_PATH");
    }

    #[test]
    fn normalize_root_accepts_absolute_path() {
        let dir = temp_root("absolute");
        let root = normalize_root(&dir.to_string_lossy()).expect("absolute root");
        assert!(root.is_absolute());
        let _ = fs::remove_dir_all(&dir);
    }
}
