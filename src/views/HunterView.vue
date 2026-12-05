<script setup lang="ts">
/**
 * Hunter & gear — the editing surface for the character sheet and the 2,500
 * equipment slots.
 *
 * Both halves write through the Rust core: character fields via
 * `update_character`, gear via `update_equipment`. Nothing is written to disk
 * until the 保存 bar is used, so a wrong value costs nothing.
 */
import { computed, onMounted, reactive, ref, watch } from "vue";

import HudPanel from "../components/HudPanel.vue";
import Readout from "../components/Readout.vue";
import CountUp from "../components/CountUp.vue";
import { api, isTauri } from "../lib/api";
import { fixtureEquip } from "../lib/fixture";
import { store } from "../lib/store";
import { num, ordinal, pad, playtime } from "../lib/format";
import type { CharacterPatch, EquipPage, EquipPatch, EquipRow } from "../lib/types";

const save = computed(() => store.state.summary);
const slots = computed(() => save.value?.slots ?? []);
const slot = computed(() => store.state.slot);
const current = computed(() => slots.value[slot.value] ?? null);
const locked = computed(() => current.value ? !current.value.parse_ok : false);

/* ------------------------------------------------------------ character */

const form = reactive({
  name: "",
  palico_name: "",
  hunter_rank: 0,
  master_rank: 0,
  zeni: 0,
  research_points: 0,
  hunter_rank_xp: 0,
  master_rank_xp: 0,
  playtime_seconds: 0,
});

function syncForm() {
  const s = current.value;
  if (!s) return;
  form.name = s.empty ? "" : s.name;
  form.palico_name = s.palico_name;
  form.hunter_rank = s.hunter_rank;
  form.master_rank = s.master_rank;
  form.zeni = s.zeni;
  form.research_points = s.research_points;
  form.hunter_rank_xp = s.hunter_rank_xp;
  form.master_rank_xp = s.master_rank_xp;
  form.playtime_seconds = s.playtime_seconds;
}

watch(() => store.state.slot, syncForm, { immediate: true });
watch(current, syncForm);

const patch = computed<CharacterPatch>(() => {
  const s = current.value;
  if (!s) return {};
  const out: CharacterPatch = {};
  if (form.name !== (s.empty ? "" : s.name)) out.name = form.name;
  if (form.palico_name !== s.palico_name) out.palico_name = form.palico_name;
  if (form.hunter_rank !== s.hunter_rank) out.hunter_rank = form.hunter_rank;
  if (form.master_rank !== s.master_rank) out.master_rank = form.master_rank;
  if (form.zeni !== s.zeni) out.zeni = form.zeni;
  if (form.research_points !== s.research_points) out.research_points = form.research_points;
  if (form.hunter_rank_xp !== s.hunter_rank_xp) out.hunter_rank_xp = form.hunter_rank_xp;
  if (form.master_rank_xp !== s.master_rank_xp) out.master_rank_xp = form.master_rank_xp;
  if (form.playtime_seconds !== s.playtime_seconds) out.playtime_seconds = form.playtime_seconds;
  return out;
});

const dirtyCount = computed(() => Object.keys(patch.value).length);
const nameBytes = computed(() => new TextEncoder().encode(form.name).length);

async function applyCharacter() {
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "写入只在桌面应用内生效。");
    return;
  }
  if (dirtyCount.value === 0) {
    store.pushToast("info", "没有改动", "先修改至少一个字段。");
    return;
  }
  await store.patchCharacter(patch.value);
}

/* ------------------------------------------------------------- equipment */

const equip = ref<EquipPage | null>(null);
const equipLoading = ref(false);
const equipError = ref("");
const gearCategory = ref<number | null>(null);
const gearQuery = ref("");
const gearOffset = ref(0);
const GEAR_PAGE = 30;
const selected = ref<EquipRow | null>(null);

const gearForm = reactive({
  level: 0,
  points: 0,
  health_regen: 0,
  attack_increase: 0,
  affinity_increase: 0,
  defense_increase: 0,
  slot_upgrade: 0,
  extra_slots: 0,
  pendant: 0,
  decos: [-1, -1, -1] as [number, number, number],
  augments: [0, 0, 0] as [number, number, number],
  awakens: [0, 0, 0, 0, 0] as [number, number, number, number, number],
});

const GEAR_CATS = [
  { value: null, label: "全部" },
  { value: 1, label: "武器" },
  { value: 0, label: "防具" },
  { value: 2, label: "护石" },
  { value: 3, label: "工具" },
  { value: 4, label: "猎虫" },
];

