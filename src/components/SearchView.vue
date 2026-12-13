<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { message } from "ant-design-vue";
import {
  CopyOutlined,
  FileTextOutlined,
  FolderOpenOutlined,
  SearchOutlined,
  SyncOutlined,
} from "@ant-design/icons-vue";
import dayjs from "dayjs";
import type { SearchHitDto, SearchResultDto } from "../api/types";
import { searchLibrary, syncSearchIndex } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";

const props = defineProps<{ libraryRoot: string }>();

const keyword = ref("");
const result = ref<SearchResultDto | null>(null);
const searching = ref(false);
const syncing = ref(false);
const error = ref<string | null>(null);
const indexedFiles = ref(0);
const indexedAt = ref(0);
const inputRef = ref<{ focus: () => void } | null>(null);

let debounceTimer: number | undefined;

const hasQuery = computed(() => keyword.value.trim() !== "");

const matchedLabel: Record<string, string> = {
  name: "文件名",
  content: "正文",
  both: "文件名 + 正文",
};

watch(keyword, () => {
  window.clearTimeout(debounceTimer);
  debounceTimer = window.setTimeout(() => {
    void run();
  }, 260);
});

onMounted(async () => {
  inputRef.value?.focus();
  await rebuildIndex();
});

onUnmounted(() => {
  window.clearTimeout(debounceTimer);
});

async function rebuildIndex() {
  if (syncing.value) {
    return;
  }

  syncing.value = true;
  error.value = null;
  try {
    const status = await syncSearchIndex();
    indexedFiles.value = status.indexedFiles;
    indexedAt.value = status.indexedAt;
    if (hasQuery.value) {
      await run();
    }
  } catch (cause) {
    error.value = toErrorMessage(cause);
  } finally {
    syncing.value = false;
  }
}

async function run() {
  const query = keyword.value.trim();
  if (!query) {
    result.value = null;
    return;
  }

  searching.value = true;
  error.value = null;
  try {
    const data = await searchLibrary(query);
    result.value = data;
    indexedFiles.value = data.indexedFiles;
    indexedAt.value = data.indexedAt;
  } catch (cause) {
    result.value = null;
    error.value = toErrorMessage(cause);
  } finally {
    searching.value = false;
  }
}

async function openHit(hit: SearchHitDto) {
  try {
    await openDirectory(parentOf(hit.path));
  } catch (cause) {
    message.error(`打开目录失败：${toErrorMessage(cause)}`);
  }
}

async function copyPath(hit: SearchHitDto) {
  try {
    await navigator.clipboard.writeText(hit.path);
    message.success("已复制文件路径");
  } catch (cause) {
    message.error(`复制失败：${toErrorMessage(cause)}`);
  }
}

function parentOf(path: string) {
  const index = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return index > 0 ? path.slice(0, index) : path;
}

