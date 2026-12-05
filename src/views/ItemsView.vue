<script setup lang="ts">
/**
 * Item box — search and edit on one surface.
 *
 * The dictionary drives the list; the player's boxes drive the "持有" column.
 * Writing an amount goes straight through the Rust core (`set_item_amount`),
 * which decides between updating an existing stack and using the first free
 * slot, and reports the new occupancy so the meters stay honest.
 */
import { computed, onMounted, ref, watch } from "vue";

import HudPanel from "../components/HudPanel.vue";
import MeterBar from "../components/MeterBar.vue";
import { api, isTauri } from "../lib/api";
import { fixtureBox, fixtureCore, fixtureItems } from "../lib/fixture";
import { store } from "../lib/store";
import { num, pad } from "../lib/format";
import type { BoxEntry, CategoryCount, ItemEntry, ItemPage } from "../lib/types";

const PAGE = 40;

const query = ref("");
const category = ref<number | null>(null);
const offset = ref(0);
const page = ref<ItemPage | null>(null);
const loading = ref(false);
const errorMsg = ref("");

/** Which box an edit targets; "auto" routes by the item's category. */
const area = ref<string>("auto");
const onlyOwned = ref(false);
/** 只看宝玉类素材（宝玉/红玉/天玉/零玉…），这一类没有独立分类，只能按名字归组。 */
const gemOnly = ref(false);
const selected = ref<Set<number>>(new Set());
const bulkAmount = ref(99);
const busyId = ref<number | null>(null);
/** Uncommitted values typed into a row, so the input is a controlled field. */
const drafts = ref<Record<number, number>>({});
/** Per-item result of the last write, shown in the row itself. */
const rowResult = ref<Record<number, { ok: boolean; text: string }>>({});
let rowTimer: Record<number, number> = {};

function setRowResult(id: number, ok: boolean, text: string) {
  rowResult.value = { ...rowResult.value, [id]: { ok, text } };
  window.clearTimeout(rowTimer[id]);
  rowTimer[id] = window.setTimeout(() => {
    const next = { ...rowResult.value };
    delete next[id];
    rowResult.value = next;
  }, ok ? 3200 : 9000);
}

const AREAS = [
  { value: "auto", label: "自动分区" },
  { value: "box_items", label: "道具箱" },
  { value: "box_ammo", label: "弹药箱" },
  { value: "box_materials", label: "素材箱" },
  { value: "box_decorations", label: "装饰品箱" },
];

const box = computed(() => store.state.box);
const slot = computed(() => store.state.slot);
const slotInfo = computed(() => store.state.summary?.slots[slot.value] ?? null);
const locked = computed(() => slotInfo.value ? !slotInfo.value.parse_ok : false);
const categories = computed<CategoryCount[]>(() => page.value?.categories ?? []);

/** id → stack, so each row knows what the player owns without a second call. */
const owned = computed(() => {
  const map = new Map<number, BoxEntry>();
  for (const e of box.value?.entries ?? []) {
    const prev = map.get(e.id);
    if (!prev || e.amount > prev.amount) map.set(e.id, e);
  }
  return map;
});

const visibleRows = computed<ItemEntry[]>(() => {
  const rows = page.value?.items ?? [];
  return onlyOwned.value ? rows.filter((r) => owned.value.has(r.id)) : rows;
});

function localPage(): ItemPage {
  const q = query.value.trim().toLowerCase();
  let hits = fixtureItems.filter((item) => {
    if (category.value !== null && item.category !== category.value) return false;
    if (!q) return true;
    return `${item.id} ${item.name_chs} ${item.name_eng}`.toLowerCase().includes(q);
  });
  if (onlyOwned.value) hits = hits.filter((i) => fixtureBox.entries.some((e) => e.id === i.id));
  if (gemOnly.value) {
    hits = hits.filter(
      (i) =>
        i.category === 1 &&
        i.name_chs.includes("玉") &&
        !i.name_eng.toLowerCase().includes("armor sphere"),
    );
  }
  return {
    total: hits.length,
    offset: offset.value,
    items: hits.slice(offset.value, offset.value + PAGE),
    categories: fixtureCore.categories,
  };
}

