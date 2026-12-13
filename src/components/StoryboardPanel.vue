<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { message } from "ant-design-vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { ProjectDto, StoryboardCardDto, StoryboardDto } from "../api/types";
import { listProjectCards, saveCardPrompt } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";

const props = defineProps<{
  open: boolean;
  workspaceName: string;
  project: ProjectDto | null;
}>();

const emit = defineEmits<{ "update:open": [value: boolean] }>();

const board = ref<StoryboardDto | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const activeSceneName = ref("");

const editorOpen = ref(false);
const editingCard = ref<StoryboardCardDto | null>(null);
const promptDraft = ref("");
const saving = ref(false);

const scenes = computed(() => board.value?.scenes ?? []);
const activeScene = computed(
  () => scenes.value.find((scene) => scene.name === activeSceneName.value) ?? null,
);
const cards = computed(() => activeScene.value?.cards ?? []);

watch(
  () => [props.open, props.project?.name, props.workspaceName] as const,
  ([open]) => {
    if (open) {
      void load();
    }
  },
  { immediate: true },
);

async function load() {
  const project = props.project;
  if (!project || !props.workspaceName) {
    return;
  }

  loading.value = true;
  error.value = null;
  board.value = null;
  activeSceneName.value = "";
  try {
    board.value = await listProjectCards(props.workspaceName, project.name);
    if (!scenes.value.some((scene) => scene.name === activeSceneName.value)) {
      activeSceneName.value = scenes.value[0]?.name ?? "";
    }
  } catch (cause) {
    board.value = null;
    error.value = toErrorMessage(cause);
  } finally {
    loading.value = false;
  }
}

function promptExcerpt(prompt: string) {
  const text = prompt.trim();
  if (!text) {
    return "暂无提示词";
  }
  return text.length > 80 ? `${text.slice(0, 80)}…` : text;
}

function openEditor(card: StoryboardCardDto) {
  editingCard.value = card;
  promptDraft.value = card.prompt;
  editorOpen.value = true;
}

async function savePrompt() {
  const project = props.project;
  const scene = activeScene.value;
  const card = editingCard.value;
  if (!project || !scene || !card) {
    return;
  }

  saving.value = true;
  try {
    await saveCardPrompt(
      props.workspaceName,
      project.name,
      scene.name,
      card.name,
      promptDraft.value,
    );
    card.prompt = promptDraft.value;
    editorOpen.value = false;
    message.success("提示词已保存");
  } catch (cause) {
    message.error(`保存提示词失败：${toErrorMessage(cause)}`);
  } finally {
    saving.value = false;
  }
}

async function openProjectFolder() {
  if (!props.project) {
    return;
  }
  try {
    await openDirectory(props.project.path);
  } catch (cause) {
    message.error(`打开项目失败：${toErrorMessage(cause)}`);
  }
}

function close() {
  emit("update:open", false);
}
</script>

