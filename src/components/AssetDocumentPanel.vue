<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { message } from "ant-design-vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  CopyOutlined,
  FolderOpenOutlined,
  PictureOutlined,
  ReloadOutlined,
} from "@ant-design/icons-vue";
import MarkdownIt from "markdown-it";
import dayjs from "dayjs";
import type { AssetDocumentDto, AssetDto } from "../api/types";
import { importAssetImages, readAssetDocument } from "../api/commands";
import { openDirectory } from "../api/system";
import { toErrorMessage } from "../api/errors";

const props = defineProps<{
  open: boolean;
  workspaceName: string;
  asset: AssetDto | null;
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
  changed: [];
}>();

const loading = ref(false);
const importing = ref(false);
const error = ref<string | null>(null);
const document = ref<AssetDocumentDto | null>(null);

const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

const markdown = new MarkdownIt({
  html: false,
  linkify: false,
  breaks: true,
});

// 禁止点击链接把整个应用导航走，只保留文字。
markdown.renderer.rules.link_open = () => "";
markdown.renderer.rules.link_close = () => "";

markdown.renderer.rules.image = (tokens, index, options, env, self) => {
  const token = tokens[index];
  const raw = token.attrGet("src");
  const source = typeof raw === "string" ? raw : "";
  const resolved = resolveAssetUrl(source);
  if (resolved) {
    token.attrSet("src", resolved);
  }
  token.attrSet("alt", self.renderInlineAsText(token.children ?? [], options, env));
  return self.renderToken(tokens, index, options);
};

const html = computed(() =>
  document.value ? markdown.render(document.value.content) : "",
);

const imageDirHint = computed(() =>
  document.value ? `${document.value.baseDir}\\image` : "",
);

watch(
  () => [props.open, props.asset?.path] as const,
  ([isOpen]) => {
    if (isOpen && props.asset) {
      void load();
    }
  },
  { immediate: true },
);

function resolveAssetUrl(raw: string) {
  const source = raw.trim();
  if (!source) {
    return "";
  }
  const lower = source.toLowerCase();
  if (
    lower.startsWith("http://") ||
    lower.startsWith("https://") ||
    lower.startsWith("data:")
  ) {
    return source;
  }
  if (!document.value) {
    return "";
  }

  // markdown-it 会把链接里的中文做一次 percent 编码，拼本地路径前要先解回来，
  // 否则 convertFileSrc 会二次编码导致图片 404。
  let relative = source;
  try {
    relative = decodeURI(source);
  } catch {
    relative = source;
  }

  return convertFileSrc(joinPath(document.value.baseDir, relative));
}

