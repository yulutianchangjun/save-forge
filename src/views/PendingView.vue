<script setup lang="ts">
/**
 * 聚魔之地：结构已经解析完毕，写入交互等你指定规则后再接。
 * 这里把"已就绪 / 待你指定"讲清楚，而不是摆一个假表单。
 */
import { computed } from "vue";

import HudPanel from "../components/HudPanel.vue";
import MeterBar from "../components/MeterBar.vue";
import { store } from "../lib/store";
import { num } from "../lib/format";

const slot = computed(() => store.state.summary?.slots[store.state.slot] ?? null);

const REGIONS = [
  "森林地带",
  "大蚁塚荒地",
  "陆珊瑚台地",
  "瘴气之谷",
  "龙结晶之地",
  "冻土地带",
  "—",
  "—",
];
</script>

<template>
  <div v-if="slot" class="stack">
    <HudPanel eyebrow="guiding lands" title="聚魔之地" :tab-len="96" class="sf-enter" style="--i: 0">
      <template #tools>
        <span class="tag tag--dashed">写入待接入</span>
        <span class="tag tag--line">总等级 {{ num(slot.guiding_lands.total_level) }}</span>
      </template>

      <div class="gl">
        <div
          v-for="(level, i) in slot.guiding_lands.region_levels"
          :key="i"
          class="gl__cell"
          :data-locked="slot.guiding_lands.unlocked[i] ? 'false' : 'true'"
        >
          <span class="gl__name">{{ REGIONS[i] }}</span>
          <span class="gl__num num">{{ level > 0 ? num(level) : "—" }}</span>
          <MeterBar
            label="单带上限"
            :used="level"
            :total="65000"
            :format="() => `${Math.round((level / 65000) * 100)}%`"
          />
        </div>
      </div>

      <div class="pending">
        <div class="pending__cell">
          <span class="eyebrow">// 已就绪</span>
          <p>8 个分带的等级、解锁标记、总等级，以及 8 条研究报告（怪物索引 + 等级）都已解析。</p>
        </div>
        <div class="pending__cell">
          <span class="eyebrow">// 待你指定</span>
          <p>
            单带是否固定 65,000 上限；是否放开 390,000 总等级；调高等级时是否同步研究报告的怪物条目。
            规则确定后这里直接变成可编辑的分带滑杆。
          </p>
        </div>
      </div>

      <div class="row pending__actions">
        <button class="btn btn--ghost" type="button" @click="store.setView('hunter')">先去改角色与装备</button>
        <button class="btn btn--ghost" type="button" @click="store.setView('service')">查看校验状态</button>
      </div>
    </HudPanel>

    <HudPanel eyebrow="analyses" title="研究报告" :tab-len="64" flush class="sf-enter" style="--i: 1">
      <table class="tbl">
        <thead>
          <tr>
            <th style="width: 64px">序号</th>
            <th>怪物</th>
            <th class="t-r" style="width: 90px">索引</th>
            <th class="t-r" style="width: 80px">等级</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(a, i) in slot.guiding_lands.analyses" :key="i">
            <td class="t-mono">{{ String(i + 1).padStart(2, "0") }}</td>
            <td>{{ a.monster ?? "未登记" }}</td>
            <td class="t-r t-mono">{{ a.monster_index }}</td>
            <td class="t-r t-mono">{{ a.level }}</td>
          </tr>
        </tbody>
      </table>
      <div v-if="!slot.guiding_lands.analyses.length" class="empty pending__empty">
        <p class="empty__line">这个槽位还没有聚魔之地的调查记录。</p>
      </div>
    </HudPanel>
  </div>
</template>

<style scoped>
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
  gap: 6px;
  padding: 10px 12px 12px;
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
  font-size: var(--fs-field);
  color: var(--ink-2);
}

.gl__num {
  font-size: 1.05rem;
  font-weight: 800;
  line-height: 1.1;
}

.pending {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 1px;
  margin-top: 16px;
  background: var(--rule);
  border: var(--rule-w) solid var(--rule);
}

.pending__cell {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 13px 15px;
  background: var(--panel-2);
}

.pending__cell p {
  font-size: var(--fs-ui);
  line-height: 1.7;
  color: var(--ink-2);
}

.pending__actions {
  margin-top: 14px;
  padding-top: 12px;
  border-top: var(--rule-w) solid var(--rule);
}

.pending__empty {
  padding: 24px 18px;
}

@media (max-width: 1180px) {
  .gl {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .pending {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
