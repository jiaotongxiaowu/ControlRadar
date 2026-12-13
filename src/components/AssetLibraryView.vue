<script setup lang="ts">
import { computed, onUnmounted, ref, watch, type Component } from "vue";
import { message } from "ant-design-vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AppstoreOutlined,
  CustomerServiceOutlined,
  FolderOpenOutlined,
  PauseCircleOutlined,
  PictureOutlined,
  PlayCircleOutlined,
  SearchOutlined,
  SoundOutlined,
  UserOutlined,
} from "@ant-design/icons-vue";
import dayjs from "dayjs";
import type { AssetCategory, AssetDto, AssetLibraryDto } from "../api/types";
import { initAssetDirs, listAssets } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";

const props = defineProps<{
  workspaceName: string;
  workspacePath: string;
}>();

const CATEGORY_ORDER: AssetCategory[] = ["角色", "场景", "音乐", "人声"];

const categoryMeta: Record<
  AssetCategory,
  { color: string; tint: string; icon: Component }
> = {
  角色: { color: "#d46b08", tint: "#fff7e6", icon: UserOutlined },
  场景: { color: "#389e0d", tint: "#f6ffed", icon: PictureOutlined },
  音乐: { color: "#531dab", tint: "#f9f0ff", icon: CustomerServiceOutlined },
  人声: { color: "#096dd9", tint: "#e6f4ff", icon: SoundOutlined },
};

const library = ref<AssetLibraryDto | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const initializing = ref(false);

const keyword = ref("");
const category = ref<AssetCategory | "all">("all");
const source = ref("all");

const audioRef = ref<HTMLAudioElement | null>(null);
const playingPath = ref("");

const assets = computed(() => library.value?.assets ?? []);

const projectNames = computed(() => {
  const names = new Set<string>();
  for (const asset of assets.value) {
    if (asset.projectName) {
      names.add(asset.projectName);
    }
  }
  return [...names].sort((left, right) => left.localeCompare(right, "zh-CN"));
});

const sourceOptions = computed(() => [
  { value: "all", label: "全部来源" },
  { value: "shared", label: "共享资产" },
  ...projectNames.value.map((name) => ({
    value: `project:${name}`,
    label: name,
  })),
]);

const sourceFiltered = computed(() => {
  if (source.value === "all") {
    return assets.value;
  }
  if (source.value === "shared") {
    return assets.value.filter((asset) => asset.source === "shared");
  }
  const projectName = source.value.slice("project:".length);
  return assets.value.filter((asset) => asset.projectName === projectName);
});

const searched = computed(() => {
  const query = keyword.value.trim().toLowerCase();
  if (!query) {
    return sourceFiltered.value;
  }
  return sourceFiltered.value.filter((asset) =>
    [asset.name, asset.category, asset.dirName, asset.projectName ?? ""]
      .join(" ")
      .toLowerCase()
      .includes(query),
  );
});

const categoryCounts = computed<Record<AssetCategory, number>>(() => {
  const counts: Record<AssetCategory, number> = {
    角色: 0,
    场景: 0,
    音乐: 0,
    人声: 0,
  };
  for (const asset of searched.value) {
    counts[asset.category] += 1;
  }
  return counts;
});

const tabs = computed(() => [
  { key: "all" as const, label: "全部", count: searched.value.length },
  ...CATEGORY_ORDER.map((name) => ({
    key: name,
    label: name,
    count: categoryCounts.value[name],
  })),
]);

const visible = computed(() =>
  category.value === "all"
    ? searched.value
    : searched.value.filter((asset) => asset.category === category.value),
);

const filtered = computed(
  () => keyword.value.trim() !== "" || source.value !== "all" || category.value !== "all",
);

watch(
  () => props.workspaceName,
  () => {
    keyword.value = "";
    category.value = "all";
    source.value = "all";
    void load();
  },
  { immediate: true },
);

async function load() {
  if (!props.workspaceName) {
    return;
  }

  loading.value = true;
  error.value = null;
  stopAudio();
  try {
    library.value = await listAssets(props.workspaceName);
    if (!sourceOptions.value.some((option) => option.value === source.value)) {
      source.value = "all";
    }
  } catch (cause) {
    library.value = null;
    error.value = toErrorMessage(cause);
  } finally {
    loading.value = false;
  }
}

async function initializeDirs() {
  if (initializing.value) {
    return;
  }

  initializing.value = true;
  try {
    await initAssetDirs(props.workspaceName);
    message.success("共享资产目录已创建");
    await load();
  } catch (cause) {
    message.error(`创建资产目录失败：${toErrorMessage(cause)}`);
  } finally {
    initializing.value = false;
  }
}

function resetFilters() {
  keyword.value = "";
  category.value = "all";
  source.value = "all";
}

function metaOf(name: AssetCategory) {
  return categoryMeta[name];
}