function joinPath(base: string, relative: string) {
  const normalized = relative.replace(/\\/g, "/").replace(/^\.\//, "");
  const separator = base.includes("\\") ? "\\" : "/";
  return `${base}${separator}${normalized.replace(/\//g, separator)}`;
}

async function load() {
  const asset = props.asset;
  if (!asset) {
    return;
  }

  loading.value = true;
  error.value = null;
  try {
    document.value = await readAssetDocument(props.workspaceName, asset.path);
  } catch (cause) {
    document.value = null;
    error.value = toErrorMessage(cause);
  } finally {
    loading.value = false;
  }
}

async function importImages() {
  if (!document.value || importing.value) {
    return;
  }

  let selected: string | string[] | null = null;
  try {
    selected = await openFileDialog({
      multiple: true,
      title: "选择要导入的图片",
      filters: [{ name: "图片", extensions: IMAGE_EXTENSIONS }],
    });
  } catch {
    message.error("打开文件选择器失败");
    return;
  }
  if (!selected) {
    return;
  }

  const sources = Array.isArray(selected) ? selected : [selected];
  if (!sources.length) {
    return;
  }

  importing.value = true;
  try {
    const result = await importAssetImages(
      props.workspaceName,
      document.value.path,
      sources,
    );
    if (result.markdown) {
      await navigator.clipboard.writeText(result.markdown).catch(() => undefined);
    }
    message.success(
      `已导入 ${result.copied.length} 张图片（引用已复制，粘贴到文稿即可）`,
    );
    emit("changed");
  } catch (cause) {
    message.error(`导入图片失败：${toErrorMessage(cause)}`);
  } finally {
    importing.value = false;
  }
}

async function openSourceFolder() {
  if (!document.value) {
    return;
  }
  try {
    await openDirectory(document.value.baseDir);
  } catch (cause) {
    message.error(`打开目录失败：${toErrorMessage(cause)}`);
  }
}

async function copyImageDir() {
  if (!document.value) {
    return;
  }
  try {
    await navigator.clipboard.writeText(imageDirHint.value);
    message.success("已复制图片目录路径");
  } catch (cause) {
    message.error(`复制失败：${toErrorMessage(cause)}`);
  }
}

function formatTime(value: number) {
  return value ? dayjs(value).format("YYYY-MM-DD HH:mm") : "—";
}
</script>

<template>
  <a-drawer
    :open="props.open"
    :width="760"
    placement="right"
    :body-style="{ padding: '0' }"
    :title="asset?.name ?? '文稿'"
    @close="emit('update:open', false)"
  >
    <div class="doc-view">
      <div class="doc-toolbar">
        <div class="doc-meta">
          <a-tag color="blue">{{ asset?.category }}</a-tag>
          <span>{{ asset?.source === "shared" ? "共享资产" : asset?.projectName }}</span>
          <span class="doc-sep">·</span>
          <span>{{ asset?.imageCount ?? 0 }} 张图片</span>
          <span class="doc-sep">·</span>
          <span>{{ formatTime(asset?.modifiedAt ?? 0) }}</span>
        </div>
        <a-space :size="8">
          <a-button size="small" :loading="importing" @click="importImages">
            <template #icon><PictureOutlined /></template>
            导入图片
          </a-button>
          <a-button size="small" @click="openSourceFolder">
            <template #icon><FolderOpenOutlined /></template>
            打开目录
          </a-button>
          <a-button size="small" @click="copyImageDir">
            <template #icon><CopyOutlined /></template>
            图片目录
          </a-button>
          <a-button size="small" :loading="loading" @click="load">
            <template #icon><ReloadOutlined /></template>
          </a-button>
        </a-space>
      </div>

      <a-spin :spinning="loading">
        <div class="doc-body">
          <a-alert v-if="error" type="error" :message="error" show-icon />
          <template v-else-if="document">
            <div v-if="!document.content.trim()" class="doc-empty">
              这篇文稿还是空的。写入 Markdown 后点刷新即可在这里渲染。
            </div>
            <div v-else class="doc-content" v-html="html" />
            <div class="doc-hint">
              图片统一放在 <code>image/</code> 目录，按
              <code>{{ document.name }}-01.png</code> 命名；文稿内用
              <code>![](image/{{ document.name }}-01.png)</code> 引用。
            </div>
          </template>
        </div>
      </a-spin>
    </div>
  </a-drawer>
</template>

<style scoped>
.doc-view {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.doc-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 20px;
  background: #fafafa;
  border-bottom: 1px solid #f0f0f0;
}

.doc-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.doc-sep {
  color: rgba(0, 0, 0, 0.25);
}

.doc-body {
  padding: 20px 24px 32px;
}

.doc-empty {
  padding: 40px 0;
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
  text-align: center;
}

.doc-content {
  font-size: 14px;
  line-height: 1.85;
  color: rgba(0, 0, 0, 0.85);
  word-break: break-word;
}

.doc-content :deep(h1),
.doc-content :deep(h2),
.doc-content :deep(h3) {
  margin: 22px 0 10px;
  font-weight: 600;
  line-height: 1.4;
  color: rgba(0, 0, 0, 0.88);
}

.doc-content :deep(h1) {
  margin-top: 0;
  font-size: 22px;
}

.doc-content :deep(h2) {
  font-size: 18px;
}

.doc-content :deep(h3) {
  font-size: 16px;
}

.doc-content :deep(p) {
  margin: 8px 0;
}

.doc-content :deep(ul),
.doc-content :deep(ol) {
  margin: 8px 0;
  padding-left: 22px;
}

.doc-content :deep(li) {
  margin: 3px 0;
}

.doc-content :deep(img) {
  max-width: 100%;
  margin: 8px 0;
  border-radius: 8px;
  border: 1px solid #f0f0f0;
}

.doc-content :deep(blockquote) {
  margin: 10px 0;
  padding: 6px 14px;
  color: rgba(0, 0, 0, 0.65);
  background: #fafafa;
  border-left: 3px solid #d6e4ff;
}

.doc-content :deep(code) {
  padding: 1px 5px;
  font-size: 12px;
  background: #f5f5f5;
  border-radius: 4px;
}

.doc-content :deep(pre) {
  padding: 12px 14px;
  overflow: auto;
  background: #fafafa;
  border-radius: 8px;
}

.doc-content :deep(pre code) {
  padding: 0;
  background: transparent;
}

.doc-content :deep(table) {
  width: 100%;
  margin: 10px 0;
  border-collapse: collapse;
  font-size: 13px;
}

.doc-content :deep(th),
.doc-content :deep(td) {
  padding: 6px 10px;
  border: 1px solid #f0f0f0;
}

.doc-hint {
  margin-top: 24px;
  padding-top: 12px;
  font-size: 12px;
  line-height: 1.8;
  color: rgba(0, 0, 0, 0.4);
  border-top: 1px dashed #f0f0f0;
}

.doc-hint code {
  padding: 1px 4px;
  background: #f5f5f5;
  border-radius: 4px;
}
</style>
