<script setup lang="ts">
import { computed, onMounted, ref, type Component } from "vue";
import { Modal, message } from "ant-design-vue";
import {
  CustomerServiceOutlined,
  FileOutlined,
  FolderOpenOutlined,
  PictureOutlined,
  ReloadOutlined,
} from "@ant-design/icons-vue";
import dayjs from "dayjs";
import type { DownloadFileDto, DownloadInboxDto } from "../api/types";
import { listDownloadFiles } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";
import { useClipboardStore } from "../stores/clipboard";

const emit = defineEmits<{ "goto-assets": [] }>();

const clipboard = useClipboardStore();

const inbox = ref<DownloadInboxDto | null>(null);
const loading = ref(false);
const error = ref<string | null>(null);
const selected = ref<Set<string>>(new Set());

const files = computed(() => inbox.value?.files ?? []);
const selectedCount = computed(() => selected.value.size);
const allSelected = computed(
  () => files.value.length > 0 && selected.value.size === files.value.length,
);

const clipboardPreview = computed(() => {
  const names = clipboard.names;
  if (!names.length) {
    return "";
  }
  const head = names.slice(0, 2).join("、");
  return names.length > 2 ? `${head} 等 ${names.length} 个` : head;
});

onMounted(load);

async function load() {
  loading.value = true;
  error.value = null;
  try {
    const data = await listDownloadFiles();
    inbox.value = data;
    // 刷新后丢掉已经不存在的勾选项。
    const existing = new Set(data.files.map((file) => file.path));
    selected.value = new Set(
      [...selected.value].filter((path) => existing.has(path)),
    );
  } catch (cause) {
    inbox.value = null;
    error.value = toErrorMessage(cause);
  } finally {
    loading.value = false;
  }
}

function toggle(file: DownloadFileDto) {
  const next = new Set(selected.value);
  if (next.has(file.path)) {
    next.delete(file.path);
  } else {
    next.add(file.path);
  }
  selected.value = next;
}

function toggleAll() {
  selected.value = allSelected.value
    ? new Set()
    : new Set(files.value.map((file) => file.path));
}

function pushToClipboard(mode: "copy" | "cut") {
  const picked = files.value.filter((file) => selected.value.has(file.path));
  if (!picked.length) {
    return;
  }

  const apply = () => {
    clipboard.put(
      mode,
      picked.map((file) => file.path),
      picked.map((file) => file.name),
    );
    message.success(
      `已${mode === "cut" ? "剪切" : "复制"} ${picked.length} 个文件，切到资产库粘贴`,
    );
  };

  if (mode === "cut") {
    Modal.confirm({
      title: "剪切到资产库？",
      content:
        "剪切会在资产库粘贴成功后删除下载目录里的原文件。只有粘贴成功才会删源，失败时源文件保留。",
      okText: "剪切",
      cancelText: "取消",
      onOk: apply,
    });
    return;
  }

  apply();
}

function iconOf(file: DownloadFileDto): Component {
  if (file.isImage) {
    return PictureOutlined;
  }
  if (file.isAudio) {
    return CustomerServiceOutlined;
  }
  return FileOutlined;
}

function colorOf(file: DownloadFileDto) {
  if (file.isImage) {
    return "#389e0d";
  }
  if (file.isAudio) {
    return "#531dab";
  }
  return "rgba(0, 0, 0, 0.45)";
}

function typeLabel(file: DownloadFileDto) {
  if (file.isImage) {
    return "图片";
  }
  if (file.isAudio) {
    return "音频";
  }
  return file.ext ? file.ext.toUpperCase() : "文件";
}

