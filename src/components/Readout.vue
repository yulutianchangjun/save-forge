<script setup lang="ts">
/**
 * A single figure. `signal` fills it yellow — use it for the one number the
 * viewer should act on, never for decoration.
 */
withDefaults(
  defineProps<{
    label: string;
    en?: string;
    unit?: string;
    tone?: "plain" | "signal";
  }>(),
  { en: "", unit: "", tone: "plain" },
);
</script>

<template>
  <div class="readout" :data-tone="tone === 'signal' ? 'signal' : undefined">
    <span class="readout__label">
      {{ en || label }}
    </span>
    <span class="readout__value">
      <slot />
      <small v-if="unit">{{ unit }}</small>
    </span>
    <span v-if="en" class="readout__cn">{{ label }}</span>
  </div>
</template>

<style scoped>
.readout__cn {
  font-size: var(--fs-field);
  color: var(--ink-2);
  line-height: 1.2;
}

.readout[data-tone="signal"] .readout__cn {
  color: var(--on-signal);
  opacity: 0.72;
}
</style>
