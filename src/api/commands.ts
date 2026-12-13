import { invoke } from "@tauri-apps/api/core";
import type { AppStateDto, ProjectDto, WorkspaceContentDto } from "./types";

export function getAppState(): Promise<AppStateDto> {
  return invoke<AppStateDto>("get_app_state");
}

export function initLibrary(root: string, overwrite = false): Promise<AppStateDto> {
  return invoke<AppStateDto>("init_library", { root, overwrite });
}

export function createWorkspace(name: string): Promise<AppStateDto> {
  return invoke<AppStateDto>("create_workspace", { name });
}

export function listWorkspaceContent(
  workspaceName: string,
): Promise<WorkspaceContentDto> {
  return invoke<WorkspaceContentDto>("list_workspace_content", { workspaceName });
}

export function createProjectType(
  workspaceName: string,
  typeName: string,
): Promise<WorkspaceContentDto> {
  return invoke<WorkspaceContentDto>("create_project_type", {
    workspaceName,
    typeName,
  });
}

export function createProject(
  workspaceName: string,
  typeName: string,
  projectName: string,
): Promise<ProjectDto> {
  return invoke<ProjectDto>("create_project", {
    workspaceName,
    typeName,
    projectName,
  });
}

export function setLastWorkspace(workspaceName: string): Promise<void> {
  return invoke<void>("set_last_workspace", { workspaceName });
}
