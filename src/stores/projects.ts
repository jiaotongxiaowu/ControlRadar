import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type { WorkspaceContentDto } from "../api/types";
import {
  createProject as createProjectApi,
  createProjectType,
  listWorkspaceContent,
} from "../api/commands";
import { toErrorMessage } from "../api/errors";

export const useProjectsStore = defineStore("projects", () => {
  const content = ref<WorkspaceContentDto | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);

  const projectTypes = computed(() => content.value?.projectTypes ?? []);
  const projects = computed(() => content.value?.projects ?? []);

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
  ) {
    error.value = null;
    try {
      await createProjectApi(workspaceName, typeName, projectName);
      await load(workspaceName);
    } catch (cause) {
      error.value = toErrorMessage(cause);
      throw cause;
    }
  }

  return {
    content,
    loading,
    error,
    projectTypes,
    projects,
    reset,
    load,
    createType,
    createProject,
  };
});
