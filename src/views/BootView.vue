<script setup lang="ts">
import { computed } from "vue";

import { store } from "../lib/store";
import { bytes, num, timestamp } from "../lib/format";
import { isTauri } from "../lib/api";

const core = computed(() => store.state.core);
const candidates = computed(() => store.state.candidates);
const scanning = computed(() => store.state.scanning);
const harness = computed(() => !isTauri());

function open(path: string) {
  void store.openPath(path);
}

function rescan() {
  void store.scan();
}

function browse() {
  void store.openViaDialog();
}
</script>

<template>
  <div class="boot">
    <div class="boot__main">
      <div class="boot__frame">
        <div class="boot__inner sf-enter" style="--i: 0">
          <span class="eyebrow">// offline save editor · iceborne</span>

          <h1 class="boot__mark">
            <b>SAVE</b>
            <span>FORGE</span>
          </h1>

          <p class="boot__lede">
            面向 PC / Steam 版《怪物猎人：世界（冰原）》的离线存档工作台。文件在本地解密、解析与重算校验，
            全程不联网。前端只显示结构化结果，原始密文不会离开 Rust 内核。
          </p>

          <div class="boot__cta">
            <button class="btn btn--primary btn--lg" type="button" @click="browse">
              <span>手动选择存档</span>
              <span class="btn__kbd">CTRL O</span>
            </button>
            <span class="boot__hint">或将 SAVEDATA1000 拖入窗口</span>
          </div>


          <div class="boot__facts">
            <div class="boot__fact">
              <span class="eyebrow">payload</span>
              <span class="num">{{ core ? num(core.save_size) : "—" }}</span>
              <i>解密后字节数</i>
            </div>
            <div class="boot__fact">
              <span class="eyebrow">dictionary</span>
              <span class="num">{{ core ? num(core.item_count) : "—" }}</span>
              <i>物品词条</i>
            </div>
            <div class="boot__fact">
              <span class="eyebrow">regions</span>
              <span class="num">{{ core?.regions.length ?? 4 }}</span>
              <i>AES 加密分区</i>
            </div>
            <div class="boot__fact">
              <span class="eyebrow">hash</span>
              <span class="num">0x0C</span>
              <i>SHA-1 校验位</i>
            </div>
          </div>
        </div>
      </div>
    </div>

    <aside class="boot__side">
      <div class="detect sf-enter" style="--i: 1">
        <div class="detect__head">
          <div class="panel__title">
            <span>// detected saves</span>
            <b>检测到的存档</b>
          </div>
          <button class="btn btn--ghost btn--icon" type="button" :disabled="scanning || harness" @click="rescan">
            {{ scanning ? "扫描中…" : "重新扫描" }}
          </button>
        </div>

        <div v-if="candidates.length" class="detect__list">
          <button
            v-for="c in candidates"
            :key="c.path"
            type="button"
            class="detect__row"
            @click="() => open(c.path)"
          >
            <span class="detect__idx num">{{ String(c.account_id).slice(-4) }}</span>
            <span class="detect__body">
              <b>{{ c.names.join(" / ") }}</b>
              <i class="truncate">{{ c.path }}</i>
            </span>
            <span class="detect__meta num">
              {{ bytes(c.size) }}
              <em>{{ timestamp(c.modified_ms) }}</em>
            </span>
            <span class="tag" :class="c.hash_ok ? 'tag--ok' : 'tag--line'">
              {{ c.hash_ok ? "SHA-1 一致" : "摘要异常" }}
            </span>
            <span class="detect__go" aria-hidden="true">→</span>
          </button>
        </div>

        <div v-else class="detect__empty">
          <p class="empty__line">
            <template v-if="scanning">正在扫描 Steam 的 userdata 目录…</template>
            <template v-else-if="harness">浏览器预览中不扫描磁盘。桌面应用会自动列出本机的存档。</template>
            <template v-else>
              没有在 Steam 的常见位置找到 SAVEDATA1000。可以手动选择文件，或确认游戏存档目录是否存在。
            </template>
          </p>
        </div>
      </div>

      <div class="boot__steps">
        <div class="boot__step">
          <span class="boot__stepnum num">01</span>
          <div>
            <b>自动识别</b>
            <p>读取注册表与各盘 Steam 库，列出每个账号的存档、角色名与校验状态。</p>
          </div>
        </div>
        <div class="boot__step">
          <span class="boot__stepnum num">02</span>
          <div>
            <b>本地解密</b>
            <p>Blowfish 全文件解密，重算 0x0C SHA-1，再逐段校验四个 AES 分区。</p>
          </div>
        </div>
        <div class="boot__step">
          <span class="boot__stepnum num">03</span>
          <div>
            <b>改完再存</b>
            <p>改动先落在内存镜像，点保存时统一重算校验并写回，同时留 <code>.bak</code> 备份。</p>
          </div>
        </div>
      </div>

      <div class="boot__note">
        <span class="notice__flag" aria-hidden="true" />
        <p>写回存档前会自动生成带时间戳的 <code>.bak</code> 备份，写入后立即回读校验。</p>
      </div>
    </aside>
  </div>
</template>

<style scoped>
.boot {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(420px, 1fr);
  gap: 32px;
  align-items: start;
  padding: 4px 0 24px;
}

.boot__main {
  position: relative;
}

.boot__main::after {
  content: "";
  position: absolute;
  inset: 14px -14px -14px 14px;
  z-index: -1;
  background-image: repeating-linear-gradient(
    -45deg,
    transparent 0 5px,
    color-mix(in srgb, var(--ink) 18%, transparent) 5px 6.5px
  );
  clip-path: polygon(
    var(--cut-frame) 0,
    100% 0,
    100% calc(100% - var(--cut-frame)),
    calc(100% - var(--cut-frame)) 100%,
    0 100%,
    0 var(--cut-frame)
  );
}

