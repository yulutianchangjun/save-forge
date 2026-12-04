/**
 * Session store — the single source of truth the views read from.
 * It mirrors what the Rust core reports and owns the "unsaved changes" state;
 * every mutation goes through the IPC layer, then the summary is re-read so the
 * numbers on screen come from the file, not from optimistic UI.
 */

import { computed, reactive, readonly } from "vue";

import { api, isTauri, pickSaveFile } from "./api";
import type {
  BoxIndex,
  CharacterPatch,
  CoreMeta,
  SaveCandidate,
  SaveSummary,
  SnapshotInfo,
  WriteReport,
} from "./types";

export type ThemeName = "dark" | "light";

export interface Toast {
  id: number;
  tone: "info" | "signal" | "error";
  title: string;
  text: string;
}

export interface NavEntry {
  id: string;
  label: string;
  en: string;
  pending?: boolean;
}

export const NAV: NavEntry[] = [
  { id: "overview", label: "存档概览", en: "overview" },
  { id: "hunter", label: "角色与装备", en: "hunter & gear" },
  { id: "items", label: "物品箱", en: "items" },
  { id: "lands", label: "聚魔之地", en: "guiding lands", pending: true },
  { id: "service", label: "存档维护", en: "service" },
];

interface State {
  theme: ThemeName;
  view: string;
  summary: SaveSummary | null;
  core: CoreMeta | null;
  busy: string | null;
  error: string | null;
  toasts: Toast[];
  booted: boolean;
  /** Hunter slot the editing views act on. */
  slot: number;
  /** Box contents of `slot`, cached so each list row can show what is owned. */
  box: BoxIndex | null;
  /** Saves found on this machine. */
  candidates: SaveCandidate[];
  scanning: boolean;
  /** Result of the last write, kept so the maintenance page can show it. */
  lastWrite: WriteReport | null;
  /** Snapshots taken for the open save. */
  snapshots: SnapshotInfo[];
  snapshotsLoading: boolean;
  /** Bumped on every summary refresh; views use it to re-pull their lists. */
  revision: number;
}

const state = reactive<State>({
  theme: "dark",
  view: "overview",
  summary: null,
  core: null,
  busy: null,
  error: null,
  toasts: [],
  booted: false,
  slot: 0,
  box: null,
  candidates: [],
  scanning: false,
  lastWrite: null,
  snapshots: [],
  snapshotsLoading: false,
  revision: 0,
});

let toastId = 0;

function applyTheme(theme: ThemeName) {
  state.theme = theme;
  document.documentElement.dataset.theme = theme;
  try {
    localStorage.setItem("sf.theme", theme);
  } catch {
    /* private mode: theme just won't persist */
  }
}

function initialTheme(): ThemeName {
  try {
    const stored = localStorage.getItem("sf.theme");
    if (stored === "dark" || stored === "light") return stored;
  } catch {
    /* ignore */
  }
  const prefersLight =
    typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: light)").matches;
  return prefersLight ? "light" : "dark";
}

function pushToast(tone: Toast["tone"], title: string, text: string) {
  const id = ++toastId;
  state.toasts.push({ id, tone, title, text });
  const ttl = tone === "error" ? 7000 : 3600;
  window.setTimeout(() => {
    const i = state.toasts.findIndex((t) => t.id === id);
    if (i >= 0) state.toasts.splice(i, 1);
  }, ttl);
}

async function boot() {
  if (state.booted) return;
  applyTheme(initialTheme());

  if (!isTauri()) {
    const blank = typeof location !== "undefined" && location.search.includes("blank");
    if (import.meta.env.DEV) {
      const { fixtureSummary, fixtureCore, fixtureBox, fixtureCandidates } = await import("./fixture");
      state.core = fixtureCore;
      state.summary = blank ? null : fixtureSummary;
      state.box = blank ? null : fixtureBox;
      state.candidates = blank ? fixtureCandidates : [];
      if (state.summary) state.slot = state.summary.last_active_slot;
    } else {
      state.error = "请通过桌面应用（npm run tauri:dev）启动。";
    }
    state.booted = true;
    return;
  }

  try {
    state.core = await api.coreMeta();
    state.summary = await api.summary();
    if (state.summary) {
      state.slot = state.summary.last_active_slot;
      state.box = await api.boxIndex(state.slot);
    } else {
      await scan();
    }
  } catch (e) {
    state.error = String(e);
  }
  state.booted = true;
}

