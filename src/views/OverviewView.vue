<script setup lang="ts">
import { computed, ref, watch } from "vue";

import HudPanel from "../components/HudPanel.vue";
import Readout from "../components/Readout.vue";
import MeterBar from "../components/MeterBar.vue";
import CountUp from "../components/CountUp.vue";
import { store } from "../lib/store";
import { bytes, num, ordinal, offset, playtime, timestamp } from "../lib/format";
import { IS_RELEASE } from "../lib/edition";
import type { SlotSummary } from "../lib/types";

const save = computed(() => store.state.summary);
const core = computed(() => store.state.core);

const focused = ref(0);

watch(
  () => save.value?.last_active_slot,
  (slot) => {
    if (typeof slot === "number") focused.value = slot;
  },
  { immediate: true },
);

const slots = computed<SlotSummary[]>(() => save.value?.slots ?? []);
const slot = computed<SlotSummary | undefined>(() => slots.value[focused.value] ?? slots.value[0]);

const regionRows = computed(() =>
  (save.value?.crypt.regions ?? []).map((r) => ({
    ...r,
    label: r.slot === 3 ? "SECTION 0" : `SLOT ${r.slot}`,
    name: r.slot === 3 ? "按键与全局" : ["槽位一", "槽位二", "槽位三"][r.slot] ?? "—",
  })),
);

const allOk = computed(() => save.value?.header.hash_ok ?? false);

const areaLabel: Record<string, string> = {
  pouch_items: "随身道具",
  pouch_ammo: "随身弹药",
  box_items: "道具箱",
  box_ammo: "弹药箱",
  box_materials: "素材箱",
  box_decorations: "装饰品箱",
};

const regionName: Record<number, string> = {
  0: "森林",
  1: "荒漠",
  2: "珊瑚",
  3: "瘴气",
  4: "火山",
  5: "冰雪",
  6: "熔岩",
  7: "—",
};
</script>

