<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { Modal, message } from "ant-design-vue";
import {
  EditOutlined,
  FolderOpenOutlined,
  PlusOutlined,
} from "@ant-design/icons-vue";
import { open } from "@tauri-apps/plugin-dialog";
import type { UnlistenFn } from "@tauri-apps/api/event";
import dayjs from "dayjs";
import type {
  ProjectDto,
  ProjectTemplateDto,
  SwitchMode,
  WorkspaceDto,
} from "../api/types";
import { listProjectTemplates } from "../api/commands";
import { listenCopyProgress, listenLibraryTransfer } from "../api/events";
import { openDirectory } from "../api/system";
import { useLibraryStore } from "../stores/library";
import { useProjectsStore } from "../stores/projects";
import StoryboardPanel from "../components/StoryboardPanel.vue";
import AssetLibraryView from "../components/AssetLibraryView.vue";
import SearchView from "../components/SearchView.vue";
import DownloadInboxView from "../components/DownloadInboxView.vue";

const library = useLibraryStore();
const projects = useProjectsStore();

const workspaces = computed(() => library.workspaces);
const activeWorkspaceName = computed(() => library.activeWorkspaceName);
const activeWorkspace = computed(() => library.activeWorkspace);
const allProjects = computed(() => projects.projects);

const workspaceModalOpen = ref(false);
const workspaceName = ref("");
const workspaceError = ref<string | null>(null);
const workspaceSubmitting = ref(false);

const renameModalOpen = ref(false);
const renameOld = ref("");
const renameNew = ref("");
const renameError = ref<string | null>(null);
const renameSubmitting = ref(false);

const projectModalOpen = ref(false);
const projectName = ref("");
const projectTemplate = ref("blank");
const projectError = ref<string | null>(null);
const projectSubmitting = ref(false);
const templates = ref<ProjectTemplateDto[]>([]);

const projectRenameOpen = ref(false);
const projectRenameOld = ref("");
const projectRenameNew = ref("");
const projectRenameError = ref<string | null>(null);
const projectRenameSubmitting = ref(false);

const contextMenu = ref<{ x: number; y: number } | null>(null);

const storyboardOpen = ref(false);
const storyboardProject = ref<ProjectDto | null>(null);

const activeView = ref<"projects" | "assets" | "search" | "inbox">("projects");
const assetViewRef = ref<InstanceType<typeof AssetLibraryView> | null>(null);
const searchViewRef = ref<InstanceType<typeof SearchView> | null>(null);
const inboxViewRef = ref<InstanceType<typeof DownloadInboxView> | null>(null);

const allProjectNames = computed(() =>
  allProjects.value.map((project) => project.name),
);

const viewOptions = computed(() => [
  { label: "项目", value: "projects", disabled: !activeWorkspace.value },
  { label: "资产库", value: "assets", disabled: !activeWorkspace.value },
  { label: "下载", value: "inbox", disabled: false },
  { label: "搜索", value: "search", disabled: false },
]);

const footerText = computed(() => {
  switch (activeView.value) {
    case "assets":
      return "资产以磁盘目录为准";
    case "search":
      return "索引只写应用配置目录，不改库文件";
    case "inbox":
      return "下载收件箱只读系统下载目录";
    default:
      return "项目以磁盘目录为准";
  }
});

function onGotoAssets() {
  activeView.value = "assets";
}

const templateDescription = computed(
  () =>
    templates.value.find((template) => template.id === projectTemplate.value)
      ?.description ?? "",
);

watch(
  activeWorkspaceName,
  async (name) => {
    if (!name) {
      projects.reset();
      activeView.value = "projects";
      return;
    }
    await projects.load(name);
  },
  { immediate: true },
);

function formatTime(value: number) {
  return value ? dayjs(value).format("YYYY-MM-DD HH:mm") : "—";
}

function formatSize(bytes: number) {
  if (!bytes) {
    return "0 B";
  }

  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  return index === 0 ? `${value} B` : `${value.toFixed(1)} ${units[index]}`;
}