async function loadGear() {
  if (!isTauri()) {
    equip.value = fixtureEquip;
    if (!selected.value && fixtureEquip.rows.length) pick(fixtureEquip.rows[0] as EquipRow);
    return;
  }
  equipLoading.value = true;
  equipError.value = "";
  try {
    equip.value = await api.listEquipment(
      slot.value,
      gearCategory.value,
      gearQuery.value,
      gearOffset.value,
      GEAR_PAGE,
    );
    if (!selected.value && equip.value.rows.length) pick(equip.value.rows[0]);
  } catch (e) {
    equipError.value = String(e);
  } finally {
    equipLoading.value = false;
  }
}

let gearDebounce = 0;
watch(gearQuery, () => {
  window.clearTimeout(gearDebounce);
  gearDebounce = window.setTimeout(() => {
    gearOffset.value = 0;
    void loadGear();
  }, 200);
});
watch(gearCategory, () => {
  gearOffset.value = 0;
  void loadGear();
});
watch(() => store.state.slot, () => {
  gearOffset.value = 0;
  selected.value = null;
  void loadGear();
});

onMounted(loadGear);

function pick(row: EquipRow) {
  selected.value = row;
  gearForm.level = row.level;
  gearForm.points = row.points;
  gearForm.health_regen = row.health_regen;
  gearForm.attack_increase = row.attack_increase;
  gearForm.affinity_increase = row.affinity_increase;
  gearForm.defense_increase = row.defense_increase;
  gearForm.slot_upgrade = row.slot_upgrade;
  gearForm.extra_slots = row.extra_slots;
  gearForm.pendant = row.pendant;
  gearForm.decos = [...row.decos] as [number, number, number];
  gearForm.augments = [...row.augments] as [number, number, number];
  gearForm.awakens = [...row.awakens] as [number, number, number, number, number];
}

async function applyGear() {
  if (!selected.value) return;
  if (!isTauri()) {
    store.pushToast("info", "设计预览", "写入只在桌面应用内生效。");
    return;
  }
  const body: EquipPatch = {
    level: gearForm.level,
    points: gearForm.points,
    health_regen: gearForm.health_regen,
    attack_increase: gearForm.attack_increase,
    affinity_increase: gearForm.affinity_increase,
    defense_increase: gearForm.defense_increase,
    slot_upgrade: gearForm.slot_upgrade,
    extra_slots: gearForm.extra_slots,
    pendant: gearForm.pendant,
    decos: gearForm.decos,
    augments: gearForm.augments,
    awakens: gearForm.awakens,
  };
  try {
    const row = await api.updateEquipment(slot.value, selected.value.index, body);
    await store.afterMutation(`${row.type_label} #${row.id} 已更新`);
    await loadGear();
    pick(row);
  } catch (e) {
    store.pushToast("error", "写入失败", String(e));
  }
}

const gearPages = computed(() => Math.max(1, Math.ceil((equip.value?.total ?? 0) / GEAR_PAGE)));
const gearPage = computed(() => Math.floor(gearOffset.value / GEAR_PAGE) + 1);

function gearGo(delta: number) {
  const next = gearOffset.value + delta * GEAR_PAGE;
  if (next < 0 || next >= (equip.value?.total ?? 0)) return;
  gearOffset.value = next;
  void loadGear();
}
</script>