async function load() {
  loading.value = true;
  errorMsg.value = "";
  try {
    page.value = isTauri()
      ? await api.queryItems(
          query.value,
          category.value,
          gemOnly.value ? "gems" : null,
          offset.value,
          PAGE,
        )
      : localPage();
    selected.value = new Set();
  } catch (e) {
    errorMsg.value = String(e);
  } finally {
    loading.value = false;
  }
}

let debounce = 0;
watch(query, () => {
  window.clearTimeout(debounce);
  debounce = window.setTimeout(() => {
    offset.value = 0;
    void load();
  }, 180);
});
watch([category, gemOnly], () => {
  offset.value = 0;
  void load();
});

function toggleGems() {
  gemOnly.value = !gemOnly.value;
  if (gemOnly.value) category.value = null;
}

onMounted(load);

const totalPages = computed(() => Math.max(1, Math.ceil((page.value?.total ?? 0) / PAGE)));
const currentPage = computed(() => Math.floor(offset.value / PAGE) + 1);

function go(delta: number) {
  const next = offset.value + delta * PAGE;
  if (next < 0 || next >= (page.value?.total ?? 0)) return;
  offset.value = next;
  void load();
}

function clearFilters() {
  query.value = "";
  category.value = null;
  onlyOwned.value = false;
  gemOnly.value = false;
  offset.value = 0;
  void load();
}

/* ------------------------------------------------------------- mutations */

async function applyAmount(item: ItemEntry, amount: number) {
  if (amount < 0 || !Number.isFinite(amount)) {
    setRowResult(item.id, false, "数量无效");
    return;
  }
  if (locked.value) {
    const why = "该槽位的物品区读不出来，无法安全写入。请在游戏里存一次档后重新打开。";
    setRowResult(item.id, false, why);
    store.pushToast("error", "无法写入", why);
    return;
  }
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "写入只在桌面应用内生效。");
    return;
  }
  busyId.value = item.id;
  try {
    const res = await api.setItemAmount(
      slot.value,
      area.value === "auto" ? null : area.value,
      item.id,
      amount,
    );
    const text = res.amount === 0 ? "已清空" : `${res.area_label} ${num(res.amount)}`;
    setRowResult(item.id, true, text);
    await store.afterMutation(`${item.name_chs} · ${text}`);
  } catch (e) {
    setRowResult(item.id, false, String(e));
    store.pushToast("error", "写入失败", `${item.name_chs}：${String(e)}`);
  } finally {
    busyId.value = null;
  }
}

function onAmountEnter(item: ItemEntry, event: Event) {
  const target = event.target as HTMLInputElement;
  const value = Number(target.value);
  if (!Number.isFinite(value)) return;
  void applyAmount(item, Math.max(0, Math.min(9999, Math.round(value))));
}

async function applyBulk() {
  const ids = [...selected.value];
  if (ids.length === 0) {
    store.pushToast("info", "未选择物品", "先勾选要批量设置的行。");
    return;
  }
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "写入只在桌面应用内生效。");
    return;
  }
  let ok = 0;
  for (const id of ids) {
    try {
      await api.setItemAmount(slot.value, area.value === "auto" ? null : area.value, id, bulkAmount.value);
      ok += 1;
    } catch (e) {
      store.pushToast("error", "批量写入中断", String(e));
      break;
    }
  }
  await store.afterMutation(`批量设置 ${ok} 项为 ${num(bulkAmount.value)}`);
}