async function onWorkspaceSelect(name: string) {
  if (name === activeWorkspaceName.value) {
    return;
  }

  try {
    await library.selectWorkspace(name);
  } catch {
    message.error("切换工作区失败");
  }
}

async function refresh() {
  if (activeView.value === "search") {
    await searchViewRef.value?.reloadIndex();
    return;
  }
  if (activeView.value === "inbox") {
    await inboxViewRef.value?.reload();
    return;
  }

  await library.load();
  if (activeWorkspaceName.value) {
    await projects.load(activeWorkspaceName.value);
  }
  if (activeView.value === "assets") {
    await assetViewRef.value?.reload();
  }
}

function onViewChange(value: string | number) {
  const next = String(value);
  if (
    next === "projects" ||
    next === "assets" ||
    next === "search" ||
    next === "inbox"
  ) {
    activeView.value = next;
  }
}

async function reloadProjects() {
  if (activeWorkspaceName.value) {
    await projects.load(activeWorkspaceName.value);
  }
}

function onContentContextMenu(event: MouseEvent) {
  const target = event.target as HTMLElement | null;
  if (
    target?.closest(
      ".project-card, .asset-card, .result-item, .inbox-row, .ant-empty, .ant-alert, .content-head, button, a, input, textarea",
    )
  ) {
    contextMenu.value = null;
    return;
  }

  contextMenu.value = {
    x: Math.min(event.clientX, window.innerWidth - 160),
    y: Math.min(event.clientY, window.innerHeight - 48),
  };
}

function closeContextMenu() {
  contextMenu.value = null;
}

function reloadFromContextMenu() {
  contextMenu.value = null;
  if (activeView.value === "assets") {
    void assetViewRef.value?.reload();
    return;
  }
  if (activeView.value === "search") {
    void searchViewRef.value?.reloadIndex();
    return;
  }
  if (activeView.value === "inbox") {
    void inboxViewRef.value?.reload();
    return;
  }
  void refresh();
}

function onContextMenuKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    closeContextMenu();
  }
}

const copyPhaseText = computed(() => {
  switch (projects.copyProgress?.phase) {
    case "scanning":
      return "正在扫描文件…";
    case "copying":
      return "正在复制…";
    case "finished":
      return "复制完成";
    case "failed":
      return "复制失败";
    default:
      return "";
  }
});

const copyPercent = computed(() => {
  const progress = projects.copyProgress;
  if (!progress) {
    return 0;
  }
  if (progress.phase === "finished") {
    return 100;
  }
  if (!progress.bytesTotal) {
    return 0;
  }
  return Math.min(100, Math.floor((progress.bytesDone / progress.bytesTotal) * 100));
});

const copyStatus = computed<"active" | "success" | "exception">(() => {
  const phase = projects.copyProgress?.phase;
  if (phase === "failed") {
    return "exception";
  }
  if (phase === "finished") {
    return "success";
  }
  return "active";
});

async function openProject(project: ProjectDto) {
  try {
    await openDirectory(project.path);
  } catch (cause) {
    message.error(`打开项目失败：${toError(cause)}`);
  }
}

async function copyProjectPath(project: ProjectDto) {
  try {
    await navigator.clipboard.writeText(project.path);
    message.success("已复制项目路径");
  } catch (cause) {
    message.error(`复制路径失败：${toError(cause)}`);
  }
}

function openStoryboard(project: ProjectDto) {
  storyboardProject.value = project;
  storyboardOpen.value = true;
}

async function startCopy(project: ProjectDto) {
  const workspace = activeWorkspaceName.value;
  if (!workspace) {
    return;
  }

  try {
    await projects.copyProject(workspace, project.name);
  } catch {
    // store 已记录错误，列表上方统一提示
  }
}

const switchModalOpen = ref(false);
const switchTarget = ref("");
const switchMode = ref<SwitchMode>("copy");
const switchConfirmed = ref(false);
const switchError = ref<string | null>(null);

const canSwitch = computed(() => {
  if (!switchTarget.value || library.switching) {
    return false;
  }
  return switchMode.value === "copy" || switchConfirmed.value;
});