async function openDownloadDir() {
  if (!inbox.value?.dir) {
    return;
  }
  try {
    await openDirectory(inbox.value.dir);
  } catch (cause) {
    message.error(`打开下载目录失败：${toErrorMessage(cause)}`);
  }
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

defineExpose({ reload: load });
</script>

<template>
  <div class="inbox-view">
    <div class="inbox-head">
      <div class="inbox-heading">
        <div class="inbox-title-row">
          <a-typography-title :level="4" class="inbox-title">下载收件箱</a-typography-title>
          <a-tag color="blue">待整理</a-tag>
        </div>
        <span class="inbox-sub" :title="inbox?.dir ?? ''">
          {{ inbox?.dir || "下载目录" }} · {{ files.length }} 个文件
        </span>
      </div>
      <div class="inbox-tools">
        <a-button :loading="loading" @click="load">
          <template #icon><ReloadOutlined /></template>
          刷新
        </a-button>
        <a-button :disabled="!inbox?.dir" @click="openDownloadDir">
          <template #icon><FolderOpenOutlined /></template>
          打开下载目录
        </a-button>
      </div>
    </div>

    <a-alert v-if="clipboard.active" type="info" show-icon class="inbox-clipboard">
      <template #message>
        剪贴板：{{ clipboard.label }} {{ clipboard.count }} 个文件（{{ clipboardPreview }}）
      </template>
      <template #action>
        <a-space :size="8">
          <a-button size="small" type="primary" @click="emit('goto-assets')">
            去资产库粘贴
          </a-button>
          <a-button size="small" @click="clipboard.clear()">清空</a-button>
        </a-space>
      </template>
    </a-alert>

    <a-spin :spinning="loading">
      <a-alert v-if="error" type="error" :message="error" show-icon />

      <a-empty v-else-if="inbox && !files.length" description="下载目录里还没有文件">
        <a-button @click="openDownloadDir">打开下载目录</a-button>
      </a-empty>

      <template v-else-if="files.length">
        <div class="inbox-bar">
          <a-checkbox
            :checked="allSelected"
            :indeterminate="selectedCount > 0 && !allSelected"
            @change="toggleAll"
          >
            全选
          </a-checkbox>
          <span class="inbox-count">
            已选 {{ selectedCount }} / {{ files.length }}
          </span>
          <div class="inbox-actions">
            <a-button
              size="small"
              :disabled="!selectedCount"
              @click="pushToClipboard('copy')"
            >
              复制
            </a-button>
            <a-button
              size="small"
              :disabled="!selectedCount"
              @click="pushToClipboard('cut')"
            >
              剪切
            </a-button>
          </div>
        </div>

        <div class="inbox-list">
          <div
            v-for="file in files"
            :key="file.path"
            class="inbox-row"
            :class="{ 'inbox-row-active': selected.has(file.path) }"
            @click="toggle(file)"
          >
            <a-checkbox
              :checked="selected.has(file.path)"
              @click.stop
              @change="toggle(file)"
            />
            <component
              :is="iconOf(file)"
              class="inbox-icon"
              :style="{ color: colorOf(file) }"
            />
            <div class="inbox-file">
              <div class="inbox-name" :title="file.name">{{ file.name }}</div>
              <div class="inbox-meta">
                {{ typeLabel(file) }} · {{ formatSize(file.sizeBytes) }} ·
                {{ formatTime(file.modifiedAt) }}
              </div>
            </div>
          </div>
        </div>
      </template>
    </a-spin>
  </div>
</template>

<style scoped>
.inbox-view {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.inbox-head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.inbox-heading {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.inbox-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.inbox-title {
  margin-bottom: 0 !important;
}

.inbox-sub {
  overflow: hidden;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.inbox-tools {
  display: flex;
  flex: none;
  gap: 8px;
}

.inbox-clipboard {
  margin-bottom: 0;
}

.inbox-bar {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 12px;
  background: #fafafa;
  border: 1px solid #f0f0f0;
  border-bottom: 0;
  border-radius: 10px 10px 0 0;
}

.inbox-count {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.inbox-actions {
  display: flex;
  gap: 8px;
  margin-left: auto;
}

.inbox-list {
  overflow: hidden;
  background: #ffffff;
  border: 1px solid #f0f0f0;
  border-radius: 0 0 10px 10px;
}

.inbox-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 14px;
  cursor: pointer;
  transition: background 0.15s;
}

.inbox-row + .inbox-row {
  border-top: 1px solid #f5f5f5;
}

.inbox-row:hover {
  background: #fafafa;
}

.inbox-row-active {
  background: #e6f4ff;
}

.inbox-row-active:hover {
  background: #d6e9ff;
}

.inbox-icon {
  flex: none;
  font-size: 18px;
}

.inbox-file {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.inbox-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 500;
  color: rgba(0, 0, 0, 0.85);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.inbox-meta {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}
</style>