<template>
  <div v-if="save && slot" class="stack">
    <!-- hero: the active hunter, read as one record -->
    <HudPanel
      eyebrow="save file"
      :title="slot.empty ? '空槽位' : slot.name"
      :tone="'ink'"
      :tab-len="96"
      :index="ordinal(slot.index + 1)"
      class="sf-enter"
      style="--i: 0"
    >
      <template #tools>
        <span v-if="save.dirty" class="tag tag--signal">未保存</span>
        <span class="tag" :class="allOk ? 'tag--signal' : 'tag--line'">{{ allOk ? "INTEGRITY OK" : "CHECK" }}</span>
        <span v-if="slot.active" class="tag">当前槽位</span>
        <span v-else class="tag tag--line">非活动槽位</span>
      </template>

      <div class="hero">
        <div class="hero__meta">
          <div class="field">
            <span class="field__k">文件</span>
            <span class="field__v">{{ save.file.file_name }} <span class="sep">│</span>
              {{ bytes(save.file.size_bytes) }} <span class="sep">│</span>
              {{ timestamp(save.file.modified_ms) }}</span>
          </div>
          <div class="field">
            <span class="field__k">STEAM ID</span>
            <span class="field__v">{{ save.header.steam_id }}</span>
          </div>
          <div class="field">
            <span class="field__k">账号 ID</span>
            <span class="field__v">
              {{ num(save.header.account_id) }}
              <span class="sep">│</span>
              <em v-if="!IS_RELEASE">{{ save.header.steam_id_hex }}</em>
            </span>
          </div>
          <div class="field">
            <span class="field__k">随从</span>
            <span class="field__v">{{ slot.palico_name || "—" }}</span>
          </div>
        </div>

        <div class="readouts hero__readouts">
          <Readout label="猎人等级" en="hunter rank" :tone="'plain'">
            <CountUp :value="slot.hunter_rank" />
          </Readout>
          <Readout label="大师等级" en="master rank">
            <CountUp :value="slot.master_rank" />
          </Readout>
          <Readout label="金钱" en="zeni" unit="z">
            <CountUp :value="slot.zeni" />
          </Readout>
          <Readout label="调查点数" en="research" unit="pts" tone="signal">
            <CountUp :value="slot.research_points" />
          </Readout>
        </div>
      </div>
    </HudPanel>

    <div class="split" :class="{ 'split--single': IS_RELEASE }">
      <!-- slot records -->
      <HudPanel eyebrow="hunter slots" title="角色槽位" :tab-len="72" class="sf-enter" style="--i: 1">
        <template #tools>
          <span class="eyebrow">{{ slots.filter((s) => !s.empty).length }} / 3 已使用</span>
        </template>

        <ul class="records">
          <li v-for="s in slots" :key="s.index">
            <button
              type="button"
              class="record"
              :aria-current="s.index === focused ? 'true' : undefined"
              @click="focused = s.index"
            >
              <span class="record__no num">No.{{ ordinal(s.index + 1) }}</span>
              <span class="record__name">
                <b>{{ s.name }}</b>
                <i>{{ s.empty ? "未创建角色" : s.palico_name || "无随从" }}</i>
              </span>
              <span class="record__stat num">
                HR&nbsp;{{ s.empty ? "—" : s.hunter_rank }}
                <span class="sep">│</span>
                MR&nbsp;{{ s.empty ? "—" : s.master_rank }}
              </span>
              <span class="record__time num">{{ playtime(s.playtime_seconds) }}</span>
              <span v-if="s.active" class="tag tag--signal">当前</span>
              <span v-else-if="s.empty" class="tag tag--dashed">空</span>
              <span v-else class="tag tag--line">备用</span>
            </button>
          </li>
        </ul>

        <template #foot>
          <span class="eyebrow">// switch target</span>
          <span class="eyebrow">切换槽位仅改变当前查看对象</span>
        </template>
      </HudPanel>

      <!-- integrity: codec diagnostics, development builds only -->
      <HudPanel
        v-if="!IS_RELEASE"
        eyebrow="integrity"
        title="完整性校验"
        :tab-len="72"
        class="sf-enter"
        style="--i: 2"
      >
        <template #tools>
          <span class="tag" :class="allOk ? 'tag--signal' : 'tag--line'">
            {{ allOk ? "SHA-1 PASS" : "SHA-1 FAIL" }}
          </span>
          <span class="tag tag--line">分区块原样保留</span>
        </template>

        <div class="fields">
          <div class="field">
            <span class="field__k">SHA-1 @0x0C</span>
            <span class="field__v">
              <span class="hash">{{ save.header.hash_hex }}</span>
            </span>
          </div>
        </div>

        <table class="tbl regiontbl">
          <thead>
            <tr>
              <th>分区</th>
              <th>偏移</th>
              <th>载荷长度</th>
              <th>校验块</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in regionRows" :key="r.slot">
              <td>
                <span class="mono">{{ r.label }}</span>
                <span class="regiontbl__name">{{ r.name }}</span>
              </td>
              <td class="t-mono">{{ offset(r.offset) }}</td>
              <td class="t-mono">{{ num(r.length) }}</td>
              <td>
                <span class="tag tag--ok">原样保留</span>
              </td>
            </tr>
          </tbody>
        </table>

        <div class="notice notice--gap">
          <span class="notice__flag" aria-hidden="true" />
          <div class="notice__body">
            <b>写入只动被编辑过的那几个字节</b>
            <p>
              游戏只校验 0x0C 的 SHA-1。分区尾部那 0x200 字节是密钥种子，游戏自己写出的存档里
              它本来就不等于「由明文重算」的结果，所以内核写入时<b>原样保留</b>，只重算摘要。
              实测：改动一个物品数量后，整个文件只有 {{ 40 }} 个字节发生变化 ——
              摘要 20 字节 + 那个物品所在的 16 字节分组。
            </p>
          </div>
        </div>
      </HudPanel>
    </div>

    <div class="grid-2">
      <HudPanel eyebrow="fingerprint" title="文件指纹" :tab-len="64" class="sf-enter" style="--i: 3">
        <div class="fields">
          <div class="field">
            <span class="field__k">加密 SHA-1</span>
            <span class="field__v"><span class="hash">{{ save.file.sha1 }}</span></span>
          </div>
          <div class="field">
            <span class="field__k">魔数</span>
            <span class="field__v">
              0x{{ save.header.magic.toString(16).toUpperCase().padStart(8, "0") }}
              <span class="sep">│</span>
              data_size {{ num(save.header.data_size) }}
            </span>
          </div>
          <div class="field">
            <span class="field__k">路径</span>
            <span class="field__v"><em>{{ save.file.path }}</em></span>
          </div>
          <div class="field">
            <span class="field__k">加密分区</span>
            <span class="field__v">
              {{ core?.regions.length ?? 4 }} 段 AES-128
              <span class="sep">│</span>
              Blowfish-ECB
              <span class="sep">│</span>
              32-bit swap
            </span>
          </div>
        </div>
      </HudPanel>

      <HudPanel eyebrow="dictionary" title="静态数据字典" :tab-len="64" class="sf-enter" style="--i: 4">
        <template #tools>
          <span class="tag tag--line">{{ save.dictionary.flags_loaded ? "FLAGS OK" : "NO FLAGS" }}</span>
        </template>
        <div class="dict">
          <div class="dict__cats">
            <MeterBar
              v-for="c in core?.categories ?? []"
              :key="c.category"
              :label="c.label"
              :used="c.obtainable"
              :total="c.total"
              :format="(u, t) => `${num(u)} / ${num(t)}`"
            />
          </div>
          <div class="dict__nums">
            <div class="dict__num">
              <span class="num">{{ num(save.dictionary.item_count) }}</span>
              <i>物品词条</i>
            </div>
            <div class="dict__num">
              <span class="num">{{ num(save.dictionary.deco_count) }}</span>
              <i>装饰品索引</i>
            </div>
          </div>
        </div>
      </HudPanel>
    </div>

    <!-- area + guiding lands of the focused slot -->
    <div class="grid-2">
      <HudPanel eyebrow="storage" title="箱容量占用" :tab-len="64" class="sf-enter" style="--i: 5">
        <div class="areas">
          <MeterBar
            v-for="a in slot.areas"
            :key="a.key"
            :label="areaLabel[a.key] ?? a.key"
            :used="a.used"
            :total="a.total"
            :tone="a.used === a.total && a.total > 0 ? 'signal' : 'plain'"
            :format="(u, t) => `${num(u)} / ${num(t)}`"
          />
        </div>
        <template #foot>
          <span class="eyebrow">装备栏使用</span>
          <span class="num">{{ num(slot.equipment_used) }} / 2,500</span>
        </template>
      </HudPanel>

      <HudPanel eyebrow="guiding lands" title="聚魔之地" :tab-len="64" class="sf-enter" style="--i: 6">
        <template #tools>
          <span class="tag" :class="slot.guiding_lands.total_level >= 390000 ? 'tag--signal' : 'tag--line'">
            总等级 {{ num(slot.guiding_lands.total_level) }}
          </span>
        </template>

        <div class="gl">
          <div
            v-for="(level, i) in slot.guiding_lands.region_levels"
            :key="i"
            class="gl__cell"
            :data-locked="slot.guiding_lands.unlocked[i] ? 'false' : 'true'"
          >
            <span class="gl__name">{{ regionName[i] }}</span>
            <span class="gl__num num">{{ level > 0 ? num(level) : "—" }}</span>
          </div>
        </div>

        <div v-if="slot.guiding_lands.analyses.length" class="gl__analyses">
          <span class="eyebrow">// 研究报告</span>
          <div class="gl__row" v-for="(a, i) in slot.guiding_lands.analyses" :key="i">
            <span class="num gl__idx">{{ ordinal(i + 1) }}</span>
            <span class="gl__mon">{{ a.monster ?? "未登记" }}</span>
            <span class="num gl__lv">Lv.{{ a.level }}</span>
          </div>
        </div>
        <div v-else class="empty">
          <p class="empty__line">这个槽位还没有聚魔之地的调查记录，解锁后此处会列出各区域等级与研究报告。</p>
        </div>
      </HudPanel>
    </div>
  </div>