const switchPhaseText = computed(() => {
  switch (library.transferProgress?.phase) {
    case "scanning":
      return "正在扫描库内容…";
    case "copying":
      return "正在复制库内容…";
    case "finished":
      return "切换完成";
    case "failed":
      return "切换失败";
    default:
      return "";
  }
});

const switchPercent = computed(() => {
  const progress = library.transferProgress;
  if (!progress) {
    return 0;
  }
  if (progress.phase === "finished") {
    return 100;
  }
  if (!progress.bytesTotal) {
    return 0;
  }
  return Math.min(100, Math.floor((progress.bytesDone / progress.bytesTotal) * 100));
});

const switchStatus = computed<"active" | "success" | "exception">(() => {
  const phase = library.transferProgress?.phase;
  if (phase === "failed") {
    return "exception";
  }
  if (phase === "finished") {
    return "success";
  }
  return "active";
});

function openSwitchModal() {
  switchTarget.value = "";
  switchMode.value = "copy";
  switchConfirmed.value = false;
  switchError.value = null;
  library.closeTransferProgress();
  switchModalOpen.value = true;
}

function closeSwitchModal() {
  if (library.switching) {
    return;
  }
  switchModalOpen.value = false;
  library.closeTransferProgress();
}

async function pickSwitchTarget() {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择新的库目录",
    });
    if (typeof selected === "string") {
      switchTarget.value = selected;
      switchError.value = null;
    }
  } catch {
    message.error("选择目录失败");
  }
}

async function startSwitch() {
  if (!canSwitch.value) {
    return;
  }

  switchError.value = null;
  try {
    await library.switchLibrary(switchTarget.value, switchMode.value);
  } catch (cause) {
    switchError.value = toError(cause);
  }
}

let unlistenCopy: UnlistenFn | null = null;
let unlistenTransfer: UnlistenFn | null = null;

onMounted(async () => {
  document.addEventListener("click", closeContextMenu);
  document.addEventListener("keydown", onContextMenuKeydown);

  try {
    templates.value = await listProjectTemplates();
  } catch {
    templates.value = [];
  }

  unlistenCopy = await listenCopyProgress((payload) => {
    projects.applyCopyProgress(payload);

    if (payload.phase === "finished") {
      message.success(`已复制为「${payload.targetName}」`);
      projects.closeCopyProgress();
      void reloadProjects();
    } else if (payload.phase === "failed") {
      message.error(payload.message ?? "复制失败");
    }
  });

  unlistenTransfer = await listenLibraryTransfer(async (payload) => {
    library.applyTransferProgress(payload);

    if (payload.phase === "finished") {
      switchModalOpen.value = false;
      library.closeTransferProgress();
      await library.load();
      await reloadProjects();
      if (payload.message) {
        message.warning(payload.message);
      } else {
        message.success("已切换到新库");
      }
    } else if (payload.phase === "failed") {
      switchError.value = payload.message ?? "切换库失败";
      message.error(payload.message ?? "切换库失败");
    }
  });
});

onUnmounted(() => {
  document.removeEventListener("click", closeContextMenu);
  document.removeEventListener("keydown", onContextMenuKeydown);
  unlistenCopy?.();
  unlistenTransfer?.();
  unlistenCopy = null;
  unlistenTransfer = null;
});

function openWorkspaceModal() {
  workspaceName.value = "";
  workspaceError.value = null;
  workspaceModalOpen.value = true;
}

async function submitWorkspace() {
  if (!workspaceName.value.trim()) {
    workspaceError.value = "请输入工作区名称";
    return;
  }

  workspaceSubmitting.value = true;
  workspaceError.value = null;
  try {
    await library.createWorkspace(workspaceName.value);
    workspaceModalOpen.value = false;
    message.success("工作区已创建");
  } catch (cause) {
    workspaceError.value = toError(cause);
  } finally {
    workspaceSubmitting.value = false;
  }
}

function openProjectModal() {
  projectName.value = "";
  projectError.value = null;
  projectModalOpen.value = true;
}

