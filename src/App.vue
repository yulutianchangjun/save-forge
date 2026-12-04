<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";

import CommandBar from "./components/CommandBar.vue";
import NavRail from "./components/NavRail.vue";
import StatusBar from "./components/StatusBar.vue";
import ToastStack from "./components/ToastStack.vue";
import BootView from "./views/BootView.vue";
import OverviewView from "./views/OverviewView.vue";
import HunterView from "./views/HunterView.vue";
import ItemsView from "./views/ItemsView.vue";
import ServiceView from "./views/ServiceView.vue";
import PendingView from "./views/PendingView.vue";
import { store } from "./lib/store";
import { isTauri } from "./lib/api";

const ready = ref(false);
const dropping = ref(false);

const hasSave = computed(() => store.state.summary !== null);

const VIEWS: Record<string, unknown> = {
  overview: OverviewView,
  hunter: HunterView,
  items: ItemsView,
  lands: PendingView,
  service: ServiceView,
};

const current = computed(() => VIEWS[store.state.view] ?? OverviewView);
const dirty = computed(() => store.state.summary?.dirty ?? false);
const confirming = ref(false);
const askingDiscard = ref(false);
const undoDepth = computed(() => store.state.summary?.undo_depth ?? 0);
let discardTimer = 0;

async function doSave() {
  await store.save();
  confirming.value = false;
}

async function doExport() {
  await store.saveCopy();
  confirming.value = false;
}

async function doUndo() {
  await store.undo();
}

/** Two clicks: the first arms it, the second actually drops the edits. */
async function doDiscard() {
  if (!askingDiscard.value) {
    askingDiscard.value = true;
    window.clearTimeout(discardTimer);
    discardTimer = window.setTimeout(() => (askingDiscard.value = false), 4000);
    return;
  }
  window.clearTimeout(discardTimer);
  askingDiscard.value = false;
  confirming.value = false;
  await store.discardChanges();
}
const dirtyLabel = computed(() => (dirty.value ? "有未保存的改动" : ""));

function onKey(e: KeyboardEvent) {
  if (!e.ctrlKey && !e.metaKey) return;
  const key = e.key.toLowerCase();
  if (key === "o") {
    e.preventDefault();
    void store.openViaDialog();
    return;
  }
  // Ctrl+Z steps back one save edit, but inputs keep their own text undo.
  if (key === "z" && !e.shiftKey) {
    const el = e.target as HTMLElement | null;
    if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
    if (!dirty.value || undoDepth.value === 0 || store.state.busy) return;
    e.preventDefault();
    void doUndo();
  }
}

let unlisten: (() => void) | null = null;

onMounted(async () => {
  await store.boot();
  ready.value = true;
  window.addEventListener("keydown", onKey);

  if (isTauri()) {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "over") dropping.value = true;
      else if (event.payload.type === "leave") dropping.value = false;
      else if (event.payload.type === "drop") {
        dropping.value = false;
        const path = event.payload.paths?.[0];
        if (path) void store.openPath(path);
      }
    });
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKey);
  window.clearTimeout(discardTimer);
  unlisten?.();
});
</script>

<template>
  <div class="shell" :data-drop="dropping ? 'true' : 'false'" :data-boot="hasSave ? 'false' : 'true'"
    :data-dirty="dirty ? 'true' : 'false'">
    <CommandBar />

    <div class="shell__body">
      <NavRail v-if="hasSave" />

      <main class="stage">
        <div class="stage__inner" :key="store.state.view">
          <div v-if="!ready" class="bootload" aria-live="polite">
            <span class="eyebrow">// initialising core</span>
            <p>正在载入静态数据字典…</p>
          </div>

          <template v-else-if="!hasSave">
            <BootView />
          </template>

          <template v-else>
            <component :is="current" />
          </template>
        </div>
      </main>
    </div>

    <StatusBar />
    <ToastStack />

    <div v-if="dirty && hasSave" class="savebar" role="status">
      <span class="savebar__text">
        {{ dirtyLabel }}
        <i v-if="confirming">会先存快照，再写临时文件，回读比对通过才替换原文件</i>
        <i v-else-if="undoDepth">
          改动只在内存中 · 可撤回 {{ undoDepth }} 步（Ctrl+Z）
        </i>
        <i v-else>改动只在内存中，写回文件后游戏才会读到</i>
      </span>
      <span class="spacer" />
      <template v-if="!confirming">
        <button
          v-if="undoDepth > 0"
          class="btn btn--ghost"
          type="button"
          :disabled="!!store.state.busy"
          @click="doUndo"
        >
          撤回一步
        </button>
        <button
          class="btn"
          :class="askingDiscard ? 'btn--danger' : 'btn--ghost'"
          type="button"
          :disabled="!!store.state.busy"
          @click="doDiscard"
        >
          {{ askingDiscard ? "确认放弃全部改动？" : "放弃改动" }}
        </button>
        <button class="btn btn--primary" type="button" :disabled="!!store.state.busy" @click="confirming = true">
          保存到文件…
        </button>
      </template>
      <template v-else>
        <button
          class="btn btn--primary"
          type="button"
          :disabled="!!store.state.busy"
          @click="doExport"
        >
          {{ store.state.busy ? "写入中…" : "导出副本" }}
        </button>
        <button
          class="btn btn--danger"
          type="button"
          :disabled="!!store.state.busy"
          @click="doSave"
        >
          覆盖原文件
        </button>
        <button class="btn btn--ghost" type="button" @click="confirming = false">返回</button>
      </template>
    </div>

    <div v-if="dropping" class="dropveil" aria-hidden="true">
      <div class="dropveil__box">
        <span class="eyebrow">// drop to load</span>
        <b>松开以载入 SAVEDATA1000</b>
      </div>
    </div>
  </div>
</template>

<style scoped>
.stage__inner {
  padding-bottom: 8px;
}

.shell[data-dirty="true"] .stage {
  padding-bottom: 72px;
}

.bootload {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 60px 0;
  color: var(--ink-2);
}

.dropveil {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: grid;
  place-items: center;
  background: var(--scrim);
  animation: sf-rise var(--t-come) var(--snap) both;
}

.dropveil__box {
  display: flex;
  flex-direction: column;
  gap: 6px;
  align-items: flex-start;
  padding: 22px 26px;
  background: var(--panel);
  border: var(--rule-w) solid var(--ink);
  box-shadow: 8px 8px 0 var(--signal);
}

.dropveil__box b {
  font-family: var(--font-ui);
  font-size: 1.2rem;
  font-weight: 800;
}
</style>
