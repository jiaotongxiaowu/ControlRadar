<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { storeToRefs } from "pinia";
import zhCN from "ant-design-vue/es/locale/zh_CN";
import dayjs from "dayjs";
import "dayjs/locale/zh-cn";
import { useLibraryStore } from "./stores/library";
import SetupView from "./views/SetupView.vue";
import WorkspaceView from "./views/WorkspaceView.vue";

dayjs.locale("zh-cn");

const store = useLibraryStore();
const { appState, loading, initialized, libraryExists, error } =
  storeToRefs(store);
const forceSetup = ref(false);

onMounted(() => {
  void store.load();
  document.addEventListener("contextmenu", onContextMenu);
});

onUnmounted(() => {
  document.removeEventListener("contextmenu", onContextMenu);
});

// 屏蔽 WebView 默认右键菜单（返回 / 另存为 / 打印 / 检查等）；
// 输入框与已选中文本保留系统默认菜单，便于复制粘贴。
function onContextMenu(event: MouseEvent) {
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea, [contenteditable='true']")) {
    return;
  }
  if (window.getSelection()?.toString()) {
    return;
  }
  event.preventDefault();
}

function retry() {
  void store.load();
}

function rebuild() {
  forceSetup.value = true;
}
</script>

<template>
  <a-config-provider :locale="zhCN">
    <div v-if="loading && !appState" class="page-center">
      <a-spin size="large" />
      <p class="loading-text">正在读取库状态…</p>
    </div>

    <SetupView
      v-else-if="forceSetup && !appState"
      mode="missing"
    />

    <a-result
      v-else-if="error && !appState"
      status="error"
      title="无法读取库状态"
      :sub-title="error"
    >
      <template #extra>
        <a-space>
          <a-button type="primary" @click="retry">重试</a-button>
          <a-button @click="rebuild">重新建库</a-button>
        </a-space>
      </template>
    </a-result>

    <SetupView
      v-else-if="!initialized || !libraryExists"
      :mode="initialized ? 'missing' : 'setup'"
    />

    <WorkspaceView v-else />
  </a-config-provider>
</template>

<style scoped>
.page-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  min-height: 100vh;
}

.loading-text {
  margin: 0;
  color: rgba(0, 0, 0, 0.45);
}
</style>