async function openProjectFromWorkspace(workspaceName: string) {
  if (workspaceName !== activeWorkspaceName.value) {
    try {
      await library.selectWorkspace(workspaceName);
      await projects.load(workspaceName);
    } catch {
      message.error("切换工作区失败");
      return;
    }
  }
  openProjectModal();
}

async function openWorkspaceFolder(workspace: WorkspaceDto) {
  try {
    await openDirectory(workspace.path);
  } catch (cause) {
    message.error(`打开工作区失败：${toError(cause)}`);
  }
}

function openRenameModal(workspace: WorkspaceDto) {
  renameOld.value = workspace.name;
  renameNew.value = workspace.name;
  renameError.value = null;
  renameModalOpen.value = true;
}

async function submitRename() {
  const next = renameNew.value.trim();
  if (!next) {
    renameError.value = "请输入工作区名称";
    return;
  }

  renameSubmitting.value = true;
  renameError.value = null;
  try {
    await library.renameWorkspace(renameOld.value, next);
    renameModalOpen.value = false;
    message.success("工作区已重命名");
  } catch (cause) {
    renameError.value = toError(cause);
  } finally {
    renameSubmitting.value = false;
  }
}

function openProjectRenameModal(project: ProjectDto) {
  projectRenameOld.value = project.name;
  projectRenameNew.value = project.name;
  projectRenameError.value = null;
  projectRenameOpen.value = true;
}

async function submitProjectRename() {
  const workspace = activeWorkspaceName.value;
  if (!workspace) {
    return;
  }

  const next = projectRenameNew.value.trim();
  if (!next) {
    projectRenameError.value = "请输入项目名称";
    return;
  }

  projectRenameSubmitting.value = true;
  projectRenameError.value = null;
  try {
    await projects.renameProject(workspace, projectRenameOld.value, next);
    projectRenameOpen.value = false;
    message.success("项目已重命名");
  } catch (cause) {
    projectRenameError.value = toError(cause);
  } finally {
    projectRenameSubmitting.value = false;
  }
}

async function submitProject() {
  const workspace = activeWorkspaceName.value;
  if (!workspace) {
    return;
  }
  if (!projectName.value.trim()) {
    projectError.value = "请输入项目名称";
    return;
  }

  projectSubmitting.value = true;
  projectError.value = null;
  try {
    await projects.createProject(
      workspace,
      projectName.value,
      projectTemplate.value,
    );
    projectModalOpen.value = false;
    message.success("项目已创建");
  } catch (cause) {
    projectError.value = toError(cause);
  } finally {
    projectSubmitting.value = false;
  }
}

const migrating = ref(false);

function migrateLegacy() {
  const workspace = activeWorkspaceName.value;
  if (!workspace || migrating.value) {
    return;
  }

  Modal.confirm({
    title: "整理旧结构",
    content:
      "把「工作区 / 类型 / 项目」里的项目上提到工作区根，并删除空的类型目录。只移动目录、不删文件；重名自动加后缀，含散落文件的类型目录会保留。",
    okText: "开始整理",
    cancelText: "取消",
    onOk: async () => {
      migrating.value = true;
      try {
        await projects.migrateLegacy(workspace);
        message.success("旧结构已整理");
      } catch (cause) {
        message.error(toError(cause));
      } finally {
        migrating.value = false;
      }
    },
  });
}

function toError(cause: unknown): string {
  if (typeof cause === "string") {
    return cause;
  }
  if (cause && typeof cause === "object" && "message" in cause) {
    return String((cause as { message: unknown }).message);
  }
  return "操作失败，请重试";
}
</script>