<template>
  <div v-if="save && current" class="stack">
    <div class="switcher sf-enter" style="--i: 0">
      <button
        v-for="s in slots"
        :key="s.index"
        type="button"
        class="chip switcher__chip"
        :aria-pressed="s.index === slot"
        @click="store.selectSlot(s.index)"
      >
        <span class="num">No.{{ ordinal(s.index + 1) }}</span>
        <span>{{ s.name }}</span>
        <b>{{ s.empty ? "空" : `HR ${s.hunter_rank}` }}</b>
      </button>
      <span class="spacer" />
      <span class="eyebrow">// 改动先写入内存，再统一保存</span>
    </div>

    <HudPanel
      eyebrow="hunter"
      title="角色数值"
      :index="ordinal(slot + 1)"
      :tab-len="96"
      class="sf-enter"
      style="--i: 1"
    >
      <template #tools>
        <span v-if="dirtyCount" class="tag tag--signal">{{ dirtyCount }} 项未应用</span>
        <span v-else class="tag tag--line">无改动</span>
      </template>

      <div v-if="locked" class="notice notice--locked">
        <span class="notice__flag" aria-hidden="true" />
        <div class="notice__body">
          <b>装备区读不出来，装备编辑已关闭（角色数值仍可改）</b>
          <p>
            姓名、等级、金钱这些字段位于分区开头，能正常读取；但 {{ num(current.invalid_gear) }} 条装备与
            {{ num(current.invalid_items) }} 个物品 ID 超出词表，说明分区深处没有按标准方式解密。
            为避免写坏原文件，装备与物品写入已关闭 —— 角色数值仍可安全修改。
          </p>
        </div>
      </div>

      <div class="readouts profile__readouts">
        <Readout label="猎人等级" en="hunter rank"><CountUp :value="current.hunter_rank" /></Readout>
        <Readout label="大师等级" en="master rank"><CountUp :value="current.master_rank" /></Readout>
        <Readout label="金钱" en="zeni" unit="z"><CountUp :value="current.zeni" /></Readout>
        <Readout label="调查点数" en="research" unit="pts" tone="signal">
          <CountUp :value="current.research_points" />
        </Readout>
        <Readout label="游玩时长" en="play time">
          <span class="profile__small">{{ playtime(current.playtime_seconds) }}</span>
        </Readout>
      </div>

      <div class="form">
        <label class="field-label form__wide">
          <span>猎人名 · {{ nameBytes }} / 63 字节</span>
          <input v-model="form.name" class="input" maxlength="21" placeholder="留空会写入空名字" />
        </label>
        <label class="field-label">
          <span>随从名</span>
          <input v-model="form.palico_name" class="input" maxlength="21" />
        </label>
        <label class="field-label">
          <span>猎人等级 HR</span>
          <input v-model.number="form.hunter_rank" class="input" type="number" min="0" max="999" />
        </label>
        <label class="field-label">
          <span>大师等级 MR</span>
          <input v-model.number="form.master_rank" class="input" type="number" min="0" max="999" />
        </label>
        <label class="field-label">
          <span>金钱 Z</span>
          <input v-model.number="form.zeni" class="input" type="number" min="0" max="9999999" />
        </label>
        <label class="field-label">
          <span>调查点数</span>
          <input v-model.number="form.research_points" class="input" type="number" min="0" />
        </label>
        <label class="field-label">
          <span>HR 经验</span>
          <input v-model.number="form.hunter_rank_xp" class="input" type="number" min="0" />
        </label>
        <label class="field-label">
          <span>MR 经验</span>
          <input v-model.number="form.master_rank_xp" class="input" type="number" min="0" />
        </label>
        <label class="field-label">
          <span>游玩时长（秒）</span>
          <input v-model.number="form.playtime_seconds" class="input" type="number" min="0" />
        </label>
      </div>

      <div class="row form__actions">
        <button class="btn btn--primary" type="button" :disabled="dirtyCount === 0" @click="applyCharacter">
          应用修改
        </button>
        <button class="btn btn--ghost" type="button" :disabled="dirtyCount === 0" @click="syncForm">
          还原
        </button>
        <span class="eyebrow">// 名字上限 21 个汉字（63 字节），不能含换行</span>
      </div>
    </HudPanel>

    <HudPanel eyebrow="equipment" title="装备数值" :tab-len="72" class="sf-enter" style="--i: 2" flush>
      <template #tools>
        <span class="tag tag--line">
          已用 {{ num(equip?.used ?? 0) }} / 2,500
        </span>
      </template>

      <div class="gear__bar">
        <div class="cats">
          <button
            v-for="c in GEAR_CATS"
            :key="String(c.value)"
            type="button"
            class="chip"
            :aria-pressed="gearCategory === c.value"
            @click="gearCategory = c.value"
          >
            {{ c.label }}
          </button>
        </div>
        <label class="search__box gear__search">
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
            <circle cx="6.8" cy="6.8" r="4.6" stroke="currentColor" stroke-width="1.4" />
            <path d="M10.4 10.4L14 14" stroke="currentColor" stroke-width="1.4" />
          </svg>
          <input v-model="gearQuery" type="search" placeholder="按名称或 ID 搜索，例如 苍星太刀 / 93" autocomplete="off" />
        </label>
        <span class="spacer" />
        <span class="eyebrow">// page {{ pad(gearPage) }} / {{ pad(gearPages) }}</span>
        <button class="btn btn--ghost" type="button" :disabled="gearOffset === 0" @click="gearGo(-1)">上一页</button>
        <button
          class="btn btn--ghost"
          type="button"
          :disabled="gearOffset + GEAR_PAGE >= (equip?.total ?? 0)"
          @click="gearGo(1)"
        >
          下一页
        </button>
      </div>

      <div v-if="locked" class="empty gear__locked">
        <p class="empty__line">装备区域无法解析，列表与编辑器已停用。</p>
      </div>
      <div v-else class="gear__split">
        <div class="gear__list">
          <table class="tbl tbl--fixed">
            <colgroup>
              <col style="width: 48px" />
              <col style="width: 62px" />
              <col />
              <col style="width: 56px" />
              <col style="width: 46px" />
              <col style="width: 118px" />
              <col style="width: 52px" />
            </colgroup>
            <thead>
              <tr>
                <th>索引</th>
                <th>分类</th>
                <th>装备</th>
                <th class="t-r">等级</th>
                <th class="t-r">吸血</th>
                <th>装饰品</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="row in equip?.rows ?? []"
                :key="row.index"
                :data-active="selected?.index === row.index ? 'true' : 'false'"
              >
                <td class="t-mono">{{ pad(row.index, 3) }}</td>
                <td class="gear__type">{{ row.type_label }}</td>
                <td class="gear__name">
                  <b class="truncate">{{ row.name_chs || row.name_eng || "未知装备" }}</b>
                  <i>#{{ row.id }}</i>
                </td>
                <td class="t-r t-mono">{{ row.level }}</td>
                <td class="t-r t-mono">{{ row.health_regen || "—" }}</td>
                <td class="decos truncate">{{ row.deco_names.filter((n) => n !== "—").join(" / ") || "—" }}</td>
                <td>
                  <button class="btn btn--ghost btn--icon" type="button" @click="pick(row)">编辑</button>
                </td>
              </tr>
            </tbody>
          </table>

          <div v-if="!equipLoading && (equip?.rows.length ?? 0) === 0" class="empty gear__empty">
            <p class="empty__line">
              这个槽位没有匹配的装备记录。清空筛选，或换一个角色槽位。
            </p>
          </div>
          <div v-if="equipError" class="empty gear__empty">
            <p class="empty__line">{{ equipError }}</p>
          </div>
        </div>

        <aside class="gear__editor" :data-empty="selected ? 'false' : 'true'">
          <template v-if="selected">
            <div class="gear__head">
              <span class="eyebrow">// 编辑 {{ selected.category_label }} · {{ selected.type_label }}</span>
              <b class="truncate">{{ selected.name_chs || selected.name_eng || "未知装备" }}</b>
              <i class="gear__id">#{{ selected.id }} · 索引 {{ pad(selected.index, 3) }}</i>
            </div>

            <div class="form form--tight">
              <label class="field-label">
                <span>强化等级</span>
                <input v-model.number="gearForm.level" class="input" type="number" min="0" max="9999" />
              </label>
              <label class="field-label">
                <span>强化点数</span>
                <input v-model.number="gearForm.points" class="input" type="number" min="0" />
              </label>
              <label class="field-label">
                <span>吸血等级</span>
                <input v-model.number="gearForm.health_regen" class="input" type="number" min="0" max="255" />
              </label>
              <label class="field-label">
                <span>攻击强化</span>
                <input v-model.number="gearForm.attack_increase" class="input" type="number" min="0" max="255" />
              </label>
              <label class="field-label">
                <span>会心强化</span>
                <input v-model.number="gearForm.affinity_increase" class="input" type="number" min="0" max="255" />
              </label>
              <label class="field-label">
                <span>防御强化</span>
                <input v-model.number="gearForm.defense_increase" class="input" type="number" min="0" max="255" />
              </label>
              <label class="field-label">
                <span>插槽强化</span>
                <input v-model.number="gearForm.slot_upgrade" class="input" type="number" min="0" max="255" />
              </label>
              <label class="field-label">
                <span>额外插槽</span>
                <input v-model.number="gearForm.extra_slots" class="input" type="number" min="0" max="255" />
              </label>
            </div>

            <div class="gear__group">
              <span class="eyebrow">// 客制强化（3 格）</span>
              <div class="triple">
                <input
                  v-for="i in 3"
                  :key="'aug' + i"
                  v-model.number="gearForm.augments[i - 1]"
                  class="input"
                  type="number"
                  min="0"
                  :aria-label="`客制强化 ${i}`"
                />
              </div>
            </div>

            <div class="gear__group">
              <span class="eyebrow">// 装饰品槽（sgpa 索引，-1 为空）</span>
              <div class="triple">
                <input
                  v-for="i in 3"
                  :key="'deco' + i"
                  v-model.number="gearForm.decos[i - 1]"
                  class="input"
                  type="number"
                  min="-1"
                  :aria-label="`装饰品槽 ${i}`"
                />
              </div>
              <span class="gear__note">
                当前：{{ selected.deco_names.join(" / ") }}
              </span>
            </div>

            <div class="gear__group">
              <span class="eyebrow">// 觉醒值（冥灯武器，5 格）</span>
              <div class="quint">
                <input
                  v-for="i in 5"
                  :key="'awk' + i"
                  v-model.number="gearForm.awakens[i - 1]"
                  class="input"
                  type="number"
                  min="0"
                  :aria-label="`觉醒 ${i}`"
                />
              </div>
            </div>

            <div class="row gear__actions">
              <button class="btn btn--primary" type="button" @click="applyGear">写入装备</button>
              <button class="btn btn--ghost" type="button" @click="pick(selected)">还原</button>
            </div>
          </template>

          <div v-else class="empty gear__placeholder">
            <span class="eyebrow">// no selection</span>
            <p class="empty__line">
              在左侧列表点「编辑」选择一件装备，这里会出现它的等级、客制强化、吸血、装饰品槽与觉醒值。
            </p>
          </div>
        </aside>
      </div>
    </HudPanel>
  </div>