function escapeHtml(value: string) {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

/// 片段来自文件正文，必须先转义再插入高亮标记。
function highlight(text: string, query: string) {
  const escaped = escapeHtml(text);
  const needle = escapeHtml(query.trim()).toLowerCase();
  if (!needle) {
    return escaped;
  }

  const haystack = escaped.toLowerCase();
  let out = "";
  let cursor = 0;
  while (true) {
    const found = haystack.indexOf(needle, cursor);
    if (found < 0) {
      out += escaped.slice(cursor);
      break;
    }
    out += `${escaped.slice(cursor, found)}<mark>${escaped.slice(found, found + needle.length)}</mark>`;
    cursor = found + needle.length;
  }
  return out;
}

function formatTime(value: number) {
  return value ? dayjs(value).format("YYYY-MM-DD HH:mm") : "—";
}

defineExpose({ reloadIndex: rebuildIndex });
</script>

<template>
  <div class="search-view">
    <div class="search-head">
      <div class="search-heading">
        <a-typography-title :level="4" class="search-title">全局搜索</a-typography-title>
        <span class="search-sub">
          搜索整个库的文稿正文与所有文件名 · 库：{{ props.libraryRoot || "—" }}
        </span>
      </div>
      <div class="search-status">
        <span>已索引 {{ indexedFiles }} 个文件</span>
        <span class="search-sep">·</span>
        <span>{{ indexedAt ? `更新于 ${formatTime(indexedAt)}` : "尚未建立索引" }}</span>
        <a-button size="small" :loading="syncing" @click="rebuildIndex">
          <template #icon><SyncOutlined /></template>
          重建索引
        </a-button>
      </div>
    </div>

    <a-input
      ref="inputRef"
      v-model:value="keyword"
      class="search-input"
      size="large"
      allow-clear
      placeholder="搜索角色、场景、台词、文件名…（支持中文子串）"
    >
      <template #prefix>
        <SearchOutlined class="search-input-icon" />
      </template>
    </a-input>

    <a-spin :spinning="searching || syncing">
      <a-alert v-if="error" type="error" :message="error" show-icon />

      <template v-else-if="result && result.total > 0">
        <div class="result-head">
          找到 {{ result.total }} 个结果
          <span v-if="result.total > result.hits.length" class="result-more">
            · 仅显示前 {{ result.hits.length }} 个，请补充关键词
          </span>
        </div>
        <div class="result-list">
          <article
            v-for="hit in result.hits"
            :key="hit.path"
            class="result-item"
            @click="openHit(hit)"
          >
            <div class="result-main">
              <div class="result-title">
                <FileTextOutlined class="result-icon" />
                <span class="result-name">{{ hit.fileName }}</span>
                <a-tag :color="hit.matchedIn === 'content' ? 'green' : 'blue'">
                  {{ matchedLabel[hit.matchedIn] ?? hit.matchedIn }}
                </a-tag>
                <a-tag v-if="hit.category">{{ hit.category }}</a-tag>
              </div>
              <div class="result-path" :title="hit.path">
                {{ hit.relPath }} · {{ formatTime(hit.modifiedAt) }}
              </div>
              <div
                v-if="hit.snippet"
                class="result-snippet"
                v-html="highlight(hit.snippet, result.query)"
              />
            </div>
            <div class="result-actions" @click.stop>
              <a-tooltip title="打开所在目录">
                <a-button type="text" size="small" @click="openHit(hit)">
                  <template #icon><FolderOpenOutlined /></template>
                </a-button>
              </a-tooltip>
              <a-tooltip title="复制文件路径">
                <a-button type="text" size="small" @click="copyPath(hit)">
                  <template #icon><CopyOutlined /></template>
                </a-button>
              </a-tooltip>
            </div>
          </article>
        </div>
      </template>

      <a-empty v-else-if="hasQuery && result" description="没有匹配的内容" />
      <a-empty v-else-if="hasQuery" description="输入关键词开始搜索" />
      <a-empty v-else description="输入关键词，搜索整个库的文稿正文与文件名">
        <template #description>
          <div class="search-empty">
            <p>索引覆盖整个库：Markdown 正文、文本文件内容与所有文件名。</p>
            <p>修改文件后点「重建索引」即可搜到最新内容。</p>
          </div>
        </template>
      </a-empty>
    </a-spin>
  </div>
</template>

<style scoped>
.search-view {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.search-head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.search-heading {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.search-title {
  margin-bottom: 0 !important;
}

.search-sub {
  overflow: hidden;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.search-sep {
  color: rgba(0, 0, 0, 0.25);
}

.search-input-icon {
  color: rgba(0, 0, 0, 0.35);
}

.result-head {
  margin-bottom: 8px;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.65);
}

.result-more {
  color: rgba(0, 0, 0, 0.4);
}

.result-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.result-item {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 14px;
  background: #ffffff;
  border: 1px solid #ebebeb;
  border-radius: 10px;
  cursor: pointer;
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}

.result-item:hover {
  border-color: #d6e4ff;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.05);
}

.result-main {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.result-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.result-icon {
  color: rgba(0, 0, 0, 0.35);
}

.result-name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.88);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-path {
  overflow: hidden;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.4);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-snippet {
  font-size: 12px;
  line-height: 1.7;
  color: rgba(0, 0, 0, 0.6);
  word-break: break-word;
}

.result-snippet :deep(mark) {
  padding: 0 2px;
  color: #d4380d;
  background: #fff2e8;
  border-radius: 3px;
}

.result-actions {
  display: flex;
  flex: none;
  gap: 2px;
  opacity: 0;
  transition: opacity 0.15s;
}

.result-item:hover .result-actions {
  opacity: 1;
}

.search-empty {
  font-size: 13px;
  line-height: 1.8;
  color: rgba(0, 0, 0, 0.5);
  text-align: left;
}
</style>