async function openAsset(asset: AssetDto) {
  try {
    await openDirectory(folderOf(asset));
  } catch (cause) {
    message.error(`打开资产失败：${toErrorMessage(cause)}`);
  }
}

async function openWorkspaceRoot() {
  try {
    await openDirectory(props.workspacePath);
  } catch (cause) {
    message.error(`打开工作区失败：${toErrorMessage(cause)}`);
  }
}

async function copyAssetPath(asset: AssetDto) {
  try {
    await navigator.clipboard.writeText(asset.path);
    message.success("已复制资产路径");
  } catch (cause) {
    message.error(`复制路径失败：${toErrorMessage(cause)}`);
  }
}

function folderOf(asset: AssetDto) {
  if (asset.kind === "folder") {
    return asset.path;
  }
  const index = Math.max(
    asset.path.lastIndexOf("\\"),
    asset.path.lastIndexOf("/"),
  );
  return index > 0 ? asset.path.slice(0, index) : asset.path;
}

function toggleAudio(asset: AssetDto) {
  const element = audioRef.value;
  if (!element) {
    return;
  }

  if (playingPath.value === asset.path) {
    stopAudio();
    return;
  }

  element.src = convertFileSrc(asset.path);
  playingPath.value = asset.path;
  void element.play().catch(() => {
    playingPath.value = "";
    message.error("无法播放该音频");
  });
}

function stopAudio() {
  const element = audioRef.value;
  if (element) {
    element.pause();
    element.removeAttribute("src");
  }
  playingPath.value = "";
}

function onAudioError() {
  if (playingPath.value) {
    message.error("音频播放失败");
  }
  playingPath.value = "";
}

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

onUnmounted(stopAudio);

defineExpose({ reload: load });
</script>

<template>
  <div class="asset-view">
    <div class="asset-head">
      <div class="asset-heading">
        <div class="asset-title-row">
          <a-typography-title :level="4" class="asset-title">资产库</a-typography-title>
          <a-tag color="blue">漫剧</a-tag>
        </div>
        <span class="asset-sub">
          {{ workspaceName }} · {{ assets.length }} 项资产 ·
          共享 + {{ library?.scannedProjects ?? 0 }} 个项目
        </span>
      </div>
      <div class="asset-tools">
        <a-input
          v-model:value="keyword"
          class="asset-search"
          allow-clear
          placeholder="搜索资产名、分类或项目"
        >
          <template #prefix>
            <SearchOutlined class="asset-search-icon" />
          </template>
        </a-input>
        <a-select
          v-model:value="source"
          class="asset-source"
          :options="sourceOptions"
        />
        <a-button :loading="loading" @click="load">刷新</a-button>
      </div>
    </div>

    <div class="category-bar">
      <button
        v-for="tab in tabs"
        :key="tab.key"
        type="button"
        class="category-tab"
        :class="{ 'category-tab-active': category === tab.key }"
        @click="category = tab.key"
      >
        {{ tab.label }}
        <span class="category-count">{{ tab.count }}</span>
      </button>
    </div>

    <a-alert
      v-if="library && !library.hasShared && assets.length"
      type="info"
      show-icon
      class="asset-alert"
      message="还没有共享资产目录，当前只显示各项目内的资产"
    >
      <template #action>
        <a-button size="small" :loading="initializing" @click="initializeDirs">
          初始化
        </a-button>
      </template>
    </a-alert>

    <a-spin :spinning="loading">
      <a-alert v-if="error" type="error" :message="error" show-icon />

      <a-empty v-else-if="library && !assets.length">
        <template #description>
          <div class="asset-hint">
            <p>还没有扫描到资产。按下面的结构放入素材，点「刷新」即可看到：</p>
            <pre>工作区/
