use crate::error::AppError;
use crate::models::{
    self, ProjectDto, ProjectTypeDto, WorkspaceContentDto, WorkspaceDto, DEFAULT_TYPES,
};
use crate::scan;
use crate::templates;
use crate::validate::validate_folder_name;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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

    for type_name in DEFAULT_TYPES {
        let type_path = workspace_path.join(type_name);
        fs::create_dir_all(&type_path).map_err(|err| {
            AppError::new("IO_ERROR", format!("创建类型目录「{type_name}」失败：{err}"))
        })?;
    }

    Ok(models::workspace_dto(root, &name))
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

    let mut project_types = Vec::new();
    let mut projects = Vec::new();

    for type_path in list_subdirs(&workspace_path) {
        let type_name = file_name(&type_path);
        let mut project_count = 0;

        for project_path in list_subdirs(&type_path) {
            let stat = scan::scan_tree(&project_path).unwrap_or_default();
            projects.push(ProjectDto {
                name: file_name(&project_path),
                project_type: type_name.clone(),
                path: project_path.to_string_lossy().to_string(),
                modified_at: modified_ms(&project_path),
                file_count: stat.files,
                size_bytes: stat.bytes,
            });
            project_count += 1;
        }

        project_types.push(ProjectTypeDto {
            name: type_name,
            path: type_path.to_string_lossy().to_string(),
            project_count,
        });
    }

    project_types.sort_by_key(|project_type| {
        let default_index = DEFAULT_TYPES
            .iter()
            .position(|name| project_type.name == *name)
            .unwrap_or(DEFAULT_TYPES.len());
        (default_index, project_type.name.to_lowercase())
    });
    projects.sort_by(|left, right| {
        right
            .modified_at
            .cmp(&left.modified_at)
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(WorkspaceContentDto {
        workspace: models::workspace_dto(root, &workspace_name),
        project_types,
        projects,
    })
}

pub fn create_project_type(
    root: &Path,
    raw_workspace: &str,
    raw_type: &str,
) -> Result<WorkspaceContentDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let type_name = validate_folder_name(raw_type)?;
    let workspace_path = root.join(&workspace_name);

    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let type_path = workspace_path.join(&type_name);
    if type_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "项目类型已存在"));
    }

    fs::create_dir_all(&type_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建类型目录失败：{err}")))?;

    workspace_content(root, &workspace_name)
}

pub fn create_project(
    root: &Path,
    raw_workspace: &str,
    raw_type: &str,
    raw_project: &str,
    template_id: &str,
) -> Result<ProjectDto, AppError> {
    let workspace_name = validate_folder_name(raw_workspace)?;
    let type_name = validate_folder_name(raw_type)?;
    let project_name = validate_folder_name(raw_project)?;
    let template = templates::find(template_id)
        .ok_or_else(|| AppError::new("TEMPLATE_NOT_FOUND", "项目模板不存在"))?;
    let type_path = root.join(&workspace_name).join(&type_name);

    if !type_path.is_dir() {
        return Err(AppError::new("TYPE_NOT_FOUND", "项目类型不存在"));
    }

    let project_path = type_path.join(&project_name);
    if project_path.exists() {
        return Err(AppError::new("ALREADY_EXISTS", "项目已存在"));
    }

    fs::create_dir_all(&project_path)
        .map_err(|err| AppError::new("IO_ERROR", format!("创建项目失败：{err}")))?;
    templates::apply(template, &project_path)?;

    let stat = scan::scan_tree(&project_path).unwrap_or_default();

    Ok(ProjectDto {
        name: project_name,
        project_type: type_name,
        path: project_path.to_string_lossy().to_string(),
        modified_at: modified_ms(&project_path),
        file_count: stat.files,
        size_bytes: stat.bytes,
    })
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
    fn ensure_workspace_creates_default_types() {
        let dir = temp_root("workspace");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        for type_name in DEFAULT_TYPES {
            assert!(dir.join("工作区A").join(type_name).is_dir());
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_type_and_project_are_listed() {
        let dir = temp_root("custom");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project_type(&dir, "工作区A", "音乐").expect("type");
        create_project(&dir, "工作区A", "音乐", "专辑一", "blank").expect("project");

        let content = workspace_content(&dir, "工作区A").expect("content");
        assert!(content
            .project_types
            .iter()
            .any(|project_type| project_type.name == "音乐"));
        assert_eq!(content.projects.len(), 1);
        assert_eq!(content.projects[0].name, "专辑一");
        assert_eq!(content.projects[0].project_type, "音乐");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_stats_count_files_and_bytes() {
        let dir = temp_root("stats");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        create_project(&dir, "工作区A", "小说", "项目A", "blank").expect("project");
        let project_path = dir.join("工作区A").join("小说").join("项目A");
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
    fn project_with_template_creates_preset_content() {
        let dir = temp_root("template");
        ensure_workspace(&dir, "工作区A").expect("workspace");
        let project_path = dir.join("工作区A").join("小说").join("项目B");

        let project = create_project(&dir, "工作区A", "小说", "项目B", "novel").expect("project");
        assert!(project_path.join("正文").is_dir());
        assert!(project_path.join("大纲.md").is_file());
        assert_eq!(project.file_count, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_template_is_rejected() {
        let dir = temp_root("unknown-template");
        ensure_workspace(&dir, "工作区A").expect("workspace");

        let error = create_project(&dir, "工作区A", "小说", "项目C", "unknown")
            .expect_err("bad template");
        assert_eq!(error.code, "TEMPLATE_NOT_FOUND");
        assert!(!dir.join("工作区A").join("小说").join("项目C").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_workspace_is_rejected() {        let dir = temp_root("duplicate");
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
