import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

export function openDirectory(path: string): Promise<void> {
  return invoke<void>("open_directory", { path });
}

export function revealPath(path: string): Promise<void> {
  return revealItemInDir(path);
}
