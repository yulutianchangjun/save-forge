/**
 * The only place the webview talks to Rust. Everything here is a thin typed
 * wrapper — no parsing, no crypto, no file access on this side.
 */

import { invoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AreaSnapshot,
  BoxIndex,
  CharacterPatch,
  CoreMeta,
  EquipPage,
  EquipPatch,
  EquipRow,
  ItemPage,
  ItemWriteResult,
  RoundtripReport,
  SaveCandidate,
  SaveSummary,
  SlotSummary,
  SnapshotInfo,
  UndoReport,
  WriteReport,
} from "./types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const api = {
  coreMeta: () => invoke<CoreMeta>("core_meta"),

  scanSaves: () => invoke<SaveCandidate[]>("scan_saves"),

  openSave: (path: string) => invoke<SaveSummary>("open_save", { path }),

  closeSave: () => invoke<void>("close_save"),

  summary: () => invoke<SaveSummary | null>("get_summary"),

  queryItems: (query: string, category: number | null, group: string | null, offset: number, limit: number) =>
    invoke<ItemPage>("query_items", { query, category, group, offset, limit }),

  readArea: (slot: number, area: string) => invoke<AreaSnapshot>("read_area", { slot, area }),

  updateCharacter: (slot: number, patch: CharacterPatch) =>
    invoke<SlotSummary[]>("update_character", { slot, patch }),

  listEquipment: (
    slot: number,
    category: number | null,
    query: string,
    offset: number,
    limit: number,
  ) => invoke<EquipPage>("list_equipment", { slot, category, query, offset, limit }),

  updateEquipment: (slot: number, index: number, patch: EquipPatch) =>
    invoke<EquipRow>("update_equipment", { slot, index, patch }),

  boxIndex: (slot: number) => invoke<BoxIndex>("box_index", { slot }),

  setItemAmount: (slot: number, area: string | null, itemId: number, amount: number) =>
    invoke<ItemWriteResult>("set_item_amount", { slot, area, itemId, amount }),

  itemHoldings: (slot: number, itemId: number) =>
    invoke<{ area: string; area_label: string; slot: number; amount: number }[]>(
      "item_holdings",
      { slot, itemId },
    ),

  verifyRoundtrip: () => invoke<RoundtripReport>("verify_roundtrip"),

  writeSave: (target: string | null) => invoke<WriteReport>("write_save", { target }),

  snapshots: () => invoke<SnapshotInfo[]>("snapshots"),

  deleteSnapshot: (path: string) => invoke<void>("delete_snapshot", { path }),

  clearSnapshots: () => invoke<number>("clear_snapshots"),

  undo: () => invoke<UndoReport>("undo"),

  discardChanges: () => invoke<SaveSummary>("discard_changes"),

  restoreSnapshot: (path: string) => invoke<WriteReport>("restore_snapshot", { path }),
};

/** Native file picker, filtered to the save file name the game uses. */
export async function pickSaveFile(): Promise<string | null> {
  const picked = await openDialog({
    multiple: false,
    directory: false,
    title: "选择 SAVEDATA1000",
    filters: [{ name: "MHW 存档", extensions: ["1000", "bak", "edited"] }],
  });
  return typeof picked === "string" ? picked : null;
}