async function scan() {
  if (!isTauri()) return;
  state.scanning = true;
  try {
    state.candidates = await api.scanSaves();
  } catch (e) {
    state.error = String(e);
  } finally {
    state.scanning = false;
  }
}

/** Re-reads the summary + box after a mutation. */
async function refresh() {
  if (!isTauri()) {
    state.revision += 1;
    return;
  }
  const summary = await api.summary();
  state.summary = summary;
  if (summary) state.box = await api.boxIndex(state.slot);
  state.revision += 1;
}

async function openPath(path: string) {
  state.busy = "正在解密并解析存档…";
  state.error = null;
  try {
    state.summary = await api.openSave(path);
    state.slot = state.summary.last_active_slot;
    state.view = "overview";
    if (isTauri()) state.box = await api.boxIndex(state.slot);
    pushToast("signal", "已载入", `${state.summary.file.file_name} · ${state.summary.header.steam_id}`);
  } catch (e) {
    state.error = String(e);
    pushToast("error", "载入失败", String(e));
  } finally {
    state.busy = null;
  }
}

async function openViaDialog() {
  if (!isTauri()) {
    pushToast("info", "设计预览", "当前在浏览器中运行，文件对话框只在桌面应用内可用。");
    return;
  }
  const path = await pickSaveFile();
  if (path) await openPath(path);
}

async function selectSlot(index: number) {
  state.slot = index;
  if (isTauri() && state.summary) state.box = await api.boxIndex(index);
}

async function close() {
  if (!isTauri()) {
    state.summary = null;
    return;
  }
  await api.closeSave();
  state.summary = null;
  state.box = null;
  state.view = "overview";
  await scan();
}

function setView(id: string) {
  state.view = id;
}

function toggleTheme() {
  applyTheme(state.theme === "dark" ? "light" : "dark");
}

/** Saves the in-memory image back to the file it came from. */
async function save(): Promise<WriteReport | null> {
  if (!isTauri() || !state.summary) return null;
  state.busy = "正在写入并回读校验…";
  try {
    const report = await api.writeSave(null);
    state.lastWrite = report;
    await refresh();
    void loadSnapshots();
    pushToast(
      "signal",
      "已写入，并回读验证通过",
      [
        report.validated ? `修正了 ${report.validated} 处不自洽的物品/装备记录` : "",
        `快照：${report.backup ?? "无"}`,
      ]
        .filter(Boolean)
        .join(" · "),
    );
    return report;
  } catch (e) {
    // A failed write never touches the file: the Rust side writes to a
    // temporary file, verifies it, and only then swaps it in.
    pushToast("error", "写入失败，原文件未改动", String(e));
    return null;
  } finally {
    state.busy = null;
  }
}

/** Writes a copy next to the save instead of touching the original. */
async function saveCopy(): Promise<WriteReport | null> {
  if (!isTauri() || !state.summary) return null;
  const path = `${state.summary.file.path}.edited`;
  state.busy = "正在导出副本…";
  try {
    const report = await api.writeSave(path);
    state.lastWrite = report;
    pushToast(
      "signal",
      "副本已导出，原文件没动",
      `${report.target} · 内存里的改动仍然保留，需要的话再覆盖原文件`,
    );
    return report;
  } catch (e) {
    pushToast("error", "导出副本失败", String(e));
    return null;
  } finally {
    state.busy = null;
  }
}

async function loadSnapshots() {
  if (!isTauri() || !state.summary) {
    state.snapshots = [];
    return;
  }
  state.snapshotsLoading = true;
  try {
    state.snapshots = await api.snapshots();
  } catch (e) {
    pushToast("error", "读取快照失败", String(e));
  } finally {
    state.snapshotsLoading = false;
  }
}

