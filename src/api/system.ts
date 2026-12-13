import { invoke } from "@tauri-apps/api/core";

export function openDirectory(path: string): Promise<void> {
  return invoke<void>("open_directory", { path });
}
