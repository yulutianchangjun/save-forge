//! The IPC surface. Every file read / write and every crypto operation happens
//! here; the webview only ever sees plain serialisable structs.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::crypto::{self, CryptReport};
use crate::data::{ItemPage, ITEM_DB};
use crate::model::edit::{
    self, CharacterPatch, EditError, EquipPage, EquipPatch, EquipRow, ItemWriteResult,
};
use crate::model::offsets;
use crate::session::scan::{self, SaveCandidate};
use crate::session::{
    diff_ranges, images_equivalent, list_snapshots, snapshot_dir, sha1_hex, take_snapshot,
    AppState, LoadedSave, SaveSummary, SnapshotInfo, UndoPatch, UNDO_LIMIT,
};

type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn from_edit(e: EditError) -> String {
    e.to_string()
}

fn lock<'a>(state: &'a State<AppState>) -> Result<std::sync::MutexGuard<'a, Option<LoadedSave>>, String> {
    state.save.lock().map_err(|_| "存档会话锁已损坏，请重启应用".to_string())
}

/// Runs a mutation against the open image, records what it changed for undo,
/// and flags the session dirty.
fn mutate<T>(
    state: &State<AppState>,
    label: &str,
    f: impl FnOnce(&mut LoadedSave) -> Result<T, EditError>,
) -> R<T> {
    let mut guard = lock(state)?;
    let save = guard.as_mut().ok_or_else(|| "还没有打开任何存档".to_string())?;

    let before = save.image.clone();
    let out = f(save).map_err(from_edit)?;

    let ranges = diff_ranges(&before, &save.image);
    if !ranges.is_empty() {
        save.undo.push(UndoPatch {
            label: label.to_string(),
            ranges,
        });
        if save.undo.len() > UNDO_LIMIT {
            save.undo.remove(0);
        }
    }
    save.dirty = !save.undo.is_empty();
    Ok(out)
}

/// What `undo` reports back.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoReport {
    /// Label of the mutation that was reverted, `None` when nothing was left.
    pub reverted: Option<String>,
    pub remaining: usize,
    pub dirty: bool,
}

/// Steps back one mutation. Everything happens in memory; nothing is written.
#[tauri::command]
pub fn undo(state: State<AppState>) -> R<UndoReport> {
    let mut guard = lock(&state)?;
    let save = guard.as_mut().ok_or_else(|| "还没有打开任何存档".to_string())?;

    let patch = save.undo.pop().ok_or_else(|| "没有可撤回的操作".to_string())?;
    for (offset, bytes) in &patch.ranges {
        let end = offset + bytes.len();
        if end <= save.image.len() {
            save.image[*offset..end].copy_from_slice(bytes);
        }
    }
    // Back at the state the file had when it was opened or last written.
    save.dirty = !save.undo.is_empty();

    Ok(UndoReport {
        reverted: Some(patch.label),
        remaining: save.undo.len(),
        dirty: save.dirty,
    })
}

/// Throws away every unsaved change by reloading the file from disk.
#[tauri::command]
pub fn discard_changes(state: State<AppState>) -> R<SaveSummary> {
    let mut guard = lock(&state)?;
    let save = guard.as_mut().ok_or_else(|| "还没有打开任何存档".to_string())?;
    let path = save.path.clone();
    let fresh = LoadedSave::open(&path).map_err(|e| e.to_string())?;
    *save = fresh;
    Ok(save.summary())
}

/// Same, but refuses when the slot's region does not decode — writing into
/// bytes we cannot read would corrupt them.
fn mutate_slot<T>(
    state: &State<AppState>,
    slot: usize,
    label: &str,
    f: impl FnOnce(&mut LoadedSave) -> Result<T, EditError>,
) -> R<T> {
    {
        let guard = lock(state)?;
        let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
        let active = crate::model::u32_at(&save.image, offsets::section1::LAST_ACTIVE_SLOT);
        let summary = crate::model::SlotSummary::read(&save.image, slot, active);
        if !summary.parse_ok {
            return Err(format!(
                "槽位 {} 的分区数据无法解析（物品 {} 项、装备 {} 条超出词表）。\
                 为避免写坏存档，这个槽位已锁定为只读。请先在游戏里存一次档，或换一个槽位。",
                slot + 1,
                summary.invalid_items,
                summary.invalid_gear
            ));
        }
    }
    mutate(state, label, f)
}

