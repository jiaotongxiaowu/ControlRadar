use crate::config;
use crate::copy;
use crate::error::AppError;
use crate::inbox;
use crate::index;
use crate::library;
use crate::models::{
    self, AppStateDto, AssetDocumentDto, AssetLibraryDto, CopyTaskDto, DownloadInboxDto,
    ImportImagesDto, IndexStatusDto, PasteResultDto, ProjectDto, ProjectTemplateDto,
    SearchResultDto, StoryboardDto, SwitchTaskDto, WorkspaceContentDto, WorkspaceDto,
};
use crate::templates;
use crate::transfer;
use crate::validate;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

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
pub fn rename_workspace(
    app: AppHandle,
    old_name: String,
    new_name: String,
) -> Result<AppStateDto, AppError> {
    let (path, mut config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;

    let workspace = library::rename_workspace(&root, &old_name, &new_name)?;

    if config.last_workspace_name.as_deref() == Some(old_name.trim()) {
        config.last_workspace_name = Some(workspace.name.clone());
        config::save_to(&path, &config)?;
    }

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
pub fn create_project(
    app: AppHandle,
    workspace_name: String,
    project_name: String,
    template: Option<String>,
) -> Result<ProjectDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let template_id = template.unwrap_or_else(|| "blank".to_string());
    library::create_project(&root, &workspace_name, &project_name, &template_id)
}

#[tauri::command]
pub fn rename_project(
    app: AppHandle,
    workspace_name: String,
    old_name: String,
    new_name: String,
) -> Result<ProjectDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::rename_project(&root, &workspace_name, &old_name, &new_name)
}

#[tauri::command]
pub fn list_project_cards(
    app: AppHandle,
    workspace_name: String,
    project_name: String,
) -> Result<StoryboardDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let board = library::project_storyboard(&root, &workspace_name, &project_name)?;
    // 只放开当前项目的图片目录，供 asset protocol 读取封面。
    app.asset_protocol_scope()
        .allow_directory(&board.project_path, true)
        .map_err(|err| AppError::new("IO_ERROR", format!("注册图片目录失败：{err}")))?;
    Ok(board)
}

#[tauri::command]
pub fn list_assets(app: AppHandle, workspace_name: String) -> Result<AssetLibraryDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let data = library::list_assets(&root, &workspace_name)?;
    // 资产页要显示封面与试听音频，放开当前工作区的 asset protocol 读取。
    app.asset_protocol_scope()
        .allow_directory(&data.workspace_path, true)
        .map_err(|err| AppError::new("IO_ERROR", format!("注册资产目录失败：{err}")))?;
    Ok(data)
}

#[tauri::command]
pub fn init_asset_dirs(app: AppHandle, workspace_name: String) -> Result<(), AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::init_asset_dirs(&root, &workspace_name)
}

#[tauri::command]
pub fn read_asset_document(
    app: AppHandle,
    workspace_name: String,
    path: String,
) -> Result<AssetDocumentDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let document = library::read_asset_document(&root, &workspace_name, &path)?;
    allow_workspace_assets(&app, &root, &workspace_name)?;
    Ok(document)
}

#[tauri::command]
pub fn import_asset_images(
    app: AppHandle,
    workspace_name: String,
    document_path: String,
    sources: Vec<String>,
) -> Result<ImportImagesDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let result = library::import_asset_images(&root, &workspace_name, &document_path, &sources)?;
    allow_workspace_assets(&app, &root, &workspace_name)?;
    Ok(result)
}

#[tauri::command]
pub fn sync_search_index(app: AppHandle) -> Result<IndexStatusDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    index::sync(&index_db_path(&app)?, &root)
}

#[tauri::command]
pub fn search_library(app: AppHandle, query: String) -> Result<SearchResultDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    index::search(&index_db_path(&app)?, &root, &query, None)
}

#[tauri::command]
pub fn list_download_files(app: AppHandle) -> Result<DownloadInboxDto, AppError> {
    inbox::list_files(&download_dir(&app)?)
}

