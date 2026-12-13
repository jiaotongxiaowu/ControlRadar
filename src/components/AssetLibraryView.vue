<script setup lang="ts">
import { computed, onUnmounted, ref, watch, type Component } from "vue";
import { message } from "ant-design-vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AppstoreOutlined,
  CustomerServiceOutlined,
  FileTextOutlined,
  FolderOpenOutlined,
  PictureOutlined,
  SearchOutlined,
  SoundOutlined,
  UserOutlined,
} from "@ant-design/icons-vue";
import dayjs from "dayjs";
import type { AssetCategory, AssetDto, AssetKind, AssetLibraryDto } from "../api/types";
import { initAssetDirs, listAssets, pasteFiles } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";
import { useClipboardStore } from "../stores/clipboard";
import AssetDocumentPanel from "./AssetDocumentPanel.vue";
import AudioPlaylist from "./AudioPlaylist.vue";

const props = defineProps<{
  workspaceName: string;
  workspacePath: string;
  allProjectNames: string[];
}>();

const CATEGORY_ORDER: AssetCategory[] = ["角色", "场景", "音乐", "人声"];

const categoryMeta: Record<
  AssetCategory,
  { color: string; icon: Component }
> = {
  角色: { color: "#d46b08", icon: UserOutlined },
  场景: { color: "#389e0d", icon: PictureOutlined },
  音乐: { color: "#531dab", icon: CustomerServiceOutlined },
  人声: { color: "#096dd9", icon: SoundOutlined },
};

const KIND_ORDER: Record<AssetKind, number> = {
  document: 0,
  folder: 1,
  file: 2,
};

const library = ref<AssetLibraryDto | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const initializing = ref(false);

const keyword = ref("");
const category = ref<AssetCategory | "all">("all");
const source = ref("all");

const docOpen = ref(false);
const activeAsset = ref<AssetDto | null>(null);

const clipboard = useClipboardStore();
const playlistRef = ref<InstanceType<typeof AudioPlaylist> | null>(null);
const pasteOpen = ref(false);
const pasting = ref(false);
const pasteCategory = ref<AssetCategory>("角色");
const pasteIntoImage = ref(false);
const pasteTarget = ref("shared");

const assets = computed(() => library.value?.assets ?? []);

const documentCount = computed(
  () => assets.value.filter((asset) => asset.kind === "document").length,
);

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
    [asset.name, asset.excerpt, asset.category, asset.dirName, asset.projectName ?? ""]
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

const visible = computed(() => {
  const list =
    category.value === "all"
      ? searched.value
      : searched.value.filter((asset) => asset.category === category.value);

  return [...list].sort((left, right) => {
    const byKind = KIND_ORDER[left.kind] - KIND_ORDER[right.kind];
    return byKind !== 0 ? byKind : left.name.localeCompare(right.name, "zh-CN");
  });
});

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
  playlistRef.value?.stop();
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

function onCardClick(asset: AssetDto) {
  if (asset.kind === "document") {
    activeAsset.value = asset;
    docOpen.value = true;
    return;
  }
  void openAssetFolder(asset);
}

