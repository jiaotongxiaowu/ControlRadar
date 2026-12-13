export interface WorkspaceDto {
  name: string;
  path: string;
}

export interface ProjectTypeDto {
  name: string;
  path: string;
  projectCount: number;
}

export interface ProjectDto {
  name: string;
  projectType: string;
  path: string;
  modifiedAt: number;
}

export interface WorkspaceContentDto {
  workspace: WorkspaceDto;
  projectTypes: ProjectTypeDto[];
  projects: ProjectDto[];
}

export interface AppStateDto {
  initialized: boolean;
  libraryRoot: string | null;
  libraryExists: boolean;
  workspaces: WorkspaceDto[];
  lastWorkspaceName: string | null;
}