function toggle(id: number) {
  const next = new Set(selected.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selected.value = next;
}

function toggleAll() {
  if (selected.value.size === visibleRows.value.length) selected.value = new Set();
  else selected.value = new Set(visibleRows.value.map((r) => r.id));
}
</script>

<template>
  <div class="stack">
    <HudPanel eyebrow="item box" title="物品箱" :tab-len="96" class="sf-enter" style="--i: 0">
      <template #tools>
        <span v-if="store.state.summary" class="tag tag--line">
          槽位 {{ pad(slot + 1) }} · {{ store.state.summary.slots[slot]?.name }}
        </span>
      </template>

      <div v-if="locked" class="notice notice--locked">
        <span class="notice__flag" aria-hidden="true" />
        <div class="notice__body">
          <b>这个角色的物品区读不出来，写入已关闭</b>
          <p>
            {{ num(slotInfo?.invalid_items ?? 0) }} 个物品 ID、{{ num(slotInfo?.invalid_gear ?? 0) }} 条装备
            超出词表范围 —— 说明这块区域不是标准的物品结构（常见于空槽位、或被其它工具动过的存档）。
            盲写只会在读不出来的字节上乱填，所以这里不提供写入。
            可以在游戏里进这个角色并存一次档，再重新打开；存档维护页也能回滚到之前的快照。
          </p>
        </div>
      </div>

      <div class="search">
        <label class="search__box">
          <span class="sr-only">搜索物品</span>
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
            <circle cx="6.8" cy="6.8" r="4.6" stroke="currentColor" stroke-width="1.4" />
            <path d="M10.4 10.4L14 14" stroke="currentColor" stroke-width="1.4" />
          </svg>
          <input
            v-model="query"
            type="search"
            placeholder="搜索名称 / 英文 / ID — 例如 攻击珠、attack、739"
            autocomplete="off"
            spellcheck="false"
          />
          <button v-if="query || category !== null || onlyOwned" type="button" class="search__clear" @click="clearFilters">
            清空
          </button>
        </label>

        <div class="toolbar">
          <label class="field-label toolbar__area">
            <span>写入区域</span>
            <select v-model="area" class="select">
              <option v-for="a in AREAS" :key="a.value" :value="a.value">{{ a.label }}</option>
            </select>
          </label>

          <label class="check toolbar__owned">
            <input v-model="onlyOwned" type="checkbox" />
            只看已持有
          </label>

          <span class="toolbar__hint">
            数量 1–9999；0 表示清空该物品。同一物品会更新已有堆叠，不会重复占格。
            搜「宝玉」只命中名字里带「宝玉」的词条；点上方「宝玉」可一次列出全部宝玉 / 红玉 / 天玉 / 零玉。
          </span>
        </div>

        <div class="cats">
          <button
            type="button"
            class="chip"
            :aria-pressed="category === null && !gemOnly"
            @click="category = null; gemOnly = false"
          >
            全部 <b>{{ num(store.state.core?.item_count ?? 0) }}</b>
          </button>
          <button type="button" class="chip" :aria-pressed="gemOnly" @click="toggleGems">
            宝玉
          </button>
          <button
            v-for="c in categories"
            :key="c.category"
            type="button"
            class="chip"
            :aria-pressed="category === c.category"
            @click="category = c.category"
          >
            {{ c.label }} <b>{{ num(c.total) }}</b>
          </button>
        </div>
      </div>

      <div class="pager">
        <span class="eyebrow">// page {{ pad(currentPage) }} / {{ pad(totalPages) }} · {{ num(page?.total ?? 0) }} 条</span>
        <span class="spacer" />
        <button class="btn btn--ghost" type="button" :disabled="offset === 0" @click="go(-1)">上一页</button>
        <button
          class="btn btn--ghost"
          type="button"
          :disabled="offset + PAGE >= (page?.total ?? 0)"
          @click="go(1)"
        >
          下一页
        </button>
      </div>
    </HudPanel>

    <!-- bulk bar appears only with a selection -->
    <div v-if="selected.size" class="bulk">
      <span class="bulk__count num">{{ selected.size }}</span>
      <span class="eyebrow">// 已选</span>
      <span class="spacer" />
      <label class="bulk__amount">
        <span class="eyebrow">数量</span>
        <input v-model.number="bulkAmount" class="input input--num" type="number" min="0" max="9999" />
      </label>
      <button class="btn btn--primary" type="button" :disabled="locked" @click="applyBulk">批量设置</button>
      <button class="btn btn--ghost" type="button" @click="selected = new Set()">取消选择</button>
    </div>

    <HudPanel eyebrow="records" title="词条与持有" :tab-len="64" flush class="sf-enter" style="--i: 1">
      <table class="tbl tbl--fixed">
        <colgroup>
          <col style="width: 40px" />
          <col style="width: 74px" />
          <col />
          <col style="width: 68px" />
          <col style="width: 136px" />
          <col style="width: 214px" />
        </colgroup>
        <thead>
          <tr>
            <th>
              <input
                class="rowcheck"
                type="checkbox"
                :checked="selected.size > 0 && selected.size === visibleRows.length"
                aria-label="全选本页"
                @change="toggleAll"
              />
            </th>
            <th>ID</th>
            <th>名称 / 英文</th>
            <th class="t-r">稀有度</th>
            <th>箱内</th>
            <th>设置数量</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="item in visibleRows" :key="item.id" :data-selected="selected.has(item.id) ? 'true' : 'false'">
            <td>
              <input
                class="rowcheck"
                type="checkbox"
                :checked="selected.has(item.id)"
                :aria-label="`选择 ${item.name_chs}`"
                @change="toggle(item.id)"
              />
            </td>
            <td class="t-mono">{{ pad(item.id, 4) }}</td>
            <td class="name-cell">
              <b class="item__name truncate">{{ item.name_chs || "—" }}</b>
              <i class="item__en truncate">{{ item.name_eng }}</i>
            </td>
            <td class="t-r t-mono">R{{ item.rarity }}</td>
            <td>
              <span v-if="owned.get(item.id)" class="owned">
                <b class="num">{{ num(owned.get(item.id)!.amount) }}</b>
                <i>{{ owned.get(item.id)!.area_label }}</i>
              </span>
              <span v-else class="owned owned--none">未持有</span>
            </td>
            <td>
              <div class="amount">
                <input
                  class="input input--num"
                  type="number"
                  inputmode="numeric"
                  min="0"
                  max="9999"
                  :value="drafts[item.id] ?? owned.get(item.id)?.amount ?? 1"
                  :disabled="busyId === item.id"
                  :aria-label="`${item.name_chs} 数量`"
                  @input="drafts[item.id] = Number(($event.target as HTMLInputElement).value)"
                  @keyup.enter="onAmountEnter(item, $event)"
                />
                <button
                  class="btn btn--ghost btn--icon"
                  type="button"
                  :disabled="busyId === item.id"
                  title="写入这个数量"
                  @click="applyAmount(item, drafts[item.id] ?? owned.get(item.id)?.amount ?? 1)"
                >
                  写入
                </button>
                <button
                  v-if="owned.get(item.id)"
                  class="btn btn--ghost btn--icon amount__clear"
                  type="button"
                  title="清空"
                  @click="applyAmount(item, 0)"
                >
                  清空
                </button>
              </div>
              <p v-if="rowResult[item.id]" class="rowmsg" :data-ok="rowResult[item.id].ok ? 'true' : 'false'">
                {{ rowResult[item.id].ok ? "✓" : "✗" }} {{ rowResult[item.id].text }}
              </p>
            </td>
          </tr>
        </tbody>
      </table>

      <!-- 底部分页：长列表滚到底部也能直接翻页，不用再拉回顶部 -->
      <div class="pager pager--bottom">
        <span class="eyebrow">// page {{ pad(currentPage) }} / {{ pad(totalPages) }} · {{ num(page?.total ?? 0) }} 条</span>
        <span class="spacer" />
        <button class="btn btn--ghost" type="button" :disabled="offset === 0" @click="go(-1)">上一页</button>
        <button
          class="btn btn--ghost"
          type="button"
          :disabled="offset + PAGE >= (page?.total ?? 0)"
          @click="go(1)"
        >
          下一页
        </button>
      </div>

      <div v-if="!loading && visibleRows.length === 0" class="empty index__empty">
        <span class="eyebrow">// no match</span>
        <p class="empty__line">
          没有匹配「{{ query }}」的词条{{ onlyOwned ? "，或这些词条都还没有持有" : "" }}。试试只输入名称的一部分，或切回「全部」分类。
        </p>
        <button class="btn btn--ghost" type="button" @click="clearFilters">清空筛选</button>
      </div>

      <div v-if="errorMsg" class="empty index__empty">
        <p class="empty__line">{{ errorMsg }}</p>
      </div>
    </HudPanel>

    <HudPanel eyebrow="capacity" title="箱容量" :tab-len="64" class="sf-enter" style="--i: 2">
      <div class="areas">
        <MeterBar
          v-for="a in box?.areas ?? []"
          :key="a.key"
          :label="a.label"
          :used="a.used"
          :total="a.total"
          :tone="a.used >= a.total ? 'signal' : 'plain'"
          :format="(u, t) => `${num(u)} / ${num(t)}`"
        />
      </div>
    </HudPanel>
  </div>
</template>

<style scoped>
.search {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin-bottom: 14px;
}

.search__box {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 12px;
  background: var(--panel-2);
  border: var(--rule-w) solid var(--rule);
  color: var(--ink-3);
  transition: border-color var(--t-press) linear;
}

.search__box:focus-within {
  border-color: var(--ink);
  color: var(--ink);
}

.search__box input {
  flex: 1 1 auto;
  min-width: 0;
  color: var(--ink);
  font-size: var(--fs-ui);
}

.search__box input::placeholder {
  color: var(--ink-3);
}

.search__box input::-webkit-search-cancel-button {
  display: none;
}

.search__clear {
  font-family: var(--font-ui);
  font-size: var(--fs-field);
  font-weight: 700;
  letter-spacing: 0.08em;
  color: var(--ink-2);
  padding: 2px 6px;
}

.search__clear:hover {
  color: var(--ink);
  background: var(--chip);
}

.toolbar {
  display: flex;
  align-items: flex-end;
  gap: 18px;
  flex-wrap: wrap;
}

.toolbar__area {
  width: 132px;
}

.toolbar__owned {
  padding-bottom: 8px;
}

.toolbar__hint {
  font-size: var(--fs-field);
  color: var(--ink-3);
  padding-bottom: 9px;
  flex: 1 1 240px;
}

.cats {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.pager {
  display: flex;
  align-items: center;
  gap: 8px;
}

.pager--bottom {
  padding: 10px 18px;
  border-top: var(--rule-w) solid var(--rule);
}

.bulk {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 14px;
  background: var(--panel);
  border: var(--rule-w) solid var(--ink);
  animation: sf-rise var(--t-come) var(--snap) both;
}

.bulk__count {
  font-size: 1.15rem;
  font-weight: 800;
}

.bulk__amount {
  display: flex;
  align-items: center;
  gap: 6px;
}

.tbl tbody tr[data-selected="true"] {
  background: color-mix(in srgb, var(--ink) 9%, transparent);
}

.rowcheck {
  appearance: none;
  width: 13px;
  height: 13px;
  border: var(--rule-w) solid var(--rule-strong);
  background: var(--panel-2);
  cursor: pointer;
  position: relative;
}

.rowcheck:checked {
  background: var(--signal);
  border-color: var(--ink);
}

.rowcheck:checked::after {
  content: "";
  position: absolute;
  left: 2.5px;
  top: -1px;
  width: 5px;
  height: 8px;
  border-right: 2px solid var(--on-signal);
  border-bottom: 2px solid var(--on-signal);
  transform: rotate(40deg);
}

.name-cell {
  display: flex;
  align-items: baseline;
  gap: 10px;
  min-width: 0;
}

.item__name {
  font-weight: 700;
  flex: 0 1 auto;
}

.item__en {
  color: var(--ink-3);
  font-size: var(--fs-field);
  flex: 1 1 auto;
  min-width: 0;
}

.item__en:not(:empty)::before {
  content: "";
}

.owned {
  display: flex;
  flex-direction: column;
  gap: 0;
  line-height: 1.2;
}

.owned b {
  font-size: var(--fs-ui);
  font-weight: 800;
}

.owned i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.owned--none {
  color: var(--ink-3);
  font-size: var(--fs-field);
}

.amount {
  display: flex;
  align-items: center;
  gap: 4px;
}

.amount .input--num {
  width: 74px;
}

.rowmsg {
  margin: 3px 0 0;
  font-family: var(--font-ui);
  font-size: var(--fs-micro);
  font-weight: 600;
  letter-spacing: 0.02em;
  line-height: 1.3;
  overflow-wrap: anywhere;
}

.rowmsg[data-ok="true"] {
  color: var(--ink-2);
}

.rowmsg[data-ok="false"] {
  color: var(--danger);
}

.amount .btn {
  padding: 0 8px;
  font-size: var(--fs-field);
}

.amount__clear {
  color: var(--danger);
  box-shadow: inset 0 0 0 var(--rule-w) color-mix(in srgb, var(--danger) 45%, transparent);
}

.amount__clear:hover {
  /* the hover fill is the yellow signal colour, so the label has to go dark */
  color: var(--on-signal);
}

.areas {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px 28px;
}

.notice--locked {
  margin-bottom: 14px;
}

.index__empty {
  padding: 26px 18px;
}

@media (max-width: 1240px) {
  .areas {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
