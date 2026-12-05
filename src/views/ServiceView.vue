<script setup lang="ts">
/**
 * Service bay: prove the codec is lossless for this save, then (optionally)
 * write it back with a timestamped backup. No business edits live here.
 */
import { computed, onMounted, onUnmounted, ref } from "vue";

import HudPanel from "../components/HudPanel.vue";
import { api, isTauri } from "../lib/api";
import { store } from "../lib/store";
import { bytes, num, shortHash, timestamp } from "../lib/format";
import { IS_RELEASE } from "../lib/edition";
import type { RoundtripReport, WriteReport } from "../lib/types";

const save = computed(() => store.state.summary);
const core = computed(() => store.state.core);

const roundtrip = ref<RoundtripReport | null>(null);
const writeReport = ref<WriteReport | null>(null);
const running = ref<"roundtrip" | "write" | null>(null);
const armed = ref(false);
const armTimer = ref(0);
const errorMsg = ref("");
/** Snapshot waiting for a second click before it is removed. */
const pendingDelete = ref<string | null>(null);
const armedClear = ref(false);
let confirmTimer = 0;

const harness = computed(() => !isTauri());

onMounted(() => {
  void reloadSnapshots();
});

onUnmounted(() => {
  window.clearTimeout(armTimer.value);
  window.clearTimeout(confirmTimer);
});

async function reloadSnapshots() {
  await store.loadSnapshots();
}

/** Two clicks to delete one snapshot, so a stray click cannot lose a backup. */
async function doDelete(path: string) {
  if (harness.value || running.value !== null) return;
  if (pendingDelete.value !== path) {
    pendingDelete.value = path;
    armedClear.value = false;
    window.clearTimeout(confirmTimer);
    confirmTimer = window.setTimeout(() => (pendingDelete.value = null), 4000);
    return;
  }
  window.clearTimeout(confirmTimer);
  pendingDelete.value = null;
  await store.deleteSnapshot(path);
}

/** Same two-click guard for emptying the whole folder. */
async function doClear() {
  if (harness.value || running.value !== null || !store.state.snapshots.length) return;
  if (!armedClear.value) {
    armedClear.value = true;
    pendingDelete.value = null;
    window.clearTimeout(confirmTimer);
    confirmTimer = window.setTimeout(() => (armedClear.value = false), 4000);
    return;
  }
  window.clearTimeout(confirmTimer);
  armedClear.value = false;
  await store.clearSnapshots();
}

async function doExport() {
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "导出需要 Rust 内核，请在桌面应用中运行。");
    return;
  }
  running.value = "write";
  const report = await store.saveCopy();
  if (report) writeReport.value = report;
  running.value = null;
}

async function doRestore(path: string) {
  if (!isTauri()) return;
  running.value = "write";
  await store.restoreSnapshot(path);
  running.value = null;
}

function arm() {
  armed.value = true;
  window.clearTimeout(armTimer.value);
  armTimer.value = window.setTimeout(() => (armed.value = false), 5000);
}

async function runRoundtrip() {
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "加解密回环需要 Rust 内核，请在桌面应用中运行。");
    return;
  }
  running.value = "roundtrip";
  errorMsg.value = "";
  roundtrip.value = null;
  try {
    roundtrip.value = await api.verifyRoundtrip();
    store.pushToast(
      roundtrip.value.identical ? "signal" : "error",
      roundtrip.value.identical ? "回环通过" : "回环失败",
      `${roundtrip.value.elapsed_ms} ms · 明文 SHA-1 一致`,
    );
  } catch (e) {
    errorMsg.value = String(e);
    store.pushToast("error", "回环失败", String(e));
  } finally {
    running.value = null;
  }
}

async function doWrite() {
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "写入需要 Rust 内核，请在桌面应用中运行。");
    return;
  }
  if (!armed.value) {
    arm();
    return;
  }
  armed.value = false;
  running.value = "write";
  errorMsg.value = "";
  try {
    // Go through the store, not the raw IPC: it re-reads the summary (so the
    // dirty flag / undo depth clear), refreshes the snapshot list and already
    // toasts on failure. Calling api.writeSave directly used to leave the
    // save bar stuck on "有未保存的改动" after a successful write.
    const report = await store.save();
    if (report) writeReport.value = report;
    else errorMsg.value = "写入未成功，原文件保持不变。";
  } catch (e) {
    errorMsg.value = String(e);
  } finally {
    running.value = null;
  }
}
</script>

