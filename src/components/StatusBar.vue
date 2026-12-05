<script setup lang="ts">
import { computed } from "vue";

import { store } from "../lib/store";
import { isTauri } from "../lib/api";
import { bytes, num } from "../lib/format";
import { IS_RELEASE } from "../lib/edition";

const save = computed(() => store.state.summary);
const core = computed(() => store.state.core);
const hashOk = computed(() => save.value?.header.hash_ok ?? false);
const harness = computed(() => !isTauri() && import.meta.env.DEV);
</script>

<template>
  <footer class="statusbar">
    <!-- 正式版只保留文件大小与状态；SHA-1 / 分区块等留给开发版排查。 -->
    <div v-if="!IS_RELEASE" class="statusbar__cell">
      <span class="statusbar__dot" :data-ok="hashOk ? 'true' : 'false'" />
      <b>{{ save ? (hashOk ? "SHA-1 OK" : "SHA-1 FAIL") : "IDLE" }}</b>
    </div>
    <div class="statusbar__cell">
      FILE <b>{{ save ? bytes(save.file.size_bytes) : "—" }}</b>
    </div>
    <div v-if="!IS_RELEASE" class="statusbar__cell">
      IMAGE <b>{{ core ? bytes(core.save_size) : "—" }}</b>
    </div>
    <div v-if="!IS_RELEASE" class="statusbar__cell">
      DICT <b>{{ save ? num(save.dictionary.item_count) : "—" }}</b>
      DECO <b>{{ save ? num(save.dictionary.deco_count) : "—" }}</b>
    </div>
    <div v-if="!IS_RELEASE" class="statusbar__cell">
      HASH@<b>{{ core ? `0x${core.hash_offset.toString(16).toUpperCase()}` : "0x0C" }}</b>
      BLOCKS <b>{{ core?.regions.length ?? 4 }}</b>
    </div>
    <div class="statusbar__cell">
      <span v-if="harness">SANDBOX FIXTURE</span>
      <span v-else-if="store.state.busy">{{ store.state.busy }}</span>
      <span v-else-if="save && save.dirty" class="statusbar__dirty">UNSAVED EDITS</span>
      <span v-else>{{ save ? "READY" : "AWAITING SAVE" }}</span>
    </div>
  </footer>
</template>