.boot__frame {
  --cut-frame: 52px;
  background: var(--ink);
  padding: 1px;
  clip-path: polygon(
    var(--cut-frame) 0,
    100% 0,
    100% calc(100% - var(--cut-frame)),
    calc(100% - var(--cut-frame)) 100%,
    0 100%,
    0 var(--cut-frame)
  );
}

.boot__inner {
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 60px 56px 32px;
  min-height: 430px;
  background: var(--panel);
  clip-path: polygon(
    calc(var(--cut-frame) - 1px) 0,
    100% 0,
    100% calc(100% - var(--cut-frame) + 1px),
    calc(100% - var(--cut-frame) + 1px) 100%,
    0 100%,
    0 calc(var(--cut-frame) - 1px)
  );
}

.boot__mark {
  display: flex;
  flex-direction: column;
  gap: 0;
  font-family: var(--font-ui);
  font-weight: 800;
  font-stretch: 125%;
  line-height: 0.86;
  letter-spacing: -0.02em;
  font-size: clamp(3.2rem, 6.6vw, 5.4rem);
  margin: 2px 0 4px;
}

.boot__mark b {
  font-weight: 800;
  color: var(--ink);
}

.boot__mark span {
  color: transparent;
  -webkit-text-stroke: 1.5px var(--ink);
  opacity: 0.92;
}

.boot__lede {
  max-width: 34em;
  color: var(--ink-2);
  font-size: var(--fs-body);
  line-height: 1.85;
}

.boot__cta {
  display: flex;
  align-items: center;
  gap: 16px;
  flex-wrap: wrap;
  margin-top: 4px;
}

.boot__hint {
  font-family: var(--font-ui);
  font-size: var(--fs-field);
  letter-spacing: 0.08em;
  color: var(--ink-3);
}

.boot__facts {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 1px;
  margin-top: auto;
  background: var(--rule);
  border-top: var(--rule-w) solid var(--rule);
}

.boot__fact {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 12px 12px 2px 0;
  background: var(--panel);
}

.boot__fact span.num {
  font-size: 1.3rem;
  font-weight: 800;
  line-height: 1.15;
}

.boot__fact i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.boot__side {
  display: flex;
  flex-direction: column;
  gap: 0;
  border-top: var(--tab-w) solid var(--ink);
  padding-top: 14px;
}

.boot__step {
  display: grid;
  grid-template-columns: 34px 1fr;
  gap: 12px;
  padding: 14px 0;
  border-bottom: var(--rule-w) solid var(--rule);
}

.boot__stepnum {
  font-size: 1.1rem;
  font-weight: 800;
  color: var(--ink-3);
  line-height: 1.2;
}

.boot__step b {
  display: block;
  font-family: var(--font-ui);
  font-size: var(--fs-h2);
  font-weight: 700;
  margin-bottom: 3px;
}

.boot__step p {
  font-size: var(--fs-ui);
  line-height: 1.7;
  color: var(--ink-2);
}

.boot__step code,
.boot__note code {
  font-family: var(--font-mono);
  font-size: 0.92em;
  padding: 0 3px;
  background: var(--chip);
  color: var(--ink);
}

.boot__note {
  display: grid;
  grid-template-columns: 6px 1fr;
  gap: 12px;
  margin-top: 20px;
  padding: 12px 12px 12px 0;
  background: var(--panel-2);
  border: var(--rule-w) solid var(--rule);
}

.boot__note .notice__flag {
  display: block;
  background: var(--signal);
}

.boot__note p {
  font-size: var(--fs-ui);
  line-height: 1.65;
  color: var(--ink-2);
}


/* detected saves */
.detect {
  border: var(--rule-w) solid var(--rule);
  background: var(--panel);
  border-top: var(--tab-w) solid var(--ink);
}

.detect__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: var(--rule-w) solid var(--rule);
}

.detect__list {
  display: flex;
  flex-direction: column;
  max-height: 304px;
  overflow: auto;
}

.detect__row {
  position: relative;
  display: grid;
  grid-template-columns: 34px minmax(0, 1fr) auto auto 14px;
  align-items: center;
  gap: 10px;
  padding: 10px 12px 10px 14px;
  text-align: left;
  border-bottom: var(--rule-w) solid var(--rule);
  transition: background-color var(--t-press) linear, transform var(--t-row) var(--snap);
}

.detect__row::before {
  content: "";
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: var(--strip-w);
  background: transparent;
  transition: background-color var(--t-press) linear;
}

.detect__row:hover {
  background: color-mix(in srgb, var(--ink) 5%, transparent);
  transform: translateX(3px);
}

.detect__row:hover::before {
  background: var(--trace);
}

.detect__idx {
  font-size: var(--fs-field);
  color: var(--ink-3);
  letter-spacing: 0.06em;
}

.detect__body {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.detect__body b {
  font-family: var(--font-ui);
  font-size: var(--fs-ui);
  font-weight: 700;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.detect__body i {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.detect__meta {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 1px;
  font-size: var(--fs-field);
  color: var(--ink-2);
  white-space: nowrap;
}

.detect__meta em {
  font-style: normal;
  font-size: var(--fs-micro);
  color: var(--ink-3);
}

.detect__go {
  font-family: var(--font-ui);
  font-weight: 700;
  color: var(--ink-3);
}

.detect__row:hover .detect__go {
  color: var(--ink);
}

.detect__empty {
  padding: 18px 16px;
}

@media (max-width: 1180px) {
  .boot {
    grid-template-columns: minmax(0, 1fr);
  }

  .boot__inner {
    padding: 40px 26px 24px;
  }

  .boot__facts {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