<template>
  <a-layout class="workspace">
    <a-layout-header class="workspace-header">
      <div class="brand">
        <span class="brand-name">ControlRadar</span>
        <a-tag color="blue">工作区</a-tag>
      </div>
      <div class="header-right">
        <span class="library-path" :title="library.appState?.libraryRoot ?? ''">
          库：{{ library.appState?.libraryRoot }}
        </span>
        <a-segmented
          :value="activeView"
          :options="viewOptions"
          size="small"
          @change="onViewChange"
        />
        <a-button
          size="small"
          :disabled="library.switching || projects.copying"
          @click="openSwitchModal"
        >
          切换库
        </a-button>
        <a-button size="small" @click="refresh">刷新</a-button>
      </div>
    </a-layout-header>

    <a-layout has-sider class="workspace-body">
      <a-layout-sider :width="240" theme="light" class="workspace-sider">
        <div class="sider-head">
          <span class="sider-title">工作区</span>
          <a-tooltip title="新建工作区">
            <a-button
              type="text"
              size="small"
              class="sider-new"
              @click="openWorkspaceModal"
            >
              <PlusOutlined />
            </a-button>
          </a-tooltip>
        </div>
        <div class="ws-list">
          <div
            v-for="workspace in workspaces"
            :key="workspace.name"
            class="ws-row"
            :class="{ 'ws-row-active': workspace.name === activeWorkspaceName }"
            @click="onWorkspaceSelect(workspace.name)"
          >
            <div class="ws-text">
              <span class="ws-name" :title="workspace.name">{{ workspace.name }}</span>
              <span class="ws-size">{{ formatSize(workspace.sizeBytes) }}</span>
            </div>
            <div class="ws-actions">
              <a-tooltip title="新建项目">
                <a-button
                  type="text"
                  size="small"
                  @click.stop="openProjectFromWorkspace(workspace.name)"
                >
                  <PlusOutlined />
                </a-button>
              </a-tooltip>
              <a-tooltip title="重命名">
                <a-button
                  type="text"
                  size="small"
                  @click.stop="openRenameModal(workspace)"
                >
                  <EditOutlined />
                </a-button>
              </a-tooltip>
              <a-tooltip title="打开资源管理器">
                <a-button
                  type="text"
                  size="small"
                  @click.stop="openWorkspaceFolder(workspace)"
                >
                  <FolderOpenOutlined />
                </a-button>
              </a-tooltip>
            </div>
          </div>
        </div>
        <a-empty
          v-if="!workspaces.length"
          class="sider-empty"
          description="还没有工作区"
        >
          <a-button type="primary" size="small" @click="openWorkspaceModal">
            新建工作区
          </a-button>
        </a-empty>
      </a-layout-sider>

      <a-layout-content class="workspace-content" @contextmenu="onContentContextMenu">
        <AssetLibraryView
          v-if="activeWorkspace && activeView === 'assets'"
          ref="assetViewRef"
          :workspace-name="activeWorkspace?.name ?? ''"
          :workspace-path="activeWorkspace?.path ?? ''"
          :all-project-names="allProjectNames"
        />

        <DownloadInboxView
          v-else-if="activeView === 'inbox'"
          ref="inboxViewRef"
          @goto-assets="onGotoAssets"
        />

        <SearchView
          v-else-if="activeView === 'search'"
          ref="searchViewRef"
          :library-root="library.appState?.libraryRoot ?? ''"
        />

        <template v-else-if="activeWorkspace">
          <div class="content-head">
            <div class="content-title">
              <a-typography-title :level="4" class="workspace-title">
                {{ activeWorkspace.name }}
              </a-typography-title>
              <span class="workspace-path" :title="activeWorkspace.path">
                {{ activeWorkspace.path }}
              </span>
            </div>
            <a-space>
              <a-button type="primary" @click="openProjectModal()">
                新建项目
              </a-button>
            </a-space>
          </div>

          <a-spin :spinning="projects.loading">
            <a-alert
              v-if="projects.error"
              type="error"
              :message="projects.error"
              show-icon
              class="content-alert"
            />

            <a-alert
              v-if="projects.hasLegacyLayout"
              type="warning"
              show-icon
              class="content-alert"
              message="检测到旧的三层结构（工作区 / 类型 / 项目）"
            >
              <template #action>
                <a-button size="small" :loading="migrating" @click="migrateLegacy">
                  整理旧结构
                </a-button>
              </template>
            </a-alert>

            <div v-if="allProjects.length" class="project-grid">
              <a-card
                v-for="project in allProjects"
                :key="project.path"
                size="small"
                class="project-card"
                :title="project.name"
              >
                <div class="project-meta">
                  修改于 {{ formatTime(project.modifiedAt) }}
                </div>
                <div class="project-meta">
                  {{ project.fileCount }} 个文件 · {{ formatSize(project.sizeBytes) }}
                </div>
                <div class="project-path" :title="project.path">
                  {{ project.path }}
                </div>
                <template #actions>
                  <a-button type="text" size="small" @click="openProject(project)">
                    打开
                  </a-button>
                  <a-button
                    type="text"
                    size="small"
                    @click="copyProjectPath(project)"
                  >
                    复制路径
                  </a-button>
                  <a-button
                    type="text"
                    size="small"
                    @click="openStoryboard(project)"
                  >
                    分镜
                  </a-button>
                  <a-button
                    type="text"
                    size="small"
                    :disabled="projects.copying"
                    @click="openProjectRenameModal(project)"
                  >
                    重命名
                  </a-button>
                  <a-button
                    type="text"
                    size="small"
                    :disabled="projects.copying"
                    @click="startCopy(project)"
                  >
                    复制
                  </a-button>
                </template>
              </a-card>
            </div>

            <a-empty v-else description="这个工作区还没有项目">
              <a-button type="primary" @click="openProjectModal()">
                新建项目
              </a-button>
            </a-empty>
          </a-spin>
        </template>

        <a-empty v-else description="先创建一个工作区">
          <a-button type="primary" @click="openWorkspaceModal">
            新建工作区
          </a-button>
        </a-empty>
      </a-layout-content>
    </a-layout>

    <a-layout-footer class="workspace-footer">
      {{ workspaces.length }} 个工作区 · {{ footerText }}
    </a-layout-footer>

    <a-modal
      v-model:open="workspaceModalOpen"
      title="新建工作区"
      ok-text="创建"
      cancel-text="取消"
      :confirm-loading="workspaceSubmitting"
      @ok="submitWorkspace"
    >
      <a-form layout="vertical">
        <a-form-item
          label="工作区名称"
          :validate-status="workspaceError ? 'error' : undefined"
          :help="workspaceError"
        >
          <a-input
            v-model:value="workspaceName"
            placeholder="例如：我的创作"
            @press-enter="submitWorkspace"
          />
        </a-form-item>
        <a-typography-text type="secondary">
          工作区会成为库根下的一个文件夹，项目直接建在工作区里。
        </a-typography-text>
      </a-form>
    </a-modal>

    <a-modal
      v-model:open="renameModalOpen"
      title="重命名工作区"
      ok-text="保存"
      cancel-text="取消"
      :confirm-loading="renameSubmitting"
      @ok="submitRename"
    >
      <a-form layout="vertical">
        <a-form-item
          label="工作区名称"
          :validate-status="renameError ? 'error' : undefined"
          :help="renameError"
        >
          <a-input v-model:value="renameNew" @press-enter="submitRename" />
        </a-form-item>
        <a-typography-text type="secondary">
          会重命名磁盘上的工作区文件夹，里面的项目不受影响。
        </a-typography-text>
      </a-form>
    </a-modal>

    <a-modal
      v-model:open="projectRenameOpen"
      title="重命名项目"
      ok-text="保存"
      cancel-text="取消"
      :confirm-loading="projectRenameSubmitting"
      @ok="submitProjectRename"
    >
      <a-form layout="vertical">
        <a-form-item
          label="项目名称"
          :validate-status="projectRenameError ? 'error' : undefined"
          :help="projectRenameError"
        >
          <a-input
            v-model:value="projectRenameNew"
            @press-enter="submitProjectRename"
          />
        </a-form-item>
        <a-typography-text type="secondary">
          会重命名磁盘上的项目文件夹，里面的文件不受影响。
        </a-typography-text>
      </a-form>
    </a-modal>

    <a-modal
      v-model:open="projectModalOpen"
      title="新建项目"
      ok-text="创建"
      cancel-text="取消"
      :confirm-loading="projectSubmitting"
      @ok="submitProject"
    >
      <a-form layout="vertical">
        <a-form-item
          label="项目名称"
          :validate-status="projectError ? 'error' : undefined"
          :help="projectError"
        >
          <a-input
            v-model:value="projectName"
            placeholder="例如：项目 A"
            @press-enter="submitProject"
          />
        </a-form-item>
        <a-form-item label="模板">
          <a-radio-group v-model:value="projectTemplate">
            <a-radio
              v-for="template in templates"
              :key="template.id"
              :value="template.id"
            >
              {{ template.name }}
            </a-radio>
          </a-radio-group>
          <div v-if="templateDescription" class="template-desc">
            {{ templateDescription }}
          </div>
        </a-form-item>
        <a-typography-text type="secondary">
          项目会创建为工作区下的一个文件夹，并按所选模板预置子目录与说明文件。
        </a-typography-text>
      </a-form>
    </a-modal>

    <a-modal
      :open="switchModalOpen"
      title="切换库"
      :footer="null"
      :closable="!library.switching"
      :mask-closable="false"
      centered
    >
      <div class="switch-body">
        <div class="switch-line">
          <span class="switch-label">当前库</span>
          <span class="switch-value">{{ library.appState?.libraryRoot }}</span>
        </div>
        <div class="switch-line">
          <span class="switch-label">目标目录</span>
          <div class="switch-picker">
            <a-input
              v-model:value="switchTarget"
              placeholder="请选择一个空目录，或直接粘贴路径"
              :disabled="library.switching"
            />
            <a-button :disabled="library.switching" @click="pickSwitchTarget">
              选择
            </a-button>
          </div>
        </div>
        <a-radio-group v-model:value="switchMode" :disabled="library.switching">
          <a-radio value="copy">复制到新库（保留原库）</a-radio>
          <a-radio value="move">迁移到新库（删除原库）</a-radio>
        </a-radio-group>
        <a-alert
          v-if="switchMode === 'move'"
          type="warning"
          show-icon
          message="迁移会在复制并校验通过、配置切换完成后删除原库目录，删除后无法恢复。"
        />
        <a-checkbox
          v-if="switchMode === 'move'"
          v-model:checked="switchConfirmed"
          :disabled="library.switching"
        >
          我确认迁移完成后删除原库
        </a-checkbox>
        <a-alert v-if="switchError" type="error" :message="switchError" show-icon />
        <div v-if="library.transferProgress" class="switch-progress">
          <a-progress :percent="switchPercent" :status="switchStatus" />
          <div class="switch-line">{{ switchPhaseText }}</div>
          <div v-if="library.transferProgress.filesTotal" class="switch-line">
            文件 {{ library.transferProgress.filesDone }} /
            {{ library.transferProgress.filesTotal }}
          </div>
          <div class="switch-file" :title="library.transferProgress.currentFile">
            {{ library.transferProgress.currentFile || "—" }}
          </div>
        </div>
        <div class="switch-actions">
          <a-button :disabled="library.switching" @click="closeSwitchModal">
            取消
          </a-button>
          <a-button
            type="primary"
            :loading="library.switching"
            :disabled="!canSwitch"
            @click="startSwitch"
          >
            开始切换
          </a-button>
        </div>
      </div>
    </a-modal>

    <a-modal
      :open="!!projects.copyProgress"
      title="复制项目"
      :footer="null"
      :closable="!projects.copying"
      :mask-closable="false"
      centered
    >
      <div v-if="projects.copyProgress" class="copy-body">
        <a-progress :percent="copyPercent" :status="copyStatus" />
        <div class="copy-line">{{ copyPhaseText }}</div>
        <div v-if="projects.copyProgress.filesTotal" class="copy-line copy-meta">
          文件 {{ projects.copyProgress.filesDone }} /
          {{ projects.copyProgress.filesTotal }} · 目标「{{
            projects.copyProgress.targetName
          }}」
        </div>
        <div class="copy-line copy-file" :title="projects.copyProgress.currentFile">
          {{ projects.copyProgress.currentFile || "—" }}
        </div>
        <a-alert
          v-if="projects.copyProgress.message"
          type="error"
          :message="projects.copyProgress.message"
          show-icon
        />
        <div class="copy-actions">
          <a-button v-if="!projects.copying" @click="projects.closeCopyProgress">
            关闭
          </a-button>
        </div>
      </div>
    </a-modal>
    <StoryboardPanel
      v-model:open="storyboardOpen"
      :workspace-name="activeWorkspaceName ?? ''"
      :project="storyboardProject"
    />

    <Teleport to="body">
      <div
        v-if="contextMenu"
        class="context-menu"
        :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
      >
        <button
          type="button"
          class="context-menu-item"
          @click="reloadFromContextMenu"
        >
          重新加载
        </button>
      </div>
    </Teleport>
  </a-layout>