#[derive(Debug, Serialize)]
pub struct CoreMeta {
    pub name: &'static str,
    pub version: &'static str,
    pub save_size: usize,
    pub header_len: usize,
    pub hash_offset: usize,
    pub regions: Vec<RegionMeta>,
    pub item_count: usize,
    pub deco_count: usize,
    pub categories: Vec<crate::data::CategoryCount>,
    pub regions_ok: bool,
}

#[derive(Debug, Serialize)]
pub struct RegionMeta {
    pub slot: i32,
    pub offset: String,
    pub length: usize,
}

#[tauri::command]
pub fn core_meta() -> CoreMeta {
    let regions = crypto::REGIONS
        .iter()
        .map(|(offset, length, slot)| RegionMeta {
            slot: *slot,
            offset: format!("0x{offset:X}"),
            length: *length,
        })
        .collect();

    CoreMeta {
        name: "SAVE FORGE / Iceborne core",
        version: env!("CARGO_PKG_VERSION"),
        save_size: crypto::SAVE_SIZE,
        header_len: crypto::HEADER_LEN,
        hash_offset: crypto::HASH_OFFSET,
        regions,
        item_count: ITEM_DB.count(),
        deco_count: ITEM_DB.decorations().len(),
        categories: ITEM_DB.category_counts(),
        regions_ok: true,
    }
}

/// Saves found on this machine, newest first.
#[tauri::command]
pub fn scan_saves(state: State<AppState>) -> R<Vec<SaveCandidate>> {
    let current = lock(&state)?.as_ref().map(|s| s.path.clone());
    Ok(scan::scan(current.as_deref()))
}

#[tauri::command]
pub fn open_save(path: String, state: State<AppState>) -> R<SaveSummary> {
    let loaded = LoadedSave::open(Path::new(&path)).map_err(err)?;
    let summary = loaded.summary();
    *lock(&state)? = Some(loaded);
    Ok(summary)
}

#[tauri::command]
pub fn close_save(state: State<AppState>) -> R<()> {
    *lock(&state)? = None;
    Ok(())
}

#[tauri::command]
pub fn get_summary(state: State<AppState>) -> R<Option<SaveSummary>> {
    Ok(lock(&state)?.as_ref().map(|s| s.summary()))
}

#[tauri::command]
pub fn query_items(
    query: String,
    category: Option<u32>,
    group: Option<String>,
    offset: usize,
    limit: usize,
) -> ItemPage {
    ITEM_DB.search(&query, category, group.as_deref(), offset, limit)
}

// ------------------------------------------------------------------- editing

#[tauri::command]
pub fn update_character(
    slot: usize,
    patch: CharacterPatch,
    state: State<AppState>,
) -> R<Vec<crate::model::SlotSummary>> {
    mutate(&state, "角色数值", |save| {
        edit::apply_character(&mut save.image, slot, &patch)
    })?;
    summary_slots(&state)
}

fn summary_slots(state: &State<AppState>) -> R<Vec<crate::model::SlotSummary>> {
    let guard = lock(state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    let active = crate::model::u32_at(&save.image, offsets::section1::LAST_ACTIVE_SLOT);
    Ok((0..offsets::section3::SLOT_COUNT)
        .map(|i| crate::model::SlotSummary::read(&save.image, i, active))
        .collect())
}

#[tauri::command]
pub fn list_equipment(
    slot: usize,
    category: Option<i32>,
    query: String,
    offset: usize,
    limit: usize,
    state: State<AppState>,
) -> R<EquipPage> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    edit::list_equipment(&save.image, slot, category, &query, offset, limit).map_err(from_edit)
}