</template>

<style scoped>
.switcher {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.profile__readouts {
  grid-template-columns: repeat(5, minmax(0, 1fr));
}

.profile__small {
  font-size: 1.15rem;
  font-weight: 800;
}

.form {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 12px 16px;
  margin-top: 16px;
}

.form__wide {
  grid-column: span 2;
}

.form__actions {
  margin-top: 16px;
  padding-top: 14px;
  border-top: var(--rule-w) solid var(--rule);
}

.form--tight {
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 12px;
  margin-top: 12px;
}

.gear__bar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 12px 18px;
  border-bottom: var(--rule-w) solid var(--rule);
}

.gear__search {
  width: 220px;
  height: 32px;
}

.gear__split {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(320px, 1fr);
  min-height: 0;
}

.gear__list {
  min-width: 0;
  border-right: var(--rule-w) solid var(--rule);
  max-height: 560px;
  overflow: auto;
}

.gear__editor {
  padding: 16px 18px 18px;
  min-width: 0;
  overflow: auto;
  max-height: 560px;
}

.gear__head {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-bottom: 10px;
  border-bottom: var(--rule-w) solid var(--rule);
}

.gear__head b {
  font-family: var(--font-ui);
  font-size: var(--fs-h2);
  font-weight: 700;
}

.gear__id {
  font-style: normal;
  font-family: var(--font-mono);
  font-size: var(--fs-field);
  color: var(--ink-3);
}