async function openAssetFolder(asset: AssetDto) {
  try {
    await openDirectory(folderOf(asset));
  } catch (cause) {
    message.error(`打开目录失败：${toErrorMessage(cause)}`);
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

const audioAssets = computed(() => visible.value.filter((asset) => asset.isAudio));
const visualAssets = computed(() =>
  visible.value.filter((asset) => !asset.isAudio),
);

function openPaste() {
  if (!clipboard.active) {
    return;
  }
  if (category.value !== "all") {
    pasteCategory.value = category.value;
  }
  pasteOpen.value = true;
}

async function submitPaste() {
  if (!clipboard.active || pasting.value) {
    return;
  }

  const base =
    pasteTarget.value === "shared"
      ? `${props.workspacePath}\\资产`
      : `${props.workspacePath}\\${pasteTarget.value}`;
  const target = `${base}\\${pasteCategory.value}${
    pasteIntoImage.value ? "\\image" : ""
  }`;

  pasting.value = true;
  try {
    const result = await pasteFiles(
      props.workspaceName,
      target,
      clipboard.paths,
      clipboard.mode ?? "copy",
    );
    const verb = result.removed.length ? "剪切" : "复制";
    message.success(
      `已${verb} ${result.copied.length} 个文件到「${pasteCategory.value}」`,
    );
    clipboard.clear();
    pasteOpen.value = false;
    await load();
  } catch (cause) {
    message.error(`粘贴失败：${toErrorMessage(cause)}`);
  } finally {
    pasting.value = false;
  }
}

function onDocumentChanged() {
  void load();
}

function sourceLabel(asset: AssetDto) {
  return asset.source === "shared" ? "共享" : asset.projectName ?? "";
}

function cardIcon(asset: AssetDto) {
  return asset.kind === "document"
    ? FileTextOutlined
    : metaOf(asset.category).icon;
}

function cardHint(asset: AssetDto) {
  if (asset.kind === "document") {
    return asset.imageCount ? `${asset.imageCount} 张图片` : "Markdown 文稿";
  }
  if (asset.kind === "folder") {
    return `${asset.fileCount} 个文件`;
  }
  return "打开所在目录";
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

onUnmounted(() => playlistRef.value?.stop());

defineExpose({ reload: load });
</script>

<template>
  <div class="asset-view">
    <div class="asset-head">
      <div class="asset-heading">
        <div class="asset-title-row">
          <a-typography-title :level="4" class="asset-title">资产库</a-typography-title>
          <a-tag color="blue">文稿</a-tag>
        </div>
        <span class="asset-sub">
          {{ workspaceName }} · {{ assets.length }} 项资产（{{ documentCount }} 篇文稿） ·
          共享 + {{ library?.scannedProjects ?? 0 }} 个项目
        </span>
      </div>
      <div class="asset-tools">
        <a-input
          v-model:value="keyword"
          class="asset-search"
          allow-clear
          placeholder="筛选资产名、正文或项目"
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
        <a-button v-if="clipboard.active" type="primary" @click="openPaste">
          粘贴 {{ clipboard.count }} 个（{{ clipboard.label }}）
        </a-button>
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
            <p>
              还没有扫描到资产。每篇 Markdown 文稿就是一张卡片，图片统一放在分类下的
              image 目录：
            </p>
            <pre>工作区/
├─ 资产/
│  ├─ 角色/
│  │  ├─ 人物.md          # 一篇文稿 = 一张卡片
│  │  └─ image/
│  │     ├─ 人物-01.png   # 导入时按文稿名自动重命名
│  │     └─ 人物-02.png
│  ├─ 场景/  音乐/  人声/
└─ 项目名/                 # 漫剧模板会自动建好同样结构</pre>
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

      <template v-else>
        <div v-if="audioAssets.length" class="audio-section">
          <div class="audio-head">
            <span class="audio-title">试听</span>
            <span class="audio-sub">
              {{ audioAssets.length }} 首 · 点任意一行播放，播完自动下一首
            </span>
          </div>
          <AudioPlaylist ref="playlistRef" :assets="audioAssets" />
        </div>

        <div v-if="visualAssets.length" class="asset-gallery">
        <article
          v-for="asset in visualAssets"
          :key="asset.path"
          class="asset-card"
          :class="{ 'asset-card-document': asset.kind === 'document' }"
          @click="onCardClick(asset)"
        >
          <div class="asset-cover">
            <img
              v-if="asset.coverPath"
              class="asset-cover-img"
              :src="convertFileSrc(asset.coverPath)"
              :alt="asset.name"
              loading="lazy"
            />
            <div v-else class="asset-cover-empty">
              <component
                :is="cardIcon(asset)"
                class="asset-cover-icon"
                :style="{ color: metaOf(asset.category).color }"
              />
            </div>
            <span v-if="asset.kind === 'document'" class="asset-doc-badge">MD</span>
          </div>

          <div class="asset-body">
            <div class="asset-name" :title="asset.name">{{ asset.name }}</div>
            <div v-if="asset.excerpt" class="asset-excerpt" :title="asset.excerpt">
              {{ asset.excerpt }}
            </div>
            <div class="asset-line">
              <span
                class="asset-dot"
                :style="{ background: metaOf(asset.category).color }"
              />
              <span>{{ asset.category }}</span>
              <span class="asset-sep">·</span>
              <span class="asset-source-label" :title="sourceLabel(asset)">
                <AppstoreOutlined v-if="asset.source === 'shared'" />
                <FolderOpenOutlined v-else />
                {{ sourceLabel(asset) }}
              </span>
              <span class="asset-sep">·</span>
              <span>{{ cardHint(asset) }}</span>
            </div>
            <div class="asset-meta">
              {{ formatTime(asset.modifiedAt) }} ·
              {{ formatSize(asset.sizeBytes) }}
            </div>
          </div>

          <div class="asset-actions" @click.stop>
            <a-tooltip title="打开所在目录">
              <a-button type="text" size="small" @click="openAssetFolder(asset)">
                <template #icon><FolderOpenOutlined /></template>
              </a-button>
            </a-tooltip>
            <a-tooltip title="复制路径">
              <a-button type="text" size="small" @click="copyAssetPath(asset)">
                复制路径
              </a-button>
            </a-tooltip>
          </div>
        </article>
        </div>
      </template>
    </a-spin>

    <AssetDocumentPanel
      v-model:open="docOpen"
      :workspace-name="workspaceName"
      :asset="activeAsset"
      @changed="onDocumentChanged"
    />

    <a-modal
      v-model:open="pasteOpen"
      title="粘贴到资产库"
      ok-text="粘贴"
      cancel-text="取消"
      :confirm-loading="pasting"
      @ok="submitPaste"
    >
      <a-form layout="vertical">
        <a-form-item label="目标来源">
          <a-select v-model:value="pasteTarget">
            <a-select-option value="shared">共享资产</a-select-option>
            <a-select-option
              v-for="name in allProjectNames"
              :key="name"
              :value="name"
            >
              {{ name }}
            </a-select-option>
          </a-select>
        </a-form-item>
        <a-form-item label="分类">
          <a-radio-group v-model:value="pasteCategory">
            <a-radio v-for="name in CATEGORY_ORDER" :key="name" :value="name">
              {{ name }}
            </a-radio>
          </a-radio-group>
        </a-form-item>
        <a-form-item>
          <a-checkbox v-model:checked="pasteIntoImage">
            放到 image/ 目录（作为文稿配图，不单独成卡片）
          </a-checkbox>
        </a-form-item>
        <a-typography-text type="secondary">
          来自下载收件箱：{{ clipboard.label }} {{ clipboard.count }} 个文件。复制会保留下载目录原文件；剪切会在粘贴成功后删除源文件。
        </a-typography-text>
      </a-form>
    </a-modal>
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

.audio-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.audio-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.audio-title {
  font-size: 13px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.75);
}

.audio-sub {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.4);
}

.asset-gallery {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(228px, 1fr));
  gap: 16px;
}

