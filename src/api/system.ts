import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";

export function openDirectory(path: string): Promise<void> {
  return openPath(path);
}

export function revealPath(path: string): Promise<void> {
  return revealItemInDir(path);
}
