<script setup lang="ts">
import { computed, ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { message } from "ant-design-vue";
import { useLibraryStore } from "../stores/library";

const props = defineProps<{ mode: "setup" | "missing" }>();
const store = useLibraryStore();
const selectedRoot = ref("");
const picked = ref(false);

const title = computed(() =>
  props.mode === "missing" ? "库目录不可用" : "建立 ControlRadar 库",
);

const subtitle = computed(() =>
  props.mode === "missing"
    ? "当前库根目录不存在或无法访问，请重新选择目录，或在原路径重建库结构。"
    : "选择一个目录作为库根；进入后可以创建工作区，并在工作区中创建小说、漫剧、微信公众号等项目。",
);

const displayRoot = computed(
  () => selectedRoot.value || store.appState?.libraryRoot || "",
);

async function pickFolder() {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择库根目录",
    });
    if (typeof selected === "string") {
      selectedRoot.value = selected;
      picked.value = true;
    }
  } catch {
    message.error("打开目录选择器失败");
  }
}

async function submit(overwrite: boolean) {
  const root = selectedRoot.value || store.appState?.libraryRoot || "";
  if (!root) {
    message.warning("请先选择库根目录");
    return;
  }

  try {
    await store.initialize(root, overwrite);
    message.success("库已就绪");
  } catch {
    // 错误信息由 store.error 展示
  }
}
</script>

<template>
  <div class="setup-page">
    <a-card class="setup-card" :bordered="false">
      <a-result :title="title" :sub-title="subtitle">
        <template #extra>
          <a-space direction="vertical" size="middle" class="setup-actions">
            <a-input
              :value="displayRoot"
              readonly
              placeholder="尚未选择库根目录"
            >
              <template #addonAfter>
                <a-button size="small" @click="pickFolder">选择目录</a-button>
              </template>
            </a-input>

            <a-typography-text
              v-if="mode === 'missing' && !picked && store.appState?.libraryRoot"
              type="secondary"
            >
              当前记录：{{ store.appState.libraryRoot }}
            </a-typography-text>

            <a-space>
              <a-button
                type="primary"
                :loading="store.initializing"
                @click="submit(mode === 'missing')"
              >
                {{ mode === "missing" ? "使用所选目录重建" : "创建并进入" }}
              </a-button>
              <a-button
                v-if="mode === 'missing'"
                :loading="store.initializing"
                @click="submit(true)"
              >
                在原路径重建
              </a-button>
            </a-space>

            <a-alert
              v-if="store.error"
              type="error"
              :message="store.error"
              show-icon
            />

            <a-typography-text type="secondary">
              库根将用于存放多个工作区。
            </a-typography-text>
          </a-space>
        </template>
      </a-result>
    </a-card>
  </div>
</template>

<style scoped>
.setup-page {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: 32px;
}

.setup-card {
  width: 100%;
  max-width: 640px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.06);
}

.setup-actions {
  width: 100%;
  min-width: 420px;
  text-align: left;
}
</style>
