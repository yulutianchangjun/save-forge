<script setup lang="ts">
import { computed } from "vue";

import { store } from "../lib/store";
import { shortHash } from "../lib/format";

const hasSave = computed(() => store.state.summary !== null);
const fileName = computed(() => store.state.summary?.file.file_name ?? "NO SESSION");
const filePath = computed(() => store.state.summary?.file.path ?? "尚未载入存档 — 打开或拖入 SAVEDATA1000");
const sha = computed(() => shortHash(store.state.summary?.file.sha1 ?? ""));
const ok = computed(() => store.state.summary?.header.hash_ok ?? false);

function onOpen() {
  void store.openViaDialog();
}

function onClose() {
  void store.close();
}
</script>

<template>
  <header class="cmdbar">
    <div class="cmdbar__strip" aria-hidden="true"><i /><i /><i /></div>

    <div class="cmdbar__mark">
      <div class="cmdbar__wordmark">
        <b>SAVE</b><span>FORGE</span>
      </div>
      <div class="cmdbar__sub">MHW:IB · SAVE TERMINAL</div>
    </div>

    <div class="cmdbar__path">
      <span class="cmdbar__state" :data-ok="ok ? 'true' : 'false'" aria-hidden="true" />
      <b class="truncate">{{ fileName }}</b>
      <span class="cmdbar__sep">│</span>
      <span class="truncate cmdbar__full">{{ filePath }}</span>
      <template v-if="hasSave">
        <span class="cmdbar__sep">│</span>
        <span class="mono">SHA1 {{ sha }}</span>
      </template>
    </div>

    <div class="cmdbar__actions">
      <button v-if="hasSave" class="icobtn" type="button" @click="onClose">
        关闭
      </button>
      <button
        class="icobtn"
        type="button"
        :data-on="store.state.theme === 'light' ? 'true' : 'false'"
        :aria-label="store.state.theme === 'dark' ? '切换到浅色' : '切换到深色'"
        :title="store.state.theme === 'dark' ? '浅色' : '深色'"
        @click="store.toggleTheme()"
      >
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <circle cx="8" cy="8" r="3.2" stroke="currentColor" stroke-width="1.4" />
          <path
            d="M8 1v1.6M8 13.4V15M1 8h1.6M13.4 8H15M3.05 3.05l1.13 1.13M11.82 11.82l1.13 1.13M12.95 3.05l-1.13 1.13M4.18 11.82l-1.13 1.13"
            stroke="currentColor"
            stroke-width="1.4"
          />
        </svg>
        {{ store.state.theme === "dark" ? "DARK" : "LIGHT" }}
      </button>
      <button class="icobtn" type="button" @click="onOpen">
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path d="M1.5 4.2h4l1.3 1.6h7.7v7.4H1.5z" stroke="currentColor" stroke-width="1.3" />
          <path d="M1.5 4.2V2.4h4.2l1.2 1.8" stroke="currentColor" stroke-width="1.3" />
        </svg>
        打开
      </button>
    </div>
  </header>
</template>

<style scoped>
.cmdbar__state {
  width: 7px;
  height: 7px;
  flex: 0 0 auto;
  background: color-mix(in srgb, var(--command-bar-ink) 35%, transparent);
}

.cmdbar__state[data-ok="true"] {
  background: var(--tri-c);
}

.cmdbar__sep {
  color: color-mix(in srgb, var(--command-bar-ink) 30%, transparent);
}

.cmdbar__full {
  min-width: 0;
  flex: 1 1 auto;
}

@media (max-width: 1080px) {
  .cmdbar__full {
    display: none;
  }
}
</style>