<template>
  <div v-if="save" class="stack">
    <HudPanel
      v-if="!IS_RELEASE"
      eyebrow="service"
      title="加解密回环"
      :tab-len="96"
      class="sf-enter"
      style="--i: 0"
    >
      <template #tools>
        <span class="tag tag--line">不落盘</span>
      </template>

      <p class="service__lede">
        在内存中对当前解密镜像做一次「加密 → 解密」，比对三份 SHA-1。它不改动磁盘上的任何文件，
        用来证明内核对这个存档是无损的。
      </p>

      <div class="row service__row">
        <button class="btn btn--primary" type="button" :disabled="running !== null" @click="runRoundtrip">
          {{ running === "roundtrip" ? "运行中…" : "运行回环校验" }}
        </button>
        <span class="eyebrow">// 1 次完整加解密 ≈ 22 MB</span>
      </div>

      <div v-if="roundtrip" class="fields service__result">
        <div class="field">
          <span class="field__k">明文 SHA-1</span>
          <span class="field__v"><span class="hash">{{ roundtrip.plain_sha1 }}</span></span>
        </div>
        <div class="field">
          <span class="field__k">回读 SHA-1</span>
          <span class="field__v"><span class="hash">{{ roundtrip.returned_sha1 }}</span></span>
        </div>
        <div class="field">
          <span class="field__k">密文 SHA-1</span>
          <span class="field__v">{{ shortHash(roundtrip.cipher_sha1, 16) }}</span>
        </div>
        <div class="field">
          <span class="field__k">结果</span>
          <span class="field__v">
            <span class="tag" :class="roundtrip.identical ? 'tag--signal' : 'tag--line'">
              {{ roundtrip.identical ? "无损" : "不一致" }}
            </span>
            <span class="sep">│</span>
            密文已变化 {{ roundtrip.encrypted_differs ? "是" : "否" }}
            <span class="sep">│</span>
            {{ roundtrip.elapsed_ms }} ms
          </span>
        </div>
      </div>
    </HudPanel>

    <div class="grid-2">
      <HudPanel eyebrow="write" title="写回存档" :tab-len="64" class="sf-enter" style="--i: 1">
        <template #tools>
          <span class="tag tag--line">需二次确认</span>
        </template>

        <div class="fields">
          <div class="field">
            <span class="field__k">目标</span>
            <span class="field__v field__v--path" :title="save.file.path">
              <em>{{ save.file.path }}</em>
            </span>
          </div>
          <div class="field">
            <span class="field__k">快照</span>
            <span class="field__v">写入前自动存到 <em>saveforge-snapshots/</em>，最多保留 {{ save.snapshot_limit }} 份</span>
          </div>
          <div class="field">
            <span class="field__k">写入大小</span>
            <span v-if="IS_RELEASE" class="field__v">{{ bytes(core?.save_size ?? save.save_size) }}</span>
            <span v-else class="field__v">{{ bytes(core?.save_size ?? save.save_size) }} <span class="sep">│</span> SHA-1 重算 <span class="sep">│</span> 4 段 AES 重加密</span>
          </div>
        </div>

        <div class="notice service__notice">
          <span class="notice__flag" aria-hidden="true" />
          <div class="notice__body">
            <b>{{ IS_RELEASE ? "写入前会自动备份" : "写入是事务式的" }}</b>
            <p v-if="IS_RELEASE">
              每次写入都会先在 <em>saveforge-snapshots/</em> 留一份快照；校验通过才替换原文件，
              失败时原文件保持不变。请先完全关闭游戏。
            </p>
            <p v-else>
              先存快照，再把密文写成临时文件，回读解密后与内存中的镜像逐字节比对；
              只有完全一致才替换原文件。任一步失败，原文件保持不变。请先关闭游戏。
            </p>
          </div>
        </div>

        <div class="row service__row">
          <button class="btn btn--danger" type="button" :disabled="running !== null" @click="doWrite">
            {{ running === "write" ? "写入中…" : armed ? "再次点击确认写入" : "写入存档" }}
          </button>
          <button class="btn btn--ghost" type="button" :disabled="running !== null" @click="doExport">
            导出副本
          </button>
          <span v-if="armed" class="eyebrow eyebrow--armed">// 5 秒内再次点击以确认</span>
          <span v-else class="eyebrow">// 先写临时文件，回读比对通过才替换</span>
        </div>

        <div v-if="writeReport" class="fields service__result">
          <div class="field">
            <span class="field__k">写入</span>
            <span class="field__v">{{ bytes(writeReport.bytes) }} <span class="sep">│</span> {{ writeReport.elapsed_ms }} ms</span>
          </div>
          <div class="field">
            <span class="field__k">快照</span>
            <span class="field__v field__v--path" :title="writeReport.backup ?? ''">
              <em>{{ writeReport.backup ?? "无（目标原先不存在）" }}</em>
            </span>
          </div>
          <div class="field">
            <span class="field__k">回读校验</span>
            <span class="field__v">
              <span class="tag" :class="writeReport.verified ? 'tag--signal' : 'tag--line'">
                {{ writeReport.verified ? "一致" : "不一致" }}
              </span>
              <span class="sep">│</span>
              hash {{ writeReport.hash_ok ? "OK" : "FAIL" }}
              <span class="sep">│</span>
              未改动部分逐字节相同
            </span>
          </div>
        </div>
      </HudPanel>

      <HudPanel eyebrow="rollback" title="快照与回滚" :tab-len="72" class="sf-enter" style="--i: 2">
        <p class="hint">
          每次写入前都会把当前文件复制到存档目录下的 <code>saveforge-snapshots</code>，
          最多保留 {{ save.snapshot_limit }} 份；满后自动删除最旧的一份，新快照顶替旧快照。
          恢复同样会先给「恢复前」的状态留一份快照，所以回滚本身也能撤销。
          不需要的快照可以单独删除或一键清空，均需要点两次确认。
        </p>

        <div class="row service__row">
          <button class="btn btn--ghost" type="button" :disabled="store.state.snapshotsLoading" @click="reloadSnapshots">
            {{ store.state.snapshotsLoading ? "读取中…" : "刷新快照" }}
          </button>
          <button
            class="btn btn--danger btn--icon"
            type="button"
            :disabled="harness || running !== null || store.state.snapshotsLoading || !store.state.snapshots.length"
            @click="doClear"
          >
            {{ armedClear ? "再次点击确认清空" : "清空全部" }}
          </button>
          <span class="eyebrow">// {{ store.state.snapshots.length }} 份</span>
        </div>

        <ul v-if="store.state.snapshots.length" class="snaps">
          <li v-for="snap in store.state.snapshots" :key="snap.path" class="snaps__row">
            <span class="snaps__when num">{{ timestamp(snap.modified_ms) }}</span>
            <span class="snaps__names truncate">
              {{ snap.names.length ? snap.names.join(" / ") : "（空存档）" }}
            </span>
            <span class="snaps__size num">{{ bytes(snap.size) }}</span>
            <span class="tag" :class="snap.readable ? 'tag--ok' : 'tag--line'">
              {{ snap.readable ? "可读" : "无法解密" }}
            </span>
            <button class="btn btn--ghost btn--icon" type="button" :disabled="!snap.readable || running !== null"
              @click="doRestore(snap.path)">
              恢复
            </button>
            <button
              class="snapdel"
              type="button"
              :data-armed="pendingDelete === snap.path ? 'true' : 'false'"
              :disabled="harness || running !== null"
              :title="pendingDelete === snap.path ? '再次点击确认删除这份快照' : '删除这份快照'"
              @click="doDelete(snap.path)"
            >
              {{ pendingDelete === snap.path ? "确认删除？" : "删除" }}
            </button>
          </li>
        </ul>
        <p v-else class="empty__line">还没有快照。第一次写入后这里会列出可回滚的副本。</p>
      </HudPanel>

      <HudPanel
        v-if="!IS_RELEASE"
        eyebrow="reference"
        title="内核参数"
        :tab-len="64"
        class="sf-enter"
        style="--i: 3"
      >
        <div class="fields">
          <div class="field">
            <span class="field__k">镜像长度</span>
            <span class="field__v">{{ num(core?.save_size ?? 0) }} 字节</span>
          </div>
          <div class="field">
            <span class="field__k">头部</span>
            <span class="field__v">{{ core?.header_len ?? 64 }} 字节 <span class="sep">│</span> SHA-1 @ 0x{{ (core?.hash_offset ?? 12).toString(16).toUpperCase() }}</span>
          </div>
          <div class="field">
            <span class="field__k">加密分区</span>
            <span class="field__v">
              <span class="regions">
                <span v-for="(r, i) in core?.regions ?? []" :key="r.slot" class="regions__item">
                  <span v-if="i" class="regions__sep">│</span>
                  <span class="mono">{{ r.offset }}</span>
                  <em>slot {{ r.slot }}</em>
                </span>
              </span>
            </span>
          </div>
          <div class="field">
            <span class="field__k">字典</span>
            <span class="field__v">
              {{ num(core?.item_count ?? 0) }} 物品 <span class="sep">│</span>
              {{ num(core?.deco_count ?? 0) }} 装饰品
            </span>
          </div>
          <div class="field">
            <span class="field__k">读取时间</span>
            <span class="field__v">{{ timestamp(save.file.modified_ms) }}</span>
          </div>
        </div>
        <div v-if="harness" class="notice service__notice">
          <span class="notice__flag" aria-hidden="true" />
          <div class="notice__body">
            <b>当前是浏览器设计预览</b>
            <p>加解密与写入按钮只在桌面应用中生效，此处显示的是示例会话。</p>
          </div>
        </div>
        <div v-if="errorMsg" class="notice service__notice">
          <span class="notice__flag" aria-hidden="true" />
          <div class="notice__body">
            <b>操作失败</b>
            <p>{{ errorMsg }}</p>
          </div>
        </div>
      </HudPanel>
    </div>
  </div>
