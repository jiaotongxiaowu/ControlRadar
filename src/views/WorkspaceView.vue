<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { message } from "ant-design-vue";
import dayjs from "dayjs";
import { useLibraryStore } from "../stores/library";
import { useProjectsStore } from "../stores/projects";

const library = useLibraryStore();
const projects = useProjectsStore();

const workspaces = computed(() => library.workspaces);
const activeWorkspaceName = computed(() => library.activeWorkspaceName);
const activeWorkspace = computed(() => library.activeWorkspace);
const projectTypes = computed(() => projects.projectTypes);
const allProjects = computed(() => projects.projects);
const typeOptions = computed(() =>
  projectTypes.value.map((type) => ({ label: type.name, value: type.name })),
);

const activeType = ref("");

const workspaceModalOpen = ref(false);
const workspaceName = ref("");
const workspaceError = ref<string | null>(null);
const workspaceSubmitting = ref(false);

const typeModalOpen = ref(false);
const typeName = ref("");
const typeError = ref<string | null>(null);
const typeSubmitting = ref(false);

const projectModalOpen = ref(false);
const projectName = ref("");
const projectType = ref("");
const projectError = ref<string | null>(null);
const projectSubmitting = ref(false);

watch(
  activeWorkspaceName,
  async (name) => {
    activeType.value = "";
    if (!name) {
      projects.reset();
      return;
    }
    await projects.load(name);
    activeType.value = projectTypes.value[0]?.name ?? "";
  },
  { immediate: true },
);

watch(projectTypes, (types) => {
  if (!types.some((type) => type.name === activeType.value)) {
    activeType.value = types[0]?.name ?? "";
  }
});

function projectsOfType(typeName: string) {
  return allProjects.value.filter((project) => project.projectType === typeName);
}

function formatTime(value: number) {
  return value ? dayjs(value).format("YYYY-MM-DD HH:mm") : "—";
}

async function onWorkspaceClick({ key }: { key: string | number }) {
  try {
    await library.selectWorkspace(String(key));
  } catch {
    message.error("切换工作区失败");
  }
}

async function refresh() {
  await library.load();
  if (activeWorkspaceName.value) {
    await projects.load(activeWorkspaceName.value);
  }
}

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

function openTypeModal() {
  typeName.value = "";
  typeError.value = null;
  typeModalOpen.value = true;
}

async function submitType() {
  const workspace = activeWorkspaceName.value;
  if (!workspace) {
    return;
  }
  if (!typeName.value.trim()) {
    typeError.value = "请输入类型名称";
    return;
  }

  typeSubmitting.value = true;
  typeError.value = null;
  try {
    await projects.createType(workspace, typeName.value);
    activeType.value = typeName.value.trim();
    typeModalOpen.value = false;
    message.success("类型已创建");
  } catch (cause) {
    typeError.value = toError(cause);
  } finally {
    typeSubmitting.value = false;
  }
}

function openProjectModal(type?: string) {
  projectType.value = type ?? activeType.value;
  projectName.value = "";
  projectError.value = null;
  projectModalOpen.value = true;
}

async function submitProject() {
  const workspace = activeWorkspaceName.value;
  if (!workspace) {
    return;
  }
  if (!projectType.value) {
    projectError.value = "请选择项目类型";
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
      projectType.value,
      projectName.value,
    );
    activeType.value = projectType.value;
    projectModalOpen.value = false;
    message.success("项目已创建");
  } catch (cause) {
    projectError.value = toError(cause);
  } finally {
    projectSubmitting.value = false;
  }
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
        <a-button size="small" @click="refresh">刷新</a-button>
      </div>
    </a-layout-header>

    <a-layout has-sider class="workspace-body">
      <a-layout-sider :width="240" theme="light" class="workspace-sider">
        <div class="sider-head">
          <span class="sider-title">工作区</span>
          <a-button type="link" size="small" @click="openWorkspaceModal">
            新建
          </a-button>
        </div>
        <a-menu
          mode="inline"
          :selected-keys="activeWorkspaceName ? [activeWorkspaceName] : []"
          @click="onWorkspaceClick"
        >
          <a-menu-item v-for="workspace in workspaces" :key="workspace.name">
            {{ workspace.name }}
          </a-menu-item>
        </a-menu>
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

      <a-layout-content class="workspace-content">
        <template v-if="activeWorkspace">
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
              <a-button @click="openTypeModal">新建类型</a-button>
              <a-button
                type="primary"
                :disabled="!projectTypes.length"
                @click="openProjectModal()"
              >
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

            <a-tabs v-if="projectTypes.length" v-model:activeKey="activeType">
              <a-tab-pane
                v-for="type in projectTypes"
                :key="type.name"
                :tab="`${type.name}（${type.projectCount}）`"
              >
                <div
                  v-if="projectsOfType(type.name).length"
                  class="project-grid"
                >
                  <a-card
                    v-for="project in projectsOfType(type.name)"
                    :key="project.path"
                    size="small"
                    class="project-card"
                    :title="project.name"
                  >
                    <div class="project-meta">
                      修改于 {{ formatTime(project.modifiedAt) }}
                    </div>
                    <div class="project-path" :title="project.path">
                      {{ project.path }}
                    </div>
                  </a-card>
                </div>
                <a-empty v-else description="该类型下还没有项目">
                  <a-button type="primary" @click="openProjectModal(type.name)">
                    新建项目
                  </a-button>
                </a-empty>
              </a-tab-pane>
            </a-tabs>

            <a-empty v-else description="还没有项目类型">
              <a-button type="primary" @click="openTypeModal">
                新建类型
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
      {{ workspaces.length }} 个工作区 · 类型与项目以磁盘目录为准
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
          将自动创建 小说 / 漫剧 / 微信公众号 三个类型目录。
        </a-typography-text>
      </a-form>
    </a-modal>

    <a-modal
      v-model:open="typeModalOpen"
      title="新建项目类型"
      ok-text="创建"
      cancel-text="取消"
      :confirm-loading="typeSubmitting"
      @ok="submitType"
    >
      <a-form layout="vertical">
        <a-form-item
          label="类型名称"
          :validate-status="typeError ? 'error' : undefined"
          :help="typeError"
        >
          <a-input
            v-model:value="typeName"
            placeholder="例如：音乐"
            @press-enter="submitType"
          />
        </a-form-item>
        <a-typography-text type="secondary">
          类型会成为工作区下的子目录，可随时扩展。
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
        <a-form-item label="项目类型">
          <a-select
            v-model:value="projectType"
            :options="typeOptions"
            placeholder="选择类型"
          />
        </a-form-item>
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
        <a-typography-text type="secondary">
          项目会创建为类型目录下的一个文件夹。
        </a-typography-text>
      </a-form>
    </a-modal>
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
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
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
</style>