.asset-card {
  position: relative;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: #ffffff;
  border: 1px solid #ebebeb;
  border-radius: 10px;
  cursor: pointer;
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}

.asset-card:hover {
  border-color: #d6e4ff;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.07);
}

.asset-cover {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  aspect-ratio: 16 / 10;
  overflow: hidden;
  background: #f5f5f5;
  border-bottom: 1px solid #f5f5f5;
}

.asset-cover-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.asset-cover-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  background: #f7f7f7;
}

.asset-cover-icon {
  font-size: 34px;
  opacity: 0.55;
}

.asset-doc-badge {
  position: absolute;
  top: 8px;
  left: 8px;
  padding: 1px 6px;
  font-size: 10px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.55);
  background: rgba(255, 255, 255, 0.9);
  border-radius: 4px;
}

.asset-body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  padding: 10px 12px 6px;
}

.asset-name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.88);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-excerpt {
  display: -webkit-box;
  overflow: hidden;
  font-size: 12px;
  line-height: 1.6;
  color: rgba(0, 0, 0, 0.45);
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.asset-line {
  display: flex;
  align-items: center;
  gap: 5px;
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  white-space: nowrap;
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
  gap: 3px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.asset-meta {
  font-size: 11px;
  color: rgba(0, 0, 0, 0.35);
}

.asset-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
  padding: 0 8px 8px;
  opacity: 0;
  transition: opacity 0.15s;
}

.asset-card:hover .asset-actions {
  opacity: 1;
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
</style>
