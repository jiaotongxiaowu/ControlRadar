<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { message } from "ant-design-vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  PauseCircleFilled,
  PlayCircleFilled,
} from "@ant-design/icons-vue";
import type { AssetDto } from "../api/types";

const props = defineProps<{ assets: AssetDto[] }>();

const audio = ref<HTMLAudioElement | null>(null);
const playingPath = ref("");
const playing = ref(false);
const currentTime = ref(0);
const duration = ref(0);
const durations = ref<Record<string, number>>({});

const current = computed(
  () => props.assets.find((asset) => asset.path === playingPath.value) ?? null,
);

const percent = computed(() => {
  if (!duration.value) {
    return 0;
  }
  return Math.min(100, Math.max(0, (currentTime.value / duration.value) * 100));
});

watch(
  () => props.assets.map((asset) => asset.path).join("|"),
  () => {
    if (
      playingPath.value &&
      !props.assets.some((asset) => asset.path === playingPath.value)
    ) {
      stop();
    }
  },
);

function toggle(asset: AssetDto) {
  const element = audio.value;
  if (!element) {
    return;
  }

  if (playingPath.value === asset.path) {
    if (element.paused) {
      void element
        .play()
        .then(() => {
          playing.value = true;
        })
        .catch(() => message.error("无法继续播放"));
    } else {
      element.pause();
      playing.value = false;
    }
    return;
  }

  element.src = convertFileSrc(asset.path);
  playingPath.value = asset.path;
  currentTime.value = 0;
  duration.value = durations.value[asset.path] ?? 0;
  void element
    .play()
    .then(() => {
      playing.value = true;
    })
    .catch(() => {
      playingPath.value = "";
      playing.value = false;
      message.error("无法播放该音频");
    });
}

function next() {
  const index = props.assets.findIndex(
    (asset) => asset.path === playingPath.value,
  );
  const following = props.assets[index + 1];
  if (following) {
    toggle(following);
  } else {
    stop();
  }
}

function stop() {
  const element = audio.value;
  if (element) {
    element.pause();
    element.removeAttribute("src");
  }
  playingPath.value = "";
  playing.value = false;
  currentTime.value = 0;
  duration.value = 0;
}

function onTimeUpdate() {
  currentTime.value = audio.value?.currentTime ?? 0;
}

function onLoadedMetadata() {
  const element = audio.value;
  if (!element || !playingPath.value) {
    return;
  }
  duration.value = element.duration || 0;
  durations.value[playingPath.value] = duration.value;
}

function onMetaLoaded(asset: AssetDto, event: Event) {
  const element = event.target as HTMLAudioElement;
  if (element.duration) {
    durations.value = { ...durations.value, [asset.path]: element.duration };
  }
}

function formatDuration(value: number) {
  if (!Number.isFinite(value) || value <= 0) {
    return "--:--";
  }
  return formatClock(value);
}

function formatClock(value: number) {
  if (!Number.isFinite(value) || value <= 0) {
    return "0:00";
  }
  const total = Math.floor(value);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

onUnmounted(stop);

defineExpose({ stop });
</script>

<template>
  <div class="playlist">
    <div
      v-for="asset in assets"
      :key="asset.path"
      class="playlist-row"
      :class="{ 'playlist-row-active': playingPath === asset.path }"
      @click="toggle(asset)"
    >
      <button type="button" class="playlist-play" :title="playingPath === asset.path && playing ? '暂停' : '播放'">
        <PauseCircleFilled
          v-if="playingPath === asset.path && playing"
          class="playlist-icon"
        />
        <PlayCircleFilled v-else class="playlist-icon" />
      </button>

      <div class="playlist-main">
        <div class="playlist-name" :title="asset.name">{{ asset.name }}</div>
        <div class="playlist-meta">
          {{ asset.category }} · {{ asset.source === "shared" ? "共享" : asset.projectName }}
        </div>
      </div>

      <div class="playlist-track">
        <div class="playlist-bar">
          <div
            class="playlist-bar-fill"
            :style="{ width: `${playingPath === asset.path ? percent : 0}%` }"
          />
        </div>
      </div>

      <span class="playlist-time">
        {{
          playingPath === asset.path
            ? formatClock(currentTime)
            : formatDuration(durations[asset.path] ?? 0)
        }}
      </span>

      <audio
        :src="convertFileSrc(asset.path)"
        preload="metadata"
        class="playlist-preload"
        @loadedmetadata="onMetaLoaded(asset, $event)"
      />
    </div>

    <audio
      ref="audio"
      preload="none"
      class="playlist-audio"
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoadedMetadata"
      @play="playing = true"
      @pause="playing = false"
      @ended="next"
      @error="stop"
    />

    <div v-if="current" class="playlist-now">
      正在播放：{{ current.name }}
    </div>
  </div>
</template>

<style scoped>
.playlist {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: #ffffff;
  border: 1px solid #f0f0f0;
  border-radius: 10px;
}

.playlist-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 9px 14px;
  cursor: pointer;
  transition: background 0.15s;
}

.playlist-row + .playlist-row {
  border-top: 1px solid #f5f5f5;
}

.playlist-row:hover {
  background: #fafafa;
}

.playlist-row-active {
  background: #e6f4ff;
}

.playlist-row-active:hover {
  background: #d6e9ff;
}

.playlist-play {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  color: #1677ff;
  background: transparent;
  border: 0;
  border-radius: 50%;
  cursor: pointer;
}

.playlist-icon {
  font-size: 22px;
}

.playlist-main {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.playlist-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 500;
  color: rgba(0, 0, 0, 0.85);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.playlist-meta {
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
}

.playlist-track {
  flex: none;
  width: 160px;
}

.playlist-bar {
  height: 3px;
  overflow: hidden;
  background: #f0f0f0;
  border-radius: 999px;
}

.playlist-bar-fill {
  height: 100%;
  background: #1677ff;
  border-radius: 999px;
  transition: width 0.2s linear;
}

.playlist-time {
  flex: none;
  width: 48px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: rgba(0, 0, 0, 0.45);
  text-align: right;
}

.playlist-preload,
.playlist-audio {
  display: none;
}

.playlist-now {
  padding: 8px 14px;
  font-size: 12px;
  color: rgba(0, 0, 0, 0.45);
  background: #fafafa;
  border-top: 1px solid #f0f0f0;
}
</style>
