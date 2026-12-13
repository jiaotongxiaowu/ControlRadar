import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type { AppStateDto, SwitchMode, TransferProgressDto } from "../api/types";
import {
  createWorkspace as createWorkspaceApi,
  getAppState,
  initLibrary,
  renameWorkspace as renameWorkspaceApi,
  setLastWorkspace,
  switchLibrary as switchLibraryApi,
} from "../api/commands";
import { toErrorMessage } from "../api/errors";

export const useLibraryStore = defineStore("library", () => {
  const appState = ref<AppStateDto | null>(null);
  const loading = ref(true);
  const initializing = ref(false);
  const error = ref<string | null>(null);
  const switching = ref(false);
  const transferProgress = ref<TransferProgressDto | null>(null);

  const initialized = computed(() => appState.value?.initialized ?? false);
  const libraryExists = computed(() => appState.value?.libraryExists ?? false);
  const workspaces = computed(() => appState.value?.workspaces ?? []);
  const activeWorkspaceName = computed(() => {
    const last = appState.value?.lastWorkspaceName;
    if (last && workspaces.value.some((workspace) => workspace.name === last)) {
      return last;
    }
    return workspaces.value[0]?.name ?? null;
  });
  const activeWorkspace = computed(
    () =>
      workspaces.value.find(
        (workspace) => workspace.name === activeWorkspaceName.value,
      ) ?? null,
  );

  async function load() {
    loading.value = true;
    error.value = null;
    try {
      appState.value = await getAppState();
    } catch (cause) {
      error.value = toErrorMessage(cause);
    } finally {
      loading.value = false;
    }
  }

  async function initialize(root: string, overwrite = false) {
    initializing.value = true;
    error.value = null;
    try {
      appState.value = await initLibrary(root, overwrite);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    } finally {
      initializing.value = false;
    }
  }

  async function createWorkspace(name: string) {
    error.value = null;
    try {
      appState.value = await createWorkspaceApi(name);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  async function renameWorkspace(oldName: string, newName: string) {
    error.value = null;
    try {
      appState.value = await renameWorkspaceApi(oldName, newName);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  async function selectWorkspace(name: string) {
    if (!appState.value || appState.value.lastWorkspaceName === name) {
      return;
    }

    const previous = appState.value.lastWorkspaceName;
    appState.value.lastWorkspaceName = name;
    try {
      await setLastWorkspace(name);
    } catch (cause) {
      appState.value.lastWorkspaceName = previous;
      throw cause;
    }
  }

  async function switchLibrary(targetRoot: string, mode: SwitchMode) {
    if (switching.value) {
      return;
    }

    error.value = null;
    switching.value = true;
    // 占位先开进度窗：小库的事件可能早于 invoke 返回，invoke 之后不再写占位。
    transferProgress.value = {
      phase: "scanning",
      filesDone: 0,
      filesTotal: 0,
      bytesDone: 0,
      bytesTotal: 0,
      currentFile: "",
    };

    try {
      await switchLibraryApi(targetRoot, mode);
    } catch (cause) {
      switching.value = false;
      transferProgress.value = null;
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  function applyTransferProgress(payload: TransferProgressDto) {
    transferProgress.value = payload;
    if (payload.phase === "finished" || payload.phase === "failed") {
      switching.value = false;
    }
  }

  function closeTransferProgress() {
    transferProgress.value = null;
  }

  return {
    appState,
    loading,
    initializing,
    error,
    switching,
    transferProgress,
    initialized,
    libraryExists,
    workspaces,
    activeWorkspaceName,
    activeWorkspace,
    load,
    initialize,
    createWorkspace,
    renameWorkspace,
    selectWorkspace,
    switchLibrary,
    applyTransferProgress,
    closeTransferProgress,
  };
});
