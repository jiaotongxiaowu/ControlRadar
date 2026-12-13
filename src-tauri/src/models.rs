use crate::config::AppConfig;
use serde::Serialize;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDto {
    pub name: String,
    pub path: String,
    pub file_count: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    pub name: String,
    pub path: String,
    pub modified_at: u64,
    pub file_count: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTemplateDto {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyTaskDto {
    pub task_id: String,
    pub source_name: String,
    pub target_name: String,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyProgressDto {
    pub task_id: String,
    pub source_name: String,
    pub target_name: String,
    pub phase: String,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub current_file: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchTaskDto {
    pub task_id: String,
    pub target_root: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgressDto {
    pub phase: String,
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub current_file: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceContentDto {
    pub workspace: WorkspaceDto,
    pub projects: Vec<ProjectDto>,
    pub has_legacy_layout: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateDto {
    pub initialized: bool,
    pub library_root: Option<String>,
    pub library_exists: bool,
    pub workspaces: Vec<WorkspaceDto>,
    pub last_workspace_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetDto {
    pub name: String,
    pub path: String,
    pub category: String,
    pub source: String,
    pub project_name: Option<String>,
    pub dir_name: String,
    /// document（Markdown 文稿）| folder（旧结构目录）| file（音频等单文件）
    pub kind: String,
    pub file_count: u64,
    pub size_bytes: u64,
    pub modified_at: u64,
    pub cover_path: Option<String>,
    pub is_audio: bool,
    /// 文稿正文纯文本摘要，用于卡片与列表。
    pub excerpt: String,
    /// 该文稿在分类 image 目录下按命名规则归属的图片数量。
    pub image_count: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetLibraryDto {
    pub workspace_name: String,
    pub workspace_path: String,
    pub shared_path: String,
    pub has_shared: bool,
    pub assets: Vec<AssetDto>,
    pub scanned_projects: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetDocumentDto {
    pub name: String,
    pub path: String,
    pub category: String,
    pub source: String,
    pub project_name: Option<String>,
    /// 文稿所在目录；前端用它把 Markdown 里的相对图片路径解析成绝对路径。
    pub base_dir: String,
    pub content: String,
    pub modified_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportImagesDto {
    pub copied: Vec<String>,
    pub image_dir: String,
    /// 可直接追加到文稿末尾的 Markdown 图片引用。
    pub markdown: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHitDto {
    pub path: String,
    pub file_name: String,
    pub ext: String,
    pub workspace: String,
    pub project_name: Option<String>,
    pub category: Option<String>,
    pub rel_path: String,
    pub size_bytes: u64,
    pub modified_at: u64,
    pub snippet: String,
    pub matched_in: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultDto {
    pub query: String,
    pub hits: Vec<SearchHitDto>,
    pub total: u64,
    pub indexed_files: u64,
    pub indexed_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatusDto {
    pub indexed_files: u64,
    pub indexed_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadFileDto {
    pub name: String,
    pub path: String,
    pub ext: String,
    pub size_bytes: u64,
    pub modified_at: u64,
    pub is_image: bool,
    pub is_audio: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadInboxDto {
    pub dir: String,
    pub files: Vec<DownloadFileDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteResultDto {
    pub target_dir: String,
    pub copied: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardCardDto {
    pub name: String,
    pub path: String,
    pub prompt: String,
    pub cover_path: Option<String>,
    pub file_count: u64,
    pub modified_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardSceneDto {
    pub name: String,
    pub path: String,
    pub cards: Vec<StoryboardCardDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardDto {
    pub project_name: String,
    pub project_path: String,
    pub has_storyboard: bool,
    pub scenes: Vec<StoryboardSceneDto>,
}

pub fn workspace_dto(root: &Path, name: &str) -> WorkspaceDto {
    WorkspaceDto {
        name: name.to_string(),
        path: root.join(name).to_string_lossy().to_string(),
        file_count: 0,
        size_bytes: 0,
    }
}

pub fn app_state(config: Option<&AppConfig>, workspaces: Vec<WorkspaceDto>) -> AppStateDto {
    let library_root = config.and_then(|cfg| cfg.library_root.clone());
    let library_exists = library_root
        .as_deref()
        .map(|root| Path::new(root).is_dir())
        .unwrap_or(false);

    AppStateDto {
        initialized: library_root.is_some(),
        library_root,
        library_exists,
        workspaces,
        last_workspace_name: config.and_then(|cfg| cfg.last_workspace_name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_without_config_is_not_initialized() {
        let state = app_state(None, Vec::new());
        assert!(!state.initialized);
        assert!(!state.library_exists);
        assert!(state.workspaces.is_empty());
        assert!(state.last_workspace_name.is_none());
    }

    #[test]
    fn workspace_dto_uses_join_path() {
        let root = Path::new("D:\\ControlRadar");
        let workspace = workspace_dto(root, "工作区A");
        assert_eq!(workspace.name, "工作区A");
        assert!(workspace.path.ends_with("工作区A"));
        assert_eq!(workspace.file_count, 0);
        assert_eq!(workspace.size_bytes, 0);
    }
}