async function restoreSnapshot(path: string) {
  if (!isTauri()) return;
  state.busy = "正在恢复快照…";
  try {
    const report = await api.restoreSnapshot(path);
    state.lastWrite = report;
    await refresh();
    void loadSnapshots();
    pushToast("signal", "已恢复快照", `${report.target} · 恢复前的状态也已留存`);
  } catch (e) {
    pushToast("error", "恢复失败", String(e));
  } finally {
    state.busy = null;
  }
}

/** Character fields for the selected slot; re-reads the summary afterwards. */
async function patchCharacter(patch: CharacterPatch) {
  if (!isTauri() || !state.summary) return;
  try {
    await api.updateCharacter(state.slot, patch);
    // The core records an undo patch and the new dirty flag on the session.
    // Re-read the whole summary so the save bar's "撤回一步" appears and the
    // box cache stays in sync — hand-patching the slot list here used to hide
    // undo_depth and made the undo / discard buttons look broken.
    await refresh();
    pushToast("signal", "已写入内存", "数值已更新，记得保存到文件。");
  } catch (e) {
    pushToast("error", "写入失败", String(e));
  }
}

/** Any mutation that already happened through `api` (items, equipment). */
/** Steps back one edit in memory. */
async function undo() {
  if (!isTauri()) {
    pushToast("info", "设计预览", "撤回需要 Rust 内核，请在桌面应用中运行。");
    return;
  }
  state.busy = "正在撤回…";
  try {
    const r = await api.undo();
    await refresh();
    pushToast(
      "signal",
      "已撤回一步",
      `${r.reverted ?? "操作"} 已还原${r.remaining ? ` · 还可撤回 ${r.remaining} 步` : " · 已回到上次保存的状态"}`,
    );
  } catch (e) {
    pushToast("error", "撤回失败", String(e));
  } finally {
    state.busy = null;
  }
}

/** Drops every unsaved edit by reloading the file from disk. */
async function discardChanges() {
  if (!isTauri()) {
    pushToast("info", "设计预览", "放弃改动需要 Rust 内核，请在桌面应用中运行。");
    return;
  }
  state.busy = "正在重新读取文件…";
  try {
    state.summary = await api.discardChanges();
    await refresh();
    pushToast("signal", "已放弃全部改动", "内存已恢复为磁盘上的内容，未写入任何东西");
  } catch (e) {
    pushToast("error", "放弃改动失败", String(e));
  } finally {
    state.busy = null;
  }
}

async function deleteSnapshot(path: string) {
  if (!isTauri()) return;
  try {
    await api.deleteSnapshot(path);
    await loadSnapshots();
    pushToast("signal", "快照已删除", path.split(/[\\/]/).pop() ?? path);
  } catch (e) {
    pushToast("error", "删除快照失败", String(e));
  }
}

async function clearSnapshots() {
  if (!isTauri()) return;
  state.snapshotsLoading = true;
  try {
    const n = await api.clearSnapshots();
    await loadSnapshots();
    pushToast("signal", "快照已清空", `删除了 ${n} 份`);
  } catch (e) {
    pushToast("error", "清空快照失败", String(e));
  } finally {
    state.snapshotsLoading = false;
  }
}

async function afterMutation(message?: string) {
  await refresh();
  if (message) pushToast("signal", "已写入内存", message);
}

export const store = {
  state: readonly(state) as Readonly<State>,
  hasSave: computed(() => state.summary !== null),
  dirty: computed(() => state.summary?.dirty ?? false),
  slotSummary: computed(() => state.summary?.slots[state.slot] ?? null),
  boot,
  scan,
  refresh,
  openPath,
  openViaDialog,
  selectSlot,
  close,
  setView,
  toggleTheme,
  pushToast,
  applyTheme,
  save,
  saveCopy,
  patchCharacter,
  afterMutation,
  loadSnapshots,
  restoreSnapshot,
  undo,
  discardChanges,
  deleteSnapshot,
  clearSnapshots,
};

export type Store = typeof store;