</template>

<style scoped>
.workspace {
  min-height: 100vh;
}

.workspace-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 0 24px;
  background: #ffffff;
  border-bottom: 1px solid #f0f0f0;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
}

.brand-name {
  font-size: 18px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.88);
}

.header-right {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.library-path {
  overflow: hidden;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.workspace-body {
  min-height: 0;
}

.workspace-sider {
  border-right: 1px solid #f0f0f0;
}

.sider-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px 4px;
}

.sider-title {
  font-size: 13px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.65);
}

.sider-empty {
  margin-top: 24px;
}

.ws-list {
  padding: 4px 8px 8px;
}

.ws-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-radius: 6px;
  cursor: pointer;
}

.ws-row:hover {
  background: rgba(0, 0, 0, 0.04);
}

.ws-row-active {
  color: #1677ff;
  background: #e6f4ff;
}

.ws-row-active:hover {
  background: #e6f4ff;
}

.ws-text {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}

.ws-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ws-size {
  font-size: 11px;
  color: rgba(0, 0, 0, 0.45);
}

.ws-actions {
  display: flex;
  flex: none;
  gap: 2px;
  opacity: 0;
  transition: opacity 0.15s;
}

.ws-row:hover .ws-actions {
  opacity: 1;
}

.sider-new {
  opacity: 0;
  transition: opacity 0.15s;
}

