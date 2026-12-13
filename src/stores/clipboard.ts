import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type { PasteMode } from "../api/types";

// 应用内剪贴板：只记录「从下载收件箱复制/剪切出来的文件」，粘贴由资产页触发。
export const useClipboardStore = defineStore("clipboard", () => {
  const mode = ref<PasteMode | null>(null);
  const paths = ref<string[]>([]);
  const names = ref<string[]>([]);

  const active = computed(() => mode.value !== null && paths.value.length > 0);
  const count = computed(() => paths.value.length);
  const label = computed(() => (mode.value === "cut" ? "剪切" : "复制"));

  function put(nextMode: PasteMode, nextPaths: string[], nextNames: string[]) {
    mode.value = nextMode;
    paths.value = [...nextPaths];
    names.value = [...nextNames];
  }

  function clear() {
    mode.value = null;
    paths.value = [];
    names.value = [];
  }

  return { mode, paths, names, active, count, label, put, clear };
});
