<script setup lang="ts">
/** Thin capacity bar. Track is a quiet chip fill, value is ink (or signal). */
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    label: string;
    used: number;
    total: number;
    tone?: "plain" | "signal";
    format?: (used: number, total: number) => string;
  }>(),
  { tone: "plain", format: (u: number, t: number) => `${u} / ${t}` },
);

const pct = computed(() => {
  if (!props.total) return 0;
  return Math.max(0, Math.min(100, (props.used / props.total) * 100));
});
</script>

<template>
  <div class="meter" :data-tone="tone === 'signal' ? 'signal' : undefined">
    <div class="meter__top">
      <span class="meter__label">{{ label }}</span>
      <span class="meter__val">{{ format(used, total) }}</span>
    </div>
    <div class="meter__track" role="img" :aria-label="`${label} ${format(used, total)}`">
      <div class="meter__fill" :style="{ width: pct + '%' }" />
    </div>
  </div>
</template>
