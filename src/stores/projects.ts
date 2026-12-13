import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type { CopyProgressDto, WorkspaceContentDto } from "../api/types";
import {
  copyProject as copyProjectApi,
  createProject as createProjectApi,
  createProjectType,
  listWorkspaceContent,
} from "../api/commands";
import { toErrorMessage } from "../api/errors";

export const useProjectsStore = defineStore("projects", () => {
  const content = ref<WorkspaceContentDto | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const copyProgress = ref<CopyProgressDto | null>(null);

  const projectTypes = computed(() => content.value?.projectTypes ?? []);
  const projects = computed(() => content.value?.projects ?? []);
  const copying = computed(() => {
    const phase = copyProgress.value?.phase;
    return phase === "scanning" || phase === "copying";
  });

  function reset() {
    content.value = null;
    error.value = null;
  }

  async function load(workspaceName: string) {
    loading.value = true;
    error.value = null;
    if (content.value?.workspace.name !== workspaceName) {
      content.value = null;
    }
    try {
      content.value = await listWorkspaceContent(workspaceName);
    } catch (cause) {
      error.value = toErrorMessage(cause);
    } finally {
      loading.value = false;
    }
  }

  async function createType(workspaceName: string, typeName: string) {
    error.value = null;
    try {
      content.value = await createProjectType(workspaceName, typeName);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  async function createProject(
    workspaceName: string,
    typeName: string,
    projectName: string,
    template: string,
  ) {
    error.value = null;
    try {
      await createProjectApi(workspaceName, typeName, projectName, template);
      await load(workspaceName);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  async function copyProject(
    workspaceName: string,
    typeName: string,
    projectName: string,
  ) {
    if (copying.value) {
      error.value = "已有复制任务正在进行，请稍后再试";
      return;
    }

    error.value = null;
    // 占位先开进度窗：小项目的事件可能早于 invoke 返回，占位必须在此写入，
    // 且 taskId 为空时允许被首个真实事件覆盖（见 applyCopyProgress）。
    copyProgress.value = {
      taskId: "",
      sourceName: projectName,
      targetName: "",
      phase: "scanning",
      filesDone: 0,
      filesTotal: 0,
      bytesDone: 0,
      bytesTotal: 0,
      currentFile: "",
    };

    try {
      await copyProjectApi(workspaceName, typeName, projectName);
    } catch (cause) {
      copyProgress.value = null;
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  function applyCopyProgress(payload: CopyProgressDto) {
    const current = copyProgress.value;
    if (current && current.taskId && current.taskId !== payload.taskId) {
      return;
    }
    copyProgress.value = payload;
  }

  function closeCopyProgress() {
    copyProgress.value = null;
  }

  return {
    content,
    loading,
    error,
    copyProgress,
    projectTypes,
    projects,
    copying,
    reset,
    load,
    createType,
    createProject,
    copyProject,
    applyCopyProgress,
    closeCopyProgress,
  };
});