</template>

<style scoped>
.hash {
  overflow-wrap: anywhere;
  font-variant-numeric: tabular-nums;
}

.hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
  gap: 24px;
  align-items: start;
}

.hero__meta {
  min-width: 0;
}

.hero__readouts {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.records {
  display: flex;
  flex-direction: column;
}

.records li + li {
  border-top: var(--rule-w) solid var(--rule);
}

.record {
  position: relative;
  display: grid;
  grid-template-columns: 74px minmax(0, 1fr) auto 96px auto;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 11px 10px 11px 12px;
  text-align: left;
  transition: background-color var(--t-press) linear, transform var(--t-row) var(--snap);
}

.record::before {
  content: "";
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: var(--strip-w);
  background: transparent;
  transition: background-color var(--t-press) linear;
}

.record:hover {
  background: color-mix(in srgb, var(--ink) 5%, transparent);
  transform: translateX(4px);
}

.record:hover::before {
  background: var(--trace);
}

.record[aria-current="true"] {
  background: color-mix(in srgb, var(--ink) 7%, transparent);
}

.record[aria-current="true"]::before {
  background: var(--signal);
}

.record__no {
  font-size: var(--fs-field);
  font-weight: 700;
  letter-spacing: 0.06em;
  color: var(--ink-3);
}

.record__name {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.record__name b {
  font-size: 1rem;
  font-weight: 700;
  font-family: var(--font-ui);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.record__name i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.record__stat,
.record__time {
  font-size: var(--fs-field);
  color: var(--ink-2);
  white-space: nowrap;
}

.regiontbl {
  margin-top: 10px;
}

.regiontbl__name {
  margin-left: 8px;
  font-size: var(--fs-field);
  color: var(--ink-3);
}

.regiontbl th,
.regiontbl td {
  white-space: nowrap;
}

@media (max-width: 1320px) {
  .regiontbl__name {
    display: none;
  }
}

.notice--gap {
  margin-top: 12px;
}

.dict {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 108px;
  gap: 20px;
}

.dict__cats {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.dict__nums {
  display: flex;
  flex-direction: column;
  gap: 1px;
  background: var(--rule);
  border: var(--rule-w) solid var(--rule);
  align-self: start;
}

.dict__num {
  display: flex;
  flex-direction: column;
  padding: 8px 10px;
  background: var(--panel);
}

.dict__num span {
  font-size: 1.2rem;
  font-weight: 800;
  line-height: 1.15;
}

.dict__num i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.areas {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px 24px;
}

.gl {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 1px;
  background: var(--rule);
  border: var(--rule-w) solid var(--rule);
}

.gl__cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 9px 10px;
  background: var(--panel);
}

.gl__cell[data-locked="true"] {
  background-image: repeating-linear-gradient(
    -45deg,
    transparent 0 5px,
    color-mix(in srgb, var(--ink) 8%, transparent) 5px 6.5px
  );
}

.gl__name {
  font-size: var(--fs-micro);
  letter-spacing: 0.08em;
  color: var(--ink-3);
}

.gl__num {
  font-size: 1.02rem;
  font-weight: 800;
  line-height: 1.1;
}

.gl__analyses {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
}

.gl__row {
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr) 54px;
  gap: 10px;
  align-items: baseline;
  padding: 5px 0;
  border-bottom: var(--rule-w) solid var(--rule);
  font-size: var(--fs-ui);
}

.gl__idx {
  font-size: var(--fs-field);
  color: var(--ink-3);
}

.gl__mon {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gl__lv {
  text-align: right;
  font-size: var(--fs-field);
  color: var(--ink-2);
}

@media (max-width: 1240px) {
  .record {
    grid-template-columns: 62px minmax(0, 1fr) auto auto;
  }

  .record__time {
    display: none;
  }
}

@media (max-width: 1080px) {
  .hash {
  overflow-wrap: anywhere;
  font-variant-numeric: tabular-nums;
}

.hero {
    grid-template-columns: minmax(0, 1fr);
  }

  .record {
    grid-template-columns: 62px minmax(0, 1fr) auto;
  }

  .record__stat {
    display: none;
  }
}
</style>