</template>

<style scoped>
.service__lede {
  max-width: 66ch;
  color: var(--ink-2);
  font-size: var(--fs-ui);
  line-height: 1.8;
}

.service__row {
  margin-top: 14px;
}

.service__result {
  margin-top: 16px;
  padding-top: 6px;
  border-top: var(--rule-w) solid var(--rule);
}

.service__notice {
  margin-top: 14px;
}

.hash {
  overflow-wrap: anywhere;
}

.eyebrow--armed {
  color: var(--ink);
}

.regions {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 2px 0;
}

.regions__item {
  white-space: nowrap;
}

.regions__item em {
  margin-left: 4px;
  font-style: normal;
  color: var(--ink-3);
  font-size: var(--fs-field);
}

.regions__sep {
  margin: 0 8px;
  color: var(--ink-3);
}
.hint {
  margin: 0 0 12px;
  font-size: var(--fs-field);
  line-height: 1.6;
  color: var(--ink-2);
}

.hint code {
  font-family: var(--font-mono);
  font-size: 0.94em;
  color: var(--ink);
}

.snaps {
  display: flex;
  flex-direction: column;
  margin: 10px 0 0;
  padding: 0;
  list-style: none;
  border-top: var(--rule-w) solid var(--rule);
}

.snaps__row {
  display: grid;
  grid-template-columns: 132px minmax(0, 1fr) 88px 62px auto auto;
  align-items: center;
  gap: 8px;
  padding: 7px 0;
  border-bottom: var(--rule-w) solid var(--rule);
  font-size: var(--fs-field);
}

