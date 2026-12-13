<script setup lang="ts">
import zhCN from "ant-design-vue/es/locale/zh_CN";
import dayjs from "dayjs";
import "dayjs/locale/zh-cn";

dayjs.locale("zh-cn");
</script>

<template>
  <a-config-provider :locale="zhCN">
    <a-layout class="app-shell">
      <a-layout-header class="app-header">
        <div class="brand">
          <span class="brand-name">ControlRadar</span>
          <a-tag color="blue">M1 工程脚手架</a-tag>
        </div>
        <span class="brand-sub">专区 → 项目（文件夹）→ 资产</span>
      </a-layout-header>

      <a-layout-content class="app-content">
        <a-result
          status="success"
          title="工程已就绪"
          sub-title="Tauri 2 + Vue 3 + TypeScript + Pinia + Ant Design Vue 已接入。下一步：首次建库流程。"
        >
          <template #extra>
            <a-space wrap>
              <a-tag>Tauri 2</a-tag>
              <a-tag>Vue 3</a-tag>
              <a-tag>TypeScript</a-tag>
              <a-tag>Pinia</a-tag>
              <a-tag>Ant Design Vue</a-tag>
            </a-space>
          </template>
        </a-result>
      </a-layout-content>

      <a-layout-footer class="app-footer">v0.1.0 · 本地优先 · 离线运行</a-layout-footer>
    </a-layout>
  </a-config-provider>
</template>

<style scoped>
.app-shell {
  min-height: 100vh;
}

.app-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 24px;
  background: #ffffff;
  border-bottom: 1px solid #f0f0f0;
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
}

.brand-name {
  font-size: 18px;
  font-weight: 600;
  color: rgba(0, 0, 0, 0.88);
}

.brand-sub {
  font-size: 13px;
  color: rgba(0, 0, 0, 0.45);
}

.app-content {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 48px 24px;
}

.app-footer {
  text-align: center;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  background: transparent;
}
</style>
