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

export type AssetKind = "document" | "folder" | "file";

export interface AssetDto {
  name: string;
  path: string;
  category: AssetCategory;
  source: AssetSource;
  projectName: string | null;
  dirName: string;
  kind: AssetKind;
  fileCount: number;
  sizeBytes: number;
  modifiedAt: number;
  coverPath: string | null;
  isAudio: boolean;
  excerpt: string;
  imageCount: number;
}

export interface AssetLibraryDto {
  workspaceName: string;
  workspacePath: string;
  sharedPath: string;
  hasShared: boolean;
  assets: AssetDto[];
  scannedProjects: number;
}

export interface AssetDocumentDto {
  name: string;
  path: string;
  category: AssetCategory;
  source: AssetSource;
  projectName: string | null;
  baseDir: string;
  content: string;
  modifiedAt: number;
}

export interface ImportImagesDto {
  copied: string[];
  imageDir: string;
  markdown: string;
}

export type SearchMatch = "name" | "content" | "both";

export interface SearchHitDto {
  path: string;
  fileName: string;
  ext: string;
  workspace: string;
  projectName: string | null;
  category: AssetCategory | null;
  relPath: string;
  sizeBytes: number;
  modifiedAt: number;
  snippet: string;
  matchedIn: SearchMatch;
}

export interface SearchResultDto {
  query: string;
  hits: SearchHitDto[];
  total: number;
  indexedFiles: number;
  indexedAt: number;
}

export interface IndexStatusDto {
  indexedFiles: number;
  indexedAt: number;
}

export interface DownloadFileDto {
  name: string;
  path: string;
  ext: string;
  sizeBytes: number;
  modifiedAt: number;
  isImage: boolean;
  isAudio: boolean;
}

export interface DownloadInboxDto {
  dir: string;
  files: DownloadFileDto[];
}

export interface PasteResultDto {
  targetDir: string;
  copied: string[];
  removed: string[];
}

export type PasteMode = "copy" | "cut";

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
