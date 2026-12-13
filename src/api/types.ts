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
  fileCount: number;
  sizeBytes: number;
}

export interface WorkspaceContentDto {
  workspace: WorkspaceDto;
  projectTypes: ProjectTypeDto[];
  projects: ProjectDto[];
}

export interface ProjectTemplateDto {
  id: string;
  name: string;
  description: string;
}

export interface AppStateDto {
  initialized: boolean;
  libraryRoot: string | null;
  libraryExists: boolean;
  workspaces: WorkspaceDto[];
  lastWorkspaceName: string | null;
}

export type CopyPhase = "scanning" | "copying" | "finished" | "failed";

export interface CopyTaskDto {
  taskId: string;
  sourceName: string;
  targetName: string;
  targetPath: string;
}

export interface CopyProgressDto {
  taskId: string;
  sourceName: string;
  targetName: string;
  phase: CopyPhase;
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
  currentFile: string;
  message?: string;
}

export type TransferPhase = "scanning" | "copying" | "finished" | "failed";

export type SwitchMode = "copy" | "move";

export interface SwitchTaskDto {
  taskId: string;
  targetRoot: string;
  mode: SwitchMode;
}

export interface TransferProgressDto {
  phase: TransferPhase;
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
  currentFile: string;
  message?: string;
}