#[tauri::command]
pub fn paste_files(
    app: AppHandle,
    workspace_name: String,
    target_dir: String,
    sources: Vec<String>,
    mode: String,
) -> Result<PasteResultDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    let result = inbox::paste(
        &root,
        &download_dir(&app)?,
        &workspace_name,
        &target_dir,
        &sources,
        &mode,
    )?;
    // 粘贴后放开当前工作区，资产页刷新即可读到新素材。
    allow_workspace_assets(&app, &root, &workspace_name)?;
    Ok(result)
}

#[tauri::command]
pub fn save_card_prompt(
    app: AppHandle,
    workspace_name: String,
    project_name: String,
    scene_name: String,
    card_name: String,
    prompt: String,
) -> Result<(), AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::save_card_prompt(
        &root,
        &workspace_name,
        &project_name,
        &scene_name,
        &card_name,
        &prompt,
    )
}

#[tauri::command]
pub fn open_directory(app: AppHandle, path: String) -> Result<(), AppError> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|err| AppError::new("IO_ERROR", format!("打开目录失败：{err}")))
}

#[tauri::command]
pub fn list_project_templates() -> Vec<ProjectTemplateDto> {
    templates::all()
}

#[tauri::command]
pub fn migrate_legacy_layout(
    app: AppHandle,
    workspace_name: String,
) -> Result<WorkspaceContentDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;
    library::migrate_legacy_layout(&root, &workspace_name)
}

#[tauri::command]
pub fn copy_project(
    app: AppHandle,
    guard: tauri::State<'_, copy::CopyGuard>,
    workspace_name: String,
    project_name: String,
) -> Result<CopyTaskDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let root = library_root(&config)?;

    let workspace = validate::validate_folder_name(&workspace_name)?;
    let source_name = validate::validate_folder_name(&project_name)?;

    let workspace_path = root.join(&workspace);
    if !workspace_path.is_dir() {
        return Err(AppError::new("WORKSPACE_NOT_FOUND", "工作区不存在"));
    }

    let source_path = workspace_path.join(&source_name);
    if !source_path.is_dir() {
        return Err(AppError::new("PROJECT_NOT_FOUND", "项目不存在"));
    }

    let target_name = copy::copy_target_name(&workspace_path, &source_name)?;
    let target_path = workspace_path.join(&target_name);
    copy::ensure_path_len(&target_path)?;

    let task = copy::CopyTask {
        task_id: copy::next_task_id(),
        source_name,
        target_name,
        source_path,
        target_path,
    };

    guard.try_start(&task.task_id)?;
    let dto = task.to_dto();

    let handle = app.clone();
    std::thread::spawn(move || copy::run_copy_task(handle, task));

    Ok(dto)
}

#[tauri::command]
pub fn switch_library(
    app: AppHandle,
    guard: tauri::State<'_, copy::CopyGuard>,
    target_root: String,
    mode: String,
) -> Result<SwitchTaskDto, AppError> {
    let (_, config) = load_initialized_config(&app)?;
    let current_root = library_root(&config)?;
    let target = library::normalize_root(&target_root)?;
    let switch_mode = transfer::SwitchMode::parse(&mode)?;
    transfer::validate_target(&current_root, &target)?;

    let task = transfer::SwitchTask {
        task_id: copy::next_task_id(),
        target_root: target,
        mode: switch_mode,
    };

    guard.try_start(&task.task_id)?;
    let dto = task.to_dto();

    let handle = app.clone();
    std::thread::spawn(move || transfer::run_switch_task(handle, current_root, task));

    Ok(dto)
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

/// 全文索引库放在应用配置目录，不写进用户库，避免污染业务目录。
fn index_db_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("index.db"))
        .map_err(|err| AppError::new("INDEX_ERROR", format!("无法定位索引目录：{err}")))
}

/// 下载收件箱固定读系统「下载」目录，不提供任意目录浏览。
fn download_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .download_dir()
        .map_err(|err| AppError::new("IO_ERROR", format!("无法定位下载目录：{err}")))
}

fn allow_workspace_assets(
    app: &AppHandle,
    root: &Path,
    workspace_name: &str,
) -> Result<(), AppError> {
    let name = validate::validate_folder_name(workspace_name)?;
    app.asset_protocol_scope()
        .allow_directory(root.join(name), true)
        .map_err(|err| AppError::new("IO_ERROR", format!("注册资产目录失败：{err}")))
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