.sider-head:hover .sider-new {
  opacity: 1;
}

.template-desc {
  margin-top: 6px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.workspace-content {
  display: flex;
  flex-direction: column;
  padding: 24px;
  gap: 16px;
}

.content-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.content-title {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.workspace-title {
  margin-bottom: 0 !important;
}

.workspace-path {
  overflow: hidden;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.content-alert {
  margin-bottom: 16px;
}

.project-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 16px;
}

.project-card {
  min-width: 0;
}

.project-meta {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.project-path {
  margin-top: 6px;
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.workspace-footer {
  padding: 8px 24px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  text-align: center;
  background: #ffffff;
  border-top: 1px solid #f0f0f0;
}

.copy-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.copy-line {
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
}

.copy-meta {
  color: rgba(0, 0, 0, 0.45);
}

.copy-file {
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.copy-actions {
  display: flex;
  justify-content: flex-end;
}

.switch-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.switch-line {
  display: flex;
  gap: 8px;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
}

.switch-label {
  flex: none;
  width: 64px;
  color: rgba(0, 0, 0, 0.45);
}

.switch-value {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.switch-picker {
  display: flex;
  flex: 1;
  gap: 8px;
  min-width: 0;
}

.switch-progress {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.switch-file {
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.switch-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.context-menu {
  position: fixed;
  z-index: 1050;
  min-width: 140px;
  padding: 4px;
  background: #ffffff;
  border: 1px solid #f0f0f0;
  border-radius: 8px;
  box-shadow: 0 6px 24px rgba(0, 0, 0, 0.12);
}

.context-menu-item {
  display: flex;
  width: 100%;
  padding: 6px 12px;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.88);
  text-align: left;
  background: transparent;
  border: 0;
  border-radius: 4px;
  cursor: pointer;
}

.context-menu-item:hover {
  background: rgba(0, 0, 0, 0.04);
}
</style>
