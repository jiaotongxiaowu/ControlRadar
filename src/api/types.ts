export interface WorkspaceDto {
  name: string;
  path: string;
  fileCount: number;
  sizeBytes: number;
}

export interface ProjectDto {
  name: string;
  path: string;
  modifiedAt: number;
  fileCount: number;
  sizeBytes: number;
}

export interface WorkspaceContentDto {
  workspace: WorkspaceDto;
  projects: ProjectDto[];
  hasLegacyLayout: boolean;
}

export type AssetCategory = "角色" | "场景" | "音乐" | "人声";

export type AssetSource = "shared" | "project";

export interface AssetDto {
  name: string;
  path: string;
  category: AssetCategory;
  source: AssetSource;
  projectName: string | null;
  dirName: string;
  kind: "folder" | "file";
  fileCount: number;
  sizeBytes: number;
  modifiedAt: number;
  coverPath: string | null;
  isAudio: boolean;
}

export interface AssetLibraryDto {
  workspaceName: string;
  workspacePath: string;
  sharedPath: string;
  hasShared: boolean;
  assets: AssetDto[];
  scannedProjects: number;
}

export interface StoryboardCardDto {
  name: string;
  path: string;
  prompt: string;
  coverPath: string | null;
  fileCount: number;
  modifiedAt: number;
}

export interface StoryboardSceneDto {
  name: string;
  path: string;
  cards: StoryboardCardDto[];
}

export interface StoryboardDto {
  projectName: string;
  projectPath: string;
  hasStoryboard: boolean;
  scenes: StoryboardSceneDto[];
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