<template>
  <a-drawer
    :open="open"
    :width="920"
    :title="project ? `分镜板 · ${project.name}` : '分镜板'"
    placement="right"
    :destroy-on-close="true"
    @close="close"
  >
    <template #extra>
      <a-space>
        <a-button size="small" @click="load">刷新</a-button>
        <a-button size="small" @click="openProjectFolder">打开项目</a-button>
      </a-space>
    </template>

    <a-spin :spinning="loading">
      <a-alert v-if="error" type="error" :message="error" show-icon />

      <template v-else-if="board">
        <a-empty v-if="!board.hasStoryboard">
          <template #description>
            <div class="board-hint">
              <p>项目下还没有「分镜」目录。按下面的结构建好后点「刷新」：</p>
              <pre>分镜/
  01-场景名/
    S01-01-镜头名/
      提示词.md</pre>
            </div>
          </template>
          <a-button type="primary" @click="openProjectFolder">
            打开项目文件夹
          </a-button>
        </a-empty>

        <a-empty
          v-else-if="!scenes.length"
          description="「分镜」下还没有场景目录"
        >
          <a-button @click="openProjectFolder">打开项目文件夹</a-button>
        </a-empty>

        <div v-else class="board">
          <div class="scene-list">
            <button
              v-for="scene in scenes"
              :key="scene.path"
              type="button"
              class="scene-item"
              :class="{ 'scene-item-active': scene.name === activeScene?.name }"
              @click="activeSceneName = scene.name"
            >
              <span class="scene-name" :title="scene.name">{{ scene.name }}</span>
              <span class="scene-count">{{ scene.cards.length }}</span>
            </button>
          </div>

          <div class="scene-content">
            <div class="scene-head">
              <span>{{ activeScene?.name }}</span>
              <span class="scene-meta">{{ cards.length }} 张卡片</span>
            </div>

            <div v-if="cards.length" class="card-grid">
              <a-card
                v-for="card in cards"
                :key="card.path"
                size="small"
                class="story-card"
                :title="card.name"
                @click="openEditor(card)"
              >
                <div class="card-cover">
                  <img
                    v-if="card.coverPath"
                    :src="convertFileSrc(card.coverPath)"
                    :alt="card.name"
                    loading="lazy"
                  />
                  <span v-else class="cover-empty">无预览</span>
                </div>
                <div class="card-prompt">{{ promptExcerpt(card.prompt) }}</div>
                <div class="card-meta">{{ card.fileCount }} 个文件</div>
              </a-card>
            </div>

            <a-empty v-else description="这个场景还没有卡片目录" />
          </div>
        </div>
      </template>
    </a-spin>

    <a-modal
      v-model:open="editorOpen"
      :title="editingCard ? `编辑提示词 · ${editingCard.name}` : '编辑提示词'"
      ok-text="保存"
      cancel-text="取消"
      :confirm-loading="saving"
      @ok="savePrompt"
    >
      <a-textarea
        v-model:value="promptDraft"
        :rows="10"
        placeholder="写下这张卡片的画面、镜头、风格等提示词"
      />
      <div class="editor-hint">
        保存到该卡片目录下的「提示词.md」，不会改动图片与其他文件。
      </div>
    </a-modal>
  </a-drawer>
</template>

<style scoped>
.board {
  display: flex;
  gap: 16px;
  min-height: 420px;
}

.scene-list {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 4px;
  width: 200px;
  padding-right: 12px;
  border-right: 1px solid #f0f0f0;
}

.scene-item {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 10px;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.88);
  text-align: left;
  background: transparent;
  border: 0;
  border-radius: 6px;
  cursor: pointer;
}

.scene-item:hover {
  background: rgba(0, 0, 0, 0.04);
}

.scene-item-active {
  color: #1677ff;
  background: #e6f4ff;
}

.scene-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scene-count {
  flex: none;
  color: rgba(0, 0, 0, 0.45);
}

.scene-content {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
}

.scene-head {
  display: flex;
  justify-content: space-between;
  font-size: 13px;
  font-weight: 600;
}

.scene-meta {
  font-weight: 400;
  color: rgba(0, 0, 0, 0.45);
}

.card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 12px;
}

.story-card {
  cursor: pointer;
}

.card-cover {
  display: flex;
  align-items: center;
  justify-content: center;
  aspect-ratio: 16 / 9;
  margin-bottom: 8px;
  overflow: hidden;
  background: #fafafa;
  border-radius: 6px;
}

.card-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-empty {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.35);
}

.card-prompt {
  min-height: 36px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.65);
  white-space: pre-wrap;
  word-break: break-word;
}

.card-meta {
  margin-top: 8px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.board-hint {
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
  text-align: left;
}

.board-hint p {
  margin-bottom: 8px;
}

.board-hint pre {
  padding: 8px 12px;
  font-size: 12px;
  line-height: 1.6;
  background: #fafafa;
  border-radius: 6px;
}

.editor-hint {
  margin-top: 8px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}
</style>