.gear__type {
  white-space: nowrap;
  color: var(--ink-2);
}

.gear__name {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.gear__name b {
  min-width: 0;
  font-weight: 700;
  color: var(--ink);
}

.gear__name i {
  flex: 0 0 auto;
  font-style: normal;
  font-family: var(--font-mono);
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.tbl tbody tr[data-active="true"] {
  background: color-mix(in srgb, var(--ink) 9%, transparent);
  box-shadow: inset var(--strip-w) 0 0 var(--signal);
}

.decos {
  font-size: var(--fs-field);
  color: var(--ink-2);
}

.gear__group {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.triple,
.quint {
  display: grid;
  gap: 6px;
}

.triple {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.quint {
  grid-template-columns: repeat(5, minmax(0, 1fr));
}

.gear__note {
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.gear__actions {
  margin-top: 16px;
  padding-top: 12px;
  border-top: var(--rule-w) solid var(--rule);
}

.gear__locked {
  padding: 26px 20px;
}

.gear__empty,
.gear__placeholder {
  padding: 28px 18px;
}

@media (max-width: 1320px) {
  .form {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .profile__readouts {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .gear__split {
    grid-template-columns: minmax(0, 1fr);
  }

  .gear__list {
    border-right: 0;
    border-bottom: var(--rule-w) solid var(--rule);
    max-height: 420px;
  }
}
</style>
