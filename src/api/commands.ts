import { invoke } from "@tauri-apps/api/core";
import type {
  AppStateDto,
  CopyTaskDto,
  ProjectDto,
  ProjectTemplateDto,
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