├─ 资产/                # 共享资产，跨项目复用
│  ├─ 角色/  场景/  音乐/  人声/
└─ 项目名/              # 漫剧模板会自动建好
   └─ 角色/  场景/  音乐/  人声/</pre>
          </div>
        </template>
        <a-space>
          <a-button
            v-if="!library.hasShared"
            type="primary"
            :loading="initializing"
            @click="initializeDirs"
          >
            初始化共享资产目录
          </a-button>
          <a-button @click="openWorkspaceRoot">打开工作区</a-button>
        </a-space>
      </a-empty>

      <a-empty v-else-if="assets.length && !visible.length" description="没有匹配的资产">
        <a-button v-if="filtered" @click="resetFilters">清除筛选</a-button>
        <a-button v-else @click="category = 'all'">查看全部</a-button>
      </a-empty>

      <div v-else class="asset-grid">
        <a-card
          v-for="asset in visible"
          :key="asset.path"
          size="small"
          class="asset-card"
          :class="{ 'asset-card-playing': playingPath === asset.path }"
          :body-style="{ padding: '10px' }"
        >
          <div
            class="asset-cover"
            :style="{ background: metaOf(asset.category).tint }"
          >
            <a-image
              v-if="asset.coverPath"
              class="asset-cover-img"
              :src="convertFileSrc(asset.coverPath)"
              :alt="asset.name"
              :preview="{ mask: '查看大图' }"
            />
            <button
              v-else
              type="button"
              class="asset-cover-fallback"
              @click="asset.isAudio ? toggleAudio(asset) : openAsset(asset)"
            >
              <component
                :is="metaOf(asset.category).icon"
                class="cover-icon"
                :style="{ color: metaOf(asset.category).color }"
              />
              <span v-if="asset.isAudio" class="cover-action">
                <PauseCircleOutlined v-if="playingPath === asset.path" />
                <PlayCircleOutlined v-else />
                {{ playingPath === asset.path ? "停止" : "试听" }}
              </span>
              <span v-else class="cover-action">
                {{ asset.kind === "folder" ? "文件夹" : "文件" }}
              </span>
            </button>
          </div>

          <div class="asset-name" :title="asset.name">{{ asset.name }}</div>

          <div class="asset-line">
            <span
              class="asset-dot"
              :style="{ background: metaOf(asset.category).color }"
            />
            <span>{{ asset.category }}</span>
            <span class="asset-sep">·</span>
            <span
              class="asset-source-label"
              :title="asset.source === 'shared' ? '工作区共享资产' : asset.projectName ?? ''"
            >
              <AppstoreOutlined v-if="asset.source === 'shared'" />
              <FolderOpenOutlined v-else />
              {{ asset.source === "shared" ? "共享" : asset.projectName }}
            </span>
          </div>

          <div class="asset-meta">
            {{ asset.fileCount }} 个文件 · {{ formatSize(asset.sizeBytes) }}
          </div>
          <div class="asset-meta">{{ formatTime(asset.modifiedAt) }}</div>

          <div class="asset-actions">
            <a-button type="text" size="small" @click="openAsset(asset)">
              打开
            </a-button>
            <a-button type="text" size="small" @click="copyAssetPath(asset)">
              复制路径
            </a-button>
          </div>
        </a-card>
      </div>
    </a-spin>

    <audio
      ref="audioRef"
      preload="none"
      class="asset-audio"
      @ended="playingPath = ''"
      @error="onAudioError"
    />
  </div>
</template>

<style scoped>
.asset-view {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.asset-head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.asset-heading {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.asset-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.asset-title {
  margin-bottom: 0 !important;
}

.asset-sub {
  overflow: hidden;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-tools {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: 8px;
}

.asset-search {
  width: 240px;
}

.asset-search-icon {
  color: rgba(0, 0, 0, 0.35);
}

.asset-source {
  width: 150px;
}

.category-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 4px;
  background: #f5f5f5;
  border-radius: 8px;
  width: fit-content;
}

.category-tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
  background: transparent;
  border: 0;
  border-radius: 6px;
  cursor: pointer;
  transition:
    background 0.15s,
    color 0.15s;
}

.category-tab:hover {
  color: rgba(0, 0, 0, 0.88);
  background: rgba(0, 0, 0, 0.04);
}

.category-tab-active {
  color: #1677ff;
  background: #ffffff;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
}

.category-tab-active:hover {
  color: #1677ff;
  background: #ffffff;
}

.category-count {
  font-size: 11px;
  color: rgba(0, 0, 0, 0.4);
}

.category-tab-active .category-count {
  color: #1677ff;
}

.asset-alert {
  margin-bottom: 0;
}

.asset-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 12px;
}

.asset-card {
  min-width: 0;
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}

.asset-card:hover {
  border-color: #d6e4ff;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.06);
}

.asset-card-playing {
  border-color: #1677ff;
}

.asset-cover {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  aspect-ratio: 4 / 3;
  margin-bottom: 8px;
  overflow: hidden;
  border-radius: 6px;
}

.asset-cover :deep(.ant-image) {
  display: block;
  width: 100%;
  height: 100%;
}

.asset-cover :deep(.ant-image-img) {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.asset-cover-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.asset-cover-fallback {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 100%;
  height: 100%;
  color: rgba(0, 0, 0, 0.45);
  background: transparent;
  border: 0;
  cursor: pointer;
}

.cover-icon {
  font-size: 26px;
}

.cover-action {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: rgba(0, 0, 0, 0.45);
}

.asset-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.88);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-line {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 4px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.asset-dot {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.asset-sep {
  color: rgba(0, 0, 0, 0.25);
}

.asset-source-label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-meta {
  margin-top: 2px;
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-actions {
  display: flex;
  gap: 4px;
  margin-top: 6px;
  margin-left: -8px;
}

.asset-hint {
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
  text-align: left;
}

.asset-hint p {
  margin-bottom: 8px;
}

.asset-hint pre {
  padding: 8px 12px;
  font-size: 12px;
  line-height: 1.7;
  background: #fafafa;
  border-radius: 6px;
}

.asset-audio {
  display: none;
}
</style>
