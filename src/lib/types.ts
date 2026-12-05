/**
 * Mirrors the Rust command surface (`src-tauri/src/**`). Field names stay
 * snake_case on purpose: they are serialised structs, not view models.
 */

export interface FileMeta {
  path: string;
  file_name: string;
  size_bytes: number;
  modified_ms: number;
  sha1: string;
}

export interface HeaderInfo {
  magic: number;
  data_size: number;
  steam_id: string;
  steam_id_hex: string;
  account_id: number;
  hash_hex: string;
  hash_ok: boolean;
}

export interface RegionStatus {
  slot: number;
  offset: number;
  length: number;
  checksum_ok: boolean;
}

export interface CryptReport {
  hash_ok: boolean;
  regions: RegionStatus[];
}

export interface AreaUsage {
  key: string;
  used: number;
  total: number;
}

export interface GlAnalysis {
  monster_index: number;
  monster: string | null;
  level: number;
}

export interface GuidingLands {
  total_level: number;
  region_levels: number[];
  unlocked: boolean[];
  analyses: GlAnalysis[];
}

export interface SlotSummary {
  index: number;
  empty: boolean;
  active: boolean;
  name: string;
  palico_name: string;
  hunter_rank: number;
  master_rank: number;
  zeni: number;
  research_points: number;
  hunter_rank_xp: number;
  master_rank_xp: number;
  playtime_seconds: number;
  areas: AreaUsage[];
  equipment_used: number;
  guiding_lands: GuidingLands;
  invalid_items: number;
  invalid_gear: number;
  parse_ok: boolean;
}

export interface DictionaryMeta {
  item_count: number;
  deco_count: number;
  category_count: number;
  flags_loaded: boolean;
}

export interface SaveSummary {
  file: FileMeta;
  header: HeaderInfo;
  crypt: CryptReport;
  last_active_slot: number;
  slots: SlotSummary[];
  dictionary: DictionaryMeta;
  save_size: number;
  account_id: number;
  dirty: boolean;
  undo_depth: number;
  undo_label: string | null;
  snapshot_limit: number;
}

export interface CategoryCount {
  category: number;
  label: string;
  total: number;
  obtainable: number;
}

export interface ItemEntry {
  id: number;
  category: number;
  category_label: string;
  subtype: number;
  rarity: number;
  carry_limit: number;
  sort_order: number;
  flags: number;
  icon_id: number;
  icon_color: number;
  sell_price: number;
  buy_price: number;
  name_chs: string;
  name_eng: string;
  obtainable: boolean;
  discoverable: boolean;
  appraisal: boolean;
  unavailable: boolean;
}

export interface ItemPage {
  total: number;
  offset: number;
  items: ItemEntry[];
  categories: CategoryCount[];
}

export interface RegionMeta {
  slot: number;
  offset: string;
  length: number;
}

export interface CoreMeta {
  name: string;
  version: string;
  save_size: number;
  header_len: number;
  hash_offset: number;
  regions: RegionMeta[];
  item_count: number;
  deco_count: number;
  categories: CategoryCount[];
  regions_ok: boolean;
}

export interface RoundtripReport {
  plain_sha1: string;
  cipher_sha1: string;
  returned_sha1: string;
  identical: boolean;
  encrypted_differs: boolean;
  crypt: CryptReport;
  elapsed_ms: number;
}

export interface UndoReport {
  reverted: string | null;
  remaining: number;
  dirty: boolean;
}

export interface SnapshotInfo {
  path: string;
  name: string;
  size: number;
  modified_ms: number;
  names: string[];
  readable: boolean;
}

export interface WriteReport {
  target: string;
  backup: string | null;
  bytes: number;
  sha1: string;
  hash_ok: boolean;
  verified: boolean;
  validated: number;
  exported: boolean;
  elapsed_ms: number;
}

export interface ItemRow {
  slot: number;
  id: number;
  amount: number;
  name: string;
  category: number;
  rarity: number;
  obtainable: boolean;
}

/* ---- save discovery ---- */

export interface SaveCandidate {
  path: string;
  account_id: number;
  size: number;
  modified_ms: number;
  names: string[];
  hash_ok: boolean;
  regions_ok: boolean;
  current: boolean;
}

/* ---- editing ---- */

export interface CharacterPatch {
  name?: string;
  palico_name?: string;
  hunter_rank?: number;
  master_rank?: number;
  zeni?: number;
  research_points?: number;
  hunter_rank_xp?: number;
  master_rank_xp?: number;
  playtime_seconds?: number;
}

export interface BoxEntry {
  id: number;
  area: string;
  area_label: string;
  slot: number;
  amount: number;
}

export interface BoxAreaUsage {
  key: string;
  label: string;
  used: number;
  total: number;
}

export interface BoxIndex {
  entries: BoxEntry[];
  areas: BoxAreaUsage[];
}

export interface ItemWriteResult {
  area: string;
  area_label: string;
  slot: number;
  id: number;
  amount: number;
  used: number;
  total: number;
  created: boolean;
}

export interface Holding {
  area: string;
  area_label: string;
  slot: number;
  amount: number;
}

export interface EquipRow {
  index: number;
  category: number;
  category_label: string;
  type_id: number;
  type_label: string;
  id: number;
  name_chs: string;
  name_eng: string;
  level: number;
  points: number;
  decos: [number, number, number];
  bowgun_mods: [number, number, number, number, number];
  augments: [number, number, number];
  pendant: number;
  extra_slots: number;
  attack_increase: number;
  affinity_increase: number;
  defense_increase: number;
  slot_upgrade: number;
  health_regen: number;
  element_status_effect_up: number;
  custom_upgrades: number[];
  awakens: [number, number, number, number, number];
  deco_names: [string, string, string];
}

export interface EquipPage {
  total: number;
  used: number;
  offset: number;
  rows: EquipRow[];
}

export interface EquipPatch {
  level?: number;
  points?: number;
  decos?: [number, number, number];
  bowgun_mods?: [number, number, number, number, number];
  augments?: [number, number, number];
  pendant?: number;
  extra_slots?: number;
  attack_increase?: number;
  affinity_increase?: number;
  defense_increase?: number;
  slot_upgrade?: number;
  health_regen?: number;
  element_status_effect_up?: number;
  custom_upgrades?: number[];
  awakens?: [number, number, number, number, number];
}

export interface AreaSnapshot {
  key: string;
  used: number;
  total: number;
  items: ItemRow[];
}
