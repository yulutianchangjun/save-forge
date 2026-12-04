<script setup lang="ts">
import { store } from "../lib/store";
</script>

<template>
  <div class="toasts" aria-live="polite">
    <div v-for="t in store.state.toasts" :key="t.id" class="toast" :data-tone="t.tone">
      <span class="toast__bar" aria-hidden="true" />
      <div class="toast__text">
        <b>{{ t.title }}</b>
        {{ t.text }}
      </div>
    </div>
  </div>
</template>
