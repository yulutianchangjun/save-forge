<script setup lang="ts">
/**
 * The console's container. Square corners (containers are not pressable);
 * a heavy ink tab sits on the top edge, and the optional signal tone marks
 * the current item.
 */
withDefaults(
  defineProps<{
    eyebrow: string;
    title: string;
    tone?: "ink" | "signal" | "quiet";
    tabLen?: number;
    flush?: boolean;
    index?: string;
  }>(),
  { tone: "ink", tabLen: 68, flush: false, index: "" },
);
</script>

<template>
  <section class="panel" :data-tone="tone" :style="{ '--panel-tab-len': tabLen + 'px' }">
    <header class="panel__head">
      <div class="panel__id">
        <span v-if="index" class="panel__index num">{{ index }}</span>
        <div class="panel__title">
          <span>// {{ eyebrow }}</span>
          <b>{{ title }}</b>
        </div>
      </div>
      <div class="panel__tools">
        <slot name="tools" />
      </div>
    </header>
    <div class="panel__body" :class="{ 'panel__body--flush': flush }">
      <slot />
    </div>
    <footer v-if="$slots.foot" class="panel__foot">
      <slot name="foot" />
    </footer>
  </section>
</template>

<style scoped>
.panel__index {
  font-family: var(--font-ui);
  font-size: var(--fs-field);
  font-weight: 700;
  font-stretch: 125%;
  letter-spacing: 0.08em;
  color: var(--ink-3);
  padding-top: 3px;
}
</style>