/* Delete control: a flat colour swap, never a coloured layer wiping over the
   label. Every state (rest / hover / armed / disabled) keeps a readable pair. */
.snapdel {
  min-height: 30px;
  padding: 0 10px;
  font-family: var(--font-ui);
  font-size: var(--fs-field);
  font-weight: 700;
  letter-spacing: 0.02em;
  white-space: nowrap;
  color: var(--danger);
  background-color: transparent;
  box-shadow: inset 0 0 0 var(--rule-w) color-mix(in srgb, var(--danger) 45%, transparent);
  transition: color var(--t-press) linear, background-color var(--t-press) linear;
}

.snapdel:hover,
.snapdel[data-armed="true"] {
  color: var(--paper);
  background-color: var(--danger);
  box-shadow: none;
}

[data-theme="dark"] .snapdel:hover,
[data-theme="dark"] .snapdel[data-armed="true"] {
  color: #14181a;
}

.snapdel[disabled] {
  color: var(--ink-3);
  background-color: transparent;
  box-shadow: inset 0 0 0 var(--rule-w) color-mix(in srgb, var(--ink-3) 42%, transparent);
  cursor: not-allowed;
}

.snapdel[disabled]:hover {
  color: var(--ink-3);
  background-color: transparent;
}

[data-theme="dark"] .snapdel[disabled]:hover {
  color: var(--ink-3);
}

.snaps__when {
  color: var(--ink-3);
}

.snaps__names {
  color: var(--ink);
  font-weight: 600;
}

.snaps__size {
  text-align: right;
  color: var(--ink-3);
}
</style>
