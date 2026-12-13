import { invoke } from "@tauri-apps/api/core";
import type {
  AppStateDto,
  AssetDocumentDto,
  AssetLibraryDto,
  CopyTaskDto,
  DownloadInboxDto,
  ImportImagesDto,
  IndexStatusDto,
  PasteMode,
  PasteResultDto,
  ProjectDto,
  ProjectTemplateDto,
  SearchResultDto,
  StoryboardDto,
  SwitchMode,
  SwitchTaskDto,
  WorkspaceContentDto,
} from "./types";

export function getAppState(): Promise<AppStateDto> {
  return invoke<AppStateDto>("get_app_state");
}

export function initLibrary(root: string, overwrite = false): Promise<AppStateDto> {
  return invoke<AppStateDto>("init_library", { root, overwrite });
}

export function createWorkspace(name: string): Promise<AppStateDto> {
  return invoke<AppStateDto>("create_workspace", { name });
}

export function renameWorkspace(
  oldName: string,
  newName: string,
): Promise<AppStateDto> {
  return invoke<AppStateDto>("rename_workspace", { oldName, newName });
}

export function listWorkspaceContent(
  workspaceName: string,
): Promise<WorkspaceContentDto> {
  return invoke<WorkspaceContentDto>("list_workspace_content", { workspaceName });
}

export function createProject(
  workspaceName: string,
  projectName: string,
  template: string,
): Promise<ProjectDto> {
  return invoke<ProjectDto>("create_project", {
    workspaceName,
    projectName,
    template,
  });
}

export function renameProject(
  workspaceName: string,
  oldName: string,
  newName: string,
): Promise<ProjectDto> {
  return invoke<ProjectDto>("rename_project", {
    workspaceName,
    oldName,
    newName,
  });
}

export function listProjectCards(
  workspaceName: string,
  projectName: string,
): Promise<StoryboardDto> {
  return invoke<StoryboardDto>("list_project_cards", {
    workspaceName,
    projectName,
  });
}

export function saveCardPrompt(
  workspaceName: string,
  projectName: string,
  sceneName: string,
  cardName: string,
  prompt: string,
): Promise<void> {
  return invoke<void>("save_card_prompt", {
    workspaceName,
    projectName,
    sceneName,
    cardName,
    prompt,
  });
}

export function listAssets(workspaceName: string): Promise<AssetLibraryDto> {
  return invoke<AssetLibraryDto>("list_assets", { workspaceName });
}

export function initAssetDirs(workspaceName: string): Promise<void> {
  return invoke<void>("init_asset_dirs", { workspaceName });
}

export function readAssetDocument(
  workspaceName: string,
  path: string,
): Promise<AssetDocumentDto> {
  return invoke<AssetDocumentDto>("read_asset_document", {
    workspaceName,
    path,
  });
}

export function importAssetImages(
  workspaceName: string,
  documentPath: string,
  sources: string[],
): Promise<ImportImagesDto> {
  return invoke<ImportImagesDto>("import_asset_images", {
    workspaceName,
    documentPath,
    sources,
  });
}

export function syncSearchIndex(): Promise<IndexStatusDto> {
  return invoke<IndexStatusDto>("sync_search_index");
}

export function searchLibrary(query: string): Promise<SearchResultDto> {
  return invoke<SearchResultDto>("search_library", { query });
}

export function listDownloadFiles(): Promise<DownloadInboxDto> {
  return invoke<DownloadInboxDto>("list_download_files");
}

export function pasteFiles(
  workspaceName: string,
  targetDir: string,
  sources: string[],
  mode: PasteMode,
): Promise<PasteResultDto> {
  return invoke<PasteResultDto>("paste_files", {
    workspaceName,
    targetDir,
    sources,
    mode,
  });
}

export function migrateLegacyLayout(
  workspaceName: string,
): Promise<WorkspaceContentDto> {
  return invoke<WorkspaceContentDto>("migrate_legacy_layout", { workspaceName });
}

export function listProjectTemplates(): Promise<ProjectTemplateDto[]> {
  return invoke<ProjectTemplateDto[]>("list_project_templates");
}

export function setLastWorkspace(workspaceName: string): Promise<void> {
  return invoke<void>("set_last_workspace", { workspaceName });
}

export function copyProject(
  workspaceName: string,
  projectName: string,
): Promise<CopyTaskDto> {
  return invoke<CopyTaskDto>("copy_project", {
    workspaceName,
    projectName,
  });
}

export function switchLibrary(
  targetRoot: string,
  mode: SwitchMode,
): Promise<SwitchTaskDto> {
  return invoke<SwitchTaskDto>("switch_library", { targetRoot, mode });
}