#[tauri::command]
pub fn update_equipment(
    slot: usize,
    index: usize,
    patch: EquipPatch,
    state: State<AppState>,
) -> R<EquipRow> {
    mutate_slot(&state, slot, "装备数值", |save| {
        edit::apply_equipment(&mut save.image, slot, index, &patch)
    })
}

/// Every stack in the four box areas — the UI keeps this in memory so each row
/// can show what the player already owns.
#[derive(Debug, Serialize)]
pub struct BoxEntry {
    pub id: u32,
    pub area: &'static str,
    pub area_label: &'static str,
    pub slot: usize,
    pub amount: u32,
}

#[derive(Debug, Serialize)]
pub struct BoxIndex {
    pub entries: Vec<BoxEntry>,
    pub areas: Vec<AreaUsage>,
}

#[derive(Debug, Serialize)]
pub struct AreaUsage {
    pub key: &'static str,
    pub label: &'static str,
    pub used: usize,
    pub total: usize,
}

const BOX_AREAS: [&str; 4] = ["box_items", "box_ammo", "box_materials", "box_decorations"];

fn area_label(key: &str) -> &'static str {
    match key {
        "box_items" => "道具箱",
        "box_ammo" => "弹药箱",
        "box_materials" => "素材箱",
        "box_decorations" => "装饰品箱",
        _ => "箱",
    }
}

#[tauri::command]
pub fn box_index(slot: usize, state: State<AppState>) -> R<BoxIndex> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    if slot >= offsets::section3::SLOT_COUNT {
        return Err(format!("槽位索引越界：{slot}"));
    }
    let base = offsets::section3::slot(slot);
    let mut entries = Vec::new();
    let mut areas = Vec::new();
    for key in BOX_AREAS {
        let def = offsets::AREAS.iter().find(|a| a.key == key).expect("known area");
        let mut used = 0;
        for i in 0..def.count {
            let at = base + def.offset + i * offsets::ITEM_SLOT_SIZE;
            let id = crate::model::u32_at(&save.image, at);
            if id == 0 {
                continue;
            }
            used += 1;
            entries.push(BoxEntry {
                id,
                area: def.key,
                area_label: area_label(def.key),
                slot: i,
                amount: crate::model::u32_at(&save.image, at + 4),
            });
        }
        areas.push(AreaUsage { key: def.key, label: area_label(def.key), used, total: def.count });
    }
    Ok(BoxIndex { entries, areas })
}

#[tauri::command]
pub fn set_item_amount(
    slot: usize,
    area: Option<String>,
    item_id: u32,
    amount: u32,
    state: State<AppState>,
) -> R<ItemWriteResult> {
    mutate_slot(&state, slot, "物品数量", |save| {
        edit::set_item_amount(&mut save.image, slot, area.as_deref(), item_id, amount)
    })
}

/// Current stacks of a single item (used when the UI needs a fresh read).
#[tauri::command]
pub fn item_holdings(slot: usize, item_id: u32, state: State<AppState>) -> R<Vec<edit::Holding>> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    Ok(edit::holdings(&save.image, slot, item_id))
}

// ------------------------------------------------------------------- service

#[derive(Debug, Serialize)]
pub struct RoundtripReport {
    pub plain_sha1: String,
    pub cipher_sha1: String,
    pub returned_sha1: String,
    pub identical: bool,
    pub encrypted_differs: bool,
    pub crypt: CryptReport,
    pub elapsed_ms: u128,
}

