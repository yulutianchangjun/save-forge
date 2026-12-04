<script setup lang="ts">
import { computed } from "vue";

import { store, NAV } from "../lib/store";
import { isTauri } from "../lib/api";
import { num, ordinal } from "../lib/format";

const save = computed(() => store.state.summary);
const core = computed(() => store.state.core);
const harness = computed(() => !isTauri() && import.meta.env.DEV);
const current = computed(() => NAV.find((n) => n.id === store.state.view));
const hashOk = computed(() => save.value?.header.hash_ok ?? false);
</script>

<template>
  <aside class="rail">
    <div class="rail__group">
      <span class="eyebrow">// sections</span>
    </div>

    <nav class="rail__list" aria-label="主导航">
      <button
        v-for="(entry, i) in NAV"
        :key="entry.id"
        type="button"
        class="rail__item"
        :aria-current="store.state.view === entry.id ? 'page' : undefined"
        :data-pending="entry.pending ? 'true' : 'false'"
        @click="store.setView(entry.id)"
      >
        <span class="rail__num">{{ ordinal(i) }}</span>
        <span class="rail__label">
          <b>{{ entry.label }}</b>
          <i>{{ entry.en }}</i>
        </span>
        <span v-if="entry.pending" class="rail__flag">待接</span>
      </button>
    </nav>

    <div v-if="save" class="rail__group">
      <span class="eyebrow">// session</span>
      <div class="rail__stats">
        <div class="rail__stat">
          <span class="num">{{ num(save.dictionary.item_count) }}</span>
          <i>物品词条</i>
        </div>
        <div class="rail__stat">
          <span class="num">{{ num(save.dictionary.deco_count) }}</span>
          <i>装饰品</i>
        </div>
      </div>
    </div>

    <div class="rail__foot">
      <span class="eyebrow">// integrity</span>
      <div class="rail__badge" :data-ok="hashOk ? 'true' : 'false'">
        <span>{{ hashOk ? "SHA-1 一致" : "SHA-1 异常" }}</span>
        <span class="num">{{ save ? save.crypt.regions.length : 4 }} 区</span>
      </div>
      <div class="rail__version">
        <span>CORE {{ core?.version ?? "—" }}</span>
        <span v-if="harness" class="rail__harness">SANDBOX</span>
      </div>
      <span class="rail__where">{{ current?.en ?? "" }}</span>
    </div>
  </aside>
</template>

<style scoped>
.rail__stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1px;
  margin-top: 8px;
  background: var(--rule);
  border: var(--rule-w) solid var(--rule);
}

.rail__stat {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 7px 8px;
  background: var(--panel);
}

.rail__stat span {
  font-size: 0.95rem;
  font-weight: 800;
  line-height: 1.1;
}

.rail__stat i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
  letter-spacing: 0.04em;
}

.rail__badge {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 8px;
  border: var(--rule-w) solid var(--rule);
  font-family: var(--font-ui);
  font-size: var(--fs-field);
  font-weight: 700;
  letter-spacing: 0.06em;
  color: var(--ink-2);
}

.rail__badge[data-ok="true"] {
  border-color: var(--ink);
  color: var(--ink);
}

.rail__version {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-family: var(--font-ui);
  font-size: var(--fs-micro);
  letter-spacing: 0.12em;
  color: var(--ink-3);
}

.rail__harness {
  background: var(--signal);
  color: var(--on-signal);
  padding: 1px 4px;
  font-weight: 700;
}

.rail__where {
  font-family: var(--font-ui);
  font-size: var(--fs-micro);
  letter-spacing: 0.16em;
  text-transform: uppercase;
  color: var(--ink-3);
  border-top: var(--rule-w) solid var(--rule);
  padding-top: 6px;
}
</style>
