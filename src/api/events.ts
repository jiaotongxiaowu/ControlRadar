import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CopyProgressDto, TransferProgressDto } from "./types";

export const COPY_PROGRESS_EVENT = "project-copy-progress";
export const LIBRARY_TRANSFER_EVENT = "library-transfer-progress";

export function listenCopyProgress(
  handler: (payload: CopyProgressDto) => void,
): Promise<UnlistenFn> {
  return listen<CopyProgressDto>(COPY_PROGRESS_EVENT, (event) => {
    handler(event.payload);
  });
}

export function listenLibraryTransfer(
  handler: (payload: TransferProgressDto) => void,
): Promise<UnlistenFn> {
  return listen<TransferProgressDto>(LIBRARY_TRANSFER_EVENT, (event) => {
    handler(event.payload);
  });
}