/// Encrypt a scratch copy, decrypt it again and compare — proves the codec is
/// lossless for *this* save without touching the file on disk.
#[tauri::command]
pub fn verify_roundtrip(state: State<AppState>) -> R<RoundtripReport> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;

    let started = std::time::Instant::now();
    let plain_sha1 = sha1_hex(&save.image);

    let mut scratch = save.image.clone();
    crypto::encrypt(&mut scratch).map_err(err)?;
    let cipher_sha1 = sha1_hex(&scratch);
    let encrypted_differs = cipher_sha1 != plain_sha1;

    let dec = crypto::decrypt(&mut scratch).map_err(err)?;
    let returned_sha1 = sha1_hex(&scratch);
    // Every region block is preserved on encrypt, so the payload must come back
    // byte for byte; the digest is checked separately.
    let identical = images_equivalent(&save.image, &scratch) && dec.hash_ok;

    Ok(RoundtripReport {
        plain_sha1,
        cipher_sha1,
        returned_sha1,
        identical,
        encrypted_differs,
        crypt: dec,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

#[derive(Debug, Serialize)]
pub struct WriteReport {
    pub target: String,
    /// Snapshot taken before the write; restoring it undoes this save.
    pub backup: Option<String>,
    pub bytes: usize,
    pub sha1: String,
    pub hash_ok: bool,
    pub verified: bool,
    /// Item / equipment entries the pre-save validation repaired.
    pub validated: usize,
    /// True when the bytes went to a different file and the original is untouched.
    pub exported: bool,
    pub elapsed_ms: u128,
}

/// Writes the in-memory image back to disk.
///
/// The write is transactional, because a half-written save costs the player
/// their file:
///
/// 1. the current file is copied into `saveforge-snapshots/` first;
/// 2. the ciphertext goes to a temporary file next to the target;
/// 3. the temporary file is read back, decrypted and compared to the image we
///    meant to write — every payload byte, not just the hash;
/// 4. only then is it renamed over the target, which is atomic on one volume.
///
/// If any step fails the target is left exactly as it was.
#[tauri::command]
pub fn write_save(target: Option<String>, state: State<AppState>) -> R<WriteReport> {
    let started = std::time::Instant::now();
    let mut guard = lock(&state)?;
    let save = guard.as_mut().ok_or_else(|| "还没有打开任何存档".to_string())?;

    let target_path = match target {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => save.path.clone(),
    };
    // Writing somewhere else is an export: the opened file keeps its old bytes,
    // so the session must stay marked as having unsaved changes.
    let exported = target_path != save.path;

    // The reference editor runs `ValidateSaveFile` on a copy before sealing:
    // item entries become "both or neither", and the equipment / index-table
    // pair is rebuilt when it does not mirror itself. Do the same, on a copy, so
    // the user's in-memory view keeps whatever they typed.
    let mut plain = save.image.clone();
    let validated = edit::validate_save(&mut plain);

    let mut cipher = plain.clone();
    let report = crypto::encrypt(&mut cipher).map_err(err)?;
    if cipher.len() != crypto::SAVE_SIZE {
        return Err("加密结果长度异常，已中止写入".to_string());
    }

    if !report.hash_ok {
        return Err("内部错误：加密后头部摘要不正确，已中止写入".to_string());
    }

    // 1. snapshot of what is on disk right now
    let mut backup = None;
    if target_path.exists() {
        let snap = take_snapshot(&target_path)
            .map_err(|e| format!("创建快照失败，已中止写入：{e}"))?;
        backup = Some(snap.display().to_string());
    }

    // 2. write next to the target, never into it
    let tmp = target_path.with_extension(format!(
        "{}.sf-tmp",
        target_path
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    std::fs::write(&tmp, &cipher)
        .map_err(|e| format!("写入临时文件失败（{}）：{e}", tmp.display()))?;

    // 3. read the temporary file back and compare the decrypted payload
    let verify = || -> Result<bool, String> {
        let mut back = std::fs::read(&tmp).map_err(|e| format!("回读失败：{e}"))?;
        let rep = crypto::decrypt(&mut back).map_err(|e| format!("回读解密失败：{e}"))?;
        Ok(rep.hash_ok && images_equivalent(&plain, &back))
    };

    match verify() {
        Ok(true) => {}
        Ok(false) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(
                "写入校验不通过：回读出来的内容与内存中的改动不一致。原文件未改动。".to_string(),
            );
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("{e}。原文件未改动。"));
        }
    }

    // 4. swap it in
    if let Err(e) = std::fs::rename(&tmp, &target_path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "替换目标文件失败（{}）：{e}。原文件未改动，快照仍在 {}",
            target_path.display(),
            backup.clone().unwrap_or_else(|| "无".into())
        ));
    }

    if !exported {
        save.dirty = false;
        // the file on disk now matches memory: nothing left to undo
        save.undo.clear();
    }

    Ok(WriteReport {
        target: target_path.display().to_string(),
        backup,
        bytes: cipher.len(),
        sha1: sha1_hex(&cipher),
        hash_ok: true,
        verified: true,
        validated,
        exported,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

/// Every snapshot the app took for this save, newest first.
#[tauri::command]
pub fn snapshots(state: State<AppState>) -> R<Vec<SnapshotInfo>> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    Ok(list_snapshots(&save.path))
}

/// Puts a snapshot back on disk. The file it replaces is snapshotted first, so
/// a restore is itself undoable.
#[tauri::command]
pub fn restore_snapshot(path: String, state: State<AppState>) -> R<WriteReport> {
    let started = std::time::Instant::now();
    let mut guard = lock(&state)?;
    let save = guard.as_mut().ok_or_else(|| "还没有打开任何存档".to_string())?;

    let src = PathBuf::from(&path);
    if !src.exists() {
        return Err("快照文件不存在".to_string());
    }

    let mut image = std::fs::read(&src).map_err(|e| format!("读取快照失败：{e}"))?;
    if image.len() != crypto::SAVE_SIZE {
        return Err("快照尺寸不对，拒绝恢复".to_string());
    }
    let report = crypto::decrypt(&mut image).map_err(|e| format!("快照无法解密：{e}"))?;
    if !report.hash_ok {
        return Err("快照的头部摘要不正确，拒绝恢复".to_string());
    }

    let target = save.path.clone();
    let backup = if target.exists() {
        Some(
            take_snapshot(&target)
                .map_err(|e| format!("创建快照失败：{e}"))?
                .display()
                .to_string(),
        )
    } else {
        None
    };

    let tmp = target.with_extension("sf-restore-tmp");
    std::fs::write(&tmp, &std::fs::read(&src).map_err(err)?).map_err(err)?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("替换失败：{e}"))?;

    save.image = image;
    save.dirty = false;
    save.undo.clear();

    Ok(WriteReport {
        target: target.display().to_string(),
        backup,
        bytes: crypto::SAVE_SIZE,
        sha1: sha1_hex(&std::fs::read(&target).map_err(err)?),
        hash_ok: true,
        verified: true,
        validated: 0,
        exported: false,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

/// Removes one snapshot. The path must live in this save's snapshot folder, so a
/// stale or hand-written path can never delete anything else.
#[tauri::command]
pub fn delete_snapshot(path: String, state: State<AppState>) -> R<()> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    let dir = snapshot_dir(&save.path);
    let target = PathBuf::from(&path);
    if target.parent() != Some(dir.as_path()) {
        return Err("该文件不在当前存档的快照目录里，已拒绝删除".to_string());
    }
    std::fs::remove_file(&target).map_err(|e| format!("删除快照失败：{e}"))?;
    Ok(())
}

/// Empties the snapshot folder for the open save. Returns how many were removed.
#[tauri::command]
pub fn clear_snapshots(state: State<AppState>) -> R<usize> {
    let guard = lock(&state)?;
    let save = guard.as_ref().ok_or_else(|| "还没有打开任何存档".to_string())?;
    let dir = snapshot_dir(&save.path);
    let stem = save
        .path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "SAVEDATA1000".into());
    let mut removed = 0usize;
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(0);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&stem) && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}
