use crate::config;
use crate::error::AppError;
use crate::library;
use crate::models::{self, AppStateDto, ProjectDto, WorkspaceContentDto, WorkspaceDto};
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub fn get_app_state(app: AppHandle) -> Result<AppStateDto, AppError> {
    let path = config::config_path(&app)?;
    let config = config::load_from(&path)?;
    build_state(config.as_ref())
}

#[tauri::command]
pub fn init_library(
    app: AppHandle,
    root: String,
    overwrite: bool,
) -> Result<AppStateDto, AppError> {
    let path = config::config_path(&app)?;
    let existing = match config::load_from(&path) {
        Ok(config) => config,
        Err(err) if overwrite && err.code == "CONFIG_ERROR" => None,
        Err(err) => return Err(err),
    };
    let already_initialized = existing
        .as_ref()
        .and_then(|cfg| cfg.library_root.as_ref())
        .is_some();

    if already_initialized && !overwrite {
        return Err(AppError::new(
            "ALREADY_INITIALIZED",
            "库已初始化；如需更换目录，请确认覆盖",
        ));
    }

    let root = library::normalize_root(&root)?;
    library::ensure_library(&root)?;

    let mut config = existing.unwrap_or_default();
    config.schema_version = models::SCHEMA_VERSION;
    config.library_root = Some(root.to_string_lossy().to_string());
    config.last_workspace_name = None;

    config::save_to(&path, &config)?;
    build_state(Some(&config))
}

#[tauri::command]
pub fn create_workspace(app: AppHandle, name: String) -> Result<AppStateDto, AppError> {
    let (path, mut config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;

    library::ensure_workspace(&root, &name)?;
    config.last_workspace_name = Some(name.trim().to_string());
    config::save_to(&path, &config)?;
    build_state(Some(&config))
}

#[tauri::command]
pub fn list_workspace_content(
    app: AppHandle,
    workspace_name: String,
) -> Result<WorkspaceContentDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::workspace_content(&root, &workspace_name)
}

#[tauri::command]
pub fn create_project_type(
    app: AppHandle,
    workspace_name: String,
    type_name: String,
) -> Result<WorkspaceContentDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::create_project_type(&root, &workspace_name, &type_name)
}

#[tauri::command]
pub fn create_project(
    app: AppHandle,
    workspace_name: String,
    type_name: String,
    project_name: String,
) -> Result<ProjectDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::create_project(&root, &workspace_name, &type_name, &project_name)
}

#[tauri::command]
pub fn set_last_workspace(app: AppHandle, workspace_name: String) -> Result<(), AppError> {
    let (path, mut config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;

    if !library::workspace_exists(&root, &workspace_name)? {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    config.last_workspace_name = Some(workspace_name.trim().to_string());
    config::save_to(&path, &config)
}

fn load_initialized_config(
    app: &AppHandle,
) -> Result<(PathBuf, config::AppConfig), AppError> {
    let path = config::config_path(app)?;
    let config = config::load_from(&path)?
        .ok_or_else(|| AppError::new("LIBRARY_MISSING", "库尚未初始化"))?;
    Ok((path, config))
}

fn library_root(config: &config::AppConfig) -> Result<PathBuf, AppError> {
    let root = config
        .library_root
        .as_deref()
        .ok_or_else(|| AppError::new("LIBRARY_MISSING", "库尚未初始化"))?;
    let path = PathBuf::from(root);
    if !path.is_dir() {
        return Err(AppError::new("LIBRARY_MISSING", "库根目录不存在"));
    }
    Ok(path)
}

fn build_state(config: Option<&config::AppConfig>) -> Result<AppStateDto, AppError> {
    let workspaces: Vec<WorkspaceDto> = match config.and_then(|cfg| cfg.library_root.as_deref()) {
        Some(root) if std::path::Path::new(root).is_dir() => {
            library::list_workspaces(std::path::Path::new(root))?
        }
        _ => Vec::new(),
    };

    Ok(models::app_state(config, workspaces))
}
