<script setup lang="ts">
/** Number that arrives by counting, not by fading. Real values only. */
import { onBeforeUnmount, onMounted, ref, watch } from "vue";

const props = withDefaults(
  defineProps<{
    value: number;
    duration?: number;
    format?: (n: number) => string;
  }>(),
  { duration: 620, format: (n: number) => new Intl.NumberFormat("en-US").format(n) },
);

const shown = ref(props.format(0));
let raf = 0;

const reduced = () =>
  typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

function run(from: number, to: number) {
  cancelAnimationFrame(raf);
  if (reduced() || from === to) {
    shown.value = props.format(to);
    return;
  }
  const start = performance.now();
  const tick = (now: number) => {
    const t = Math.min(1, (now - start) / props.duration);
    const eased = 1 - Math.pow(1 - t, 3);
    shown.value = props.format(Math.round(from + (to - from) * eased));
    if (t < 1) raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
}

let last = 0;
onMounted(() => run(0, props.value));
watch(
  () => props.value,
  (next) => {
    run(last, next);
    last = next;
  },
);
onBeforeUnmount(() => cancelAnimationFrame(raf));
</script>

<template>
  <span class="count num">{{ shown }}</span>
</template>
