//! In-memory session: one decrypted save image plus its provenance.

pub mod scan;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha1::{Digest, Sha1};

use crate::crypto::{self, CryptReport};
use crate::model::{header_info, SlotSummary};

pub const BASE_GAME_SAVE_SIZE: usize = 9_438_432; // 9438368 + header

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("不是 SAVEDATA1000：文件大小 {actual} 字节，冰原存档应为 {expected} 字节{extra}")]
    WrongSize { actual: usize, expected: usize, extra: &'static str },
    #[error("无法读取文件 {path}：{source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    Crypt(#[from] crypto::CryptError),
}

#[derive(Debug, Clone, Serialize)]
pub struct FileMeta {
    pub path: String,
    pub file_name: String,
    pub size_bytes: usize,
    pub modified_ms: u64,
    /// SHA-1 of the encrypted bytes on disk, so two copies can be compared.
    pub sha1: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DictionaryMeta {
    pub item_count: usize,
    pub deco_count: usize,
    pub category_count: usize,
    pub flags_loaded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveSummary {
    pub file: FileMeta,
    pub header: crate::model::HeaderInfo,
    pub crypt: CryptReport,
    pub last_active_slot: u32,
    pub slots: Vec<SlotSummary>,
    pub dictionary: DictionaryMeta,
    pub save_size: usize,
    pub account_id: u32,
    pub dirty: bool,
    /// Number of mutations that can still be undone (newest first).
    pub undo_depth: usize,
    /// Label of the mutation that `undo` would revert.
    pub undo_label: Option<String>,
    /// Snapshot files kept per save (oldest are pruned past this).
    pub snapshot_limit: usize,
}

/// One reversible mutation: the bytes that were replaced, keyed by offset.
///
/// Storing only the changed ranges keeps a long undo history cheap — a rare
/// 11 MB image copy would cost more than the edit itself.
#[derive(Debug, Clone, Serialize)]
pub struct UndoPatch {
    pub label: String,
    pub ranges: Vec<(usize, Vec<u8>)>,
}

pub struct LoadedSave {
    pub path: PathBuf,
    /// Decrypted image. This is the authoritative copy while the session is open.
    pub image: Vec<u8>,
    pub crypt: CryptReport,
    pub file: FileMeta,
    /// Set by any mutation; cleared by a successful write.
    pub dirty: bool,
    /// Newest last. Cleared on save / discard, capped at `UNDO_LIMIT`.
    pub undo: Vec<UndoPatch>,
}

/// Deep enough for a comfortable editing session, shallow enough to stay small.
pub const UNDO_LIMIT: usize = 50;

/// How many snapshot files to keep per save. Past this, the oldest copies are
/// removed first — the same rolling policy as an RDB snapshot rotation.
pub const SNAPSHOT_KEEP: usize = 20;

/// Byte ranges where two images differ, each carrying `before`'s bytes.
/// Nearby runs are merged so a burst of edits becomes one patch.
pub fn diff_ranges(before: &[u8], after: &[u8]) -> Vec<(usize, Vec<u8>)> {
    let n = before.len().min(after.len());
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if before[i] == after[i] {
            i += 1;
            continue;
        }
        let start = i;
        let mut last = i;
        let mut j = i + 1;
        while j < n {
            if before[j] != after[j] {
                last = j;
                j += 1;
            } else if j - last <= 32 {
                j += 1; // bridge a short stable gap inside one logical edit
            } else {
                break;
            }
        }
        out.push((start, before[start..=last].to_vec()));
        i = last + 1;
    }
    out
}

#[derive(Default)]
pub struct AppState {
    pub save: Mutex<Option<LoadedSave>>,
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    let digest = Sha1::digest(bytes);
    let mut out = String::with_capacity(40);
    for b in digest {
        out.push_str(&format!("{b:02X}"));
    }
    out
}

fn modified_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl LoadedSave {
    pub fn open(path: &Path) -> Result<Self, SessionError> {
        let raw = std::fs::read(path).map_err(|source| SessionError::Io {
            path: path.display().to_string(),
            source,
        })?;

        if raw.len() != crypto::SAVE_SIZE {
            let extra = if raw.len() == BASE_GAME_SAVE_SIZE {
                "（这是《怪物猎人：世界》原版存档，本工具只处理冰原存档）"
            } else if raw.len() == 0x800000 {
                "（这是 PS4 存档，当前仅支持 PC / Steam 存档）"
            } else {
                ""
            };
            return Err(SessionError::WrongSize {
                actual: raw.len(),
                expected: crypto::SAVE_SIZE,
                extra,
            });
        }

        let on_disk_sha1 = sha1_hex(&raw);
        let mut image = raw.clone();
        let crypt = crypto::decrypt(&mut image)?;
        drop(raw);

        let file = FileMeta {
            path: path.display().to_string(),
            file_name: path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            size_bytes: image.len(),
            modified_ms: modified_ms(path),
            sha1: on_disk_sha1,
        };

        Ok(LoadedSave { path: path.to_path_buf(), image, crypt, file, dirty: false, undo: Vec::new() })
    }

    pub fn summary(&self) -> SaveSummary {
        use crate::data::ITEM_DB;
        use crate::model::offsets;

        let active = crate::model::u32_at(&self.image, offsets::section1::LAST_ACTIVE_SLOT);
        let slots = (0..offsets::section3::SLOT_COUNT)
            .map(|i| SlotSummary::read(&self.image, i, active))
            .collect();
        let header = header_info(&self.image, self.crypt.hash_ok);

        SaveSummary {
            file: self.file.clone(),
            account_id: header.account_id,
            header,
            crypt: self.crypt.clone(),
            last_active_slot: active,
            slots,
            dictionary: DictionaryMeta {
                item_count: ITEM_DB.count(),
                deco_count: ITEM_DB.decorations().len(),
                category_count: ITEM_DB.category_counts().len(),
                flags_loaded: ITEM_DB.flags_loaded,
            },
            save_size: self.image.len(),
            dirty: self.dirty,
            undo_depth: self.undo.len(),
            undo_label: self.undo.last().map(|p| p.label.clone()),
            snapshot_limit: SNAPSHOT_KEEP,
        }
    }
}

/// Two plain images are equivalent when every payload byte and the header
/// (except the 0x0C digest) match. The four 0x200 blocks are key seeds and are
/// preserved verbatim on save, so they match too — but comparing the whole file
/// would also drag in the digest, which legitimately changes.
pub fn images_equivalent(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    const HASH_END: usize = crate::crypto::HASH_OFFSET + 20;
    if a[..crate::crypto::HASH_OFFSET] != b[..crate::crypto::HASH_OFFSET] {
        return false;
    }
    if a[HASH_END..crate::crypto::HEADER_LEN] != b[HASH_END..crate::crypto::HEADER_LEN] {
        return false;
    }
    for (offset, length, _) in crate::crypto::REGIONS {
        if a[offset..offset + length] != b[offset..offset + length] {
            return false;
        }
    }
    true
}

/// Snapshots live outside the cloud-synced folder.
///
/// A Steam save sits in `.../<appid>/remote/SAVEDATA1000`, and Steam Cloud
/// syncs *everything* under `remote/` — including a snapshot folder placed
/// next to the save. That uploaded ~11 MB per snapshot, raced the game's own
/// save upload and could stall saves when the sync failed. So when the save is
/// inside `remote/`, snapshots go to `.../<appid>/saveforge-snapshots` (a
/// sibling of `remote`, which Steam does not sync).
pub fn snapshot_dir(target: &Path) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    if parent.file_name().and_then(|name| name.to_str()) == Some("remote") {
        if let Some(root) = parent.parent() {
            return root.join("saveforge-snapshots");
        }
    }
    parent.join("saveforge-snapshots")
}

/// Moves snapshots written by older builds out of `remote/saveforge-snapshots`.
/// Runs on every open/list and is a no-op once the legacy folder is gone.
pub fn migrate_legacy_snapshots(target: &Path) -> usize {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let legacy = parent.join("saveforge-snapshots");
    let current = snapshot_dir(target);
    if legacy == current || !legacy.is_dir() {
        return 0;
    }
    if std::fs::create_dir_all(&current).is_err() {
        return 0;
    }
    let mut moved = 0;
    if let Ok(entries) = std::fs::read_dir(&legacy) {
        for entry in entries.flatten() {
            let src = entry.path();
            if !src.is_file() {
                continue;
            }
            let Some(name) = src.file_name() else { continue };
            let dest = current.join(name);
            if dest.exists() {
                continue;
            }
            if std::fs::rename(&src, &dest).is_ok() {
                moved += 1;
            }
        }
    }
    // Only succeeds when nothing is left behind; a non-empty folder is kept.
    if moved > 0 {
        let _ = std::fs::remove_dir(&legacy);
    }
    moved
}

pub fn snapshot_path_for(target: &Path) -> PathBuf {
    let dir = snapshot_dir(target);
    let stem = target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "SAVEDATA1000".into());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut candidate = dir.join(format!("{stem}.{stamp}.bak"));
    let mut n = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}.{stamp}-{n}.bak"));
        n += 1;
    }
    candidate
}

/// Copies the file into the snapshot folder before a write.
pub fn take_snapshot(target: &Path) -> std::io::Result<PathBuf> {
    migrate_legacy_snapshots(target);
    let dir = snapshot_dir(target);
    std::fs::create_dir_all(&dir)?;
    let path = snapshot_path_for(target);
    std::fs::copy(target, &path)?;
    prune_snapshots(target, SNAPSHOT_KEEP);
    Ok(path)
}

/// Keeps the snapshot folder bounded; the oldest copies go first.
pub fn prune_snapshots(target: &Path, keep: usize) {
    let dir = snapshot_dir(target);
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let stem = target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(&stem))
        .filter_map(|e| {
            let modified = e.metadata().ok()?.modified().ok()?;
            Some((modified, e.path()))
        })
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by_key(|(t, _)| *t);
    for (_, path) in files.iter().take(files.len() - keep) {
        let _ = std::fs::remove_file(path);
    }
}

/// One row in the restore list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_ms: u64,
    /// Character names the snapshot holds, when it can be decrypted.
    pub names: Vec<String>,
    pub readable: bool,
}

pub fn list_snapshots(target: &Path) -> Vec<SnapshotInfo> {
    migrate_legacy_snapshots(target);
    let dir = snapshot_dir(target);
    let stem = target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<SnapshotInfo> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(&stem))
        .map(|e| {
            let path = e.path();
            let meta = e.metadata().ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_ms = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let (names, readable) = probe_names(&path);
            SnapshotInfo {
                name: e.file_name().to_string_lossy().into_owned(),
                path: path.display().to_string(),
                size,
                modified_ms,
                names,
                readable,
            }
        })
        .collect();
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    out
}

fn probe_names(path: &Path) -> (Vec<String>, bool) {
    let Ok(raw) = std::fs::read(path) else {
        return (Vec::new(), false);
    };
    if raw.len() != crate::crypto::SAVE_SIZE {
        return (Vec::new(), false);
    }
    let mut image = raw;
    if crate::crypto::decrypt(&mut image).is_err() {
        return (Vec::new(), false);
    }
    let active = crate::model::u32_at(&image, crate::model::offsets::section1::LAST_ACTIVE_SLOT);
    let names = (0..3)
        .map(|i| crate::model::SlotSummary::read(&image, i, active).name)
        .filter(|n| !n.is_empty() && n != "—")
        .collect();
    (names, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{offsets, put_u32, put_u64};

    fn write_sample(dir: &Path) -> PathBuf {
        let mut img = vec![0u8; crypto::SAVE_SIZE];
        put_u32(&mut img, offsets::header::MAGIC, 1);
        put_u64(&mut img, offsets::header::DATA_SIZE, (crypto::SAVE_SIZE - crypto::HEADER_LEN) as u64);
        put_u64(&mut img, offsets::header::STEAM_ID, 76_561_197_993_105_824);
        put_u32(&mut img, offsets::section1::LAST_ACTIVE_SLOT, 1);

        let s0 = offsets::section3::slot(0);
        let name = "灰烬".as_bytes();
        img[s0 + offsets::slot::HUNTER_NAME..s0 + offsets::slot::HUNTER_NAME + name.len()]
            .copy_from_slice(name);
        put_u32(&mut img, s0 + offsets::slot::HUNTER_RANK, 999);
        put_u32(&mut img, s0 + offsets::slot::ZENI, 12_345);
        put_u32(&mut img, s0 + offsets::slot::POUCH_ITEMS, 1);
        put_u32(&mut img, s0 + offsets::slot::POUCH_ITEMS + 4, 10);
        for i in 0..8 {
            put_u32(&mut img, s0 + offsets::slot::GL_REGION_LEVELS + i * 4, 65_000);
        }
        put_u32(&mut img, s0 + offsets::slot::GL_LEVEL_TOTAL, 390_000);

        crypto::encrypt(&mut img).unwrap();
        let path = dir.join("SAVEDATA1000");
        std::fs::write(&path, &img).unwrap();
        path
    }

    #[test]
    fn opens_a_save_and_projects_the_slots() {
        let dir = std::env::temp_dir().join(format!("sf-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = write_sample(&dir);

        let save = LoadedSave::open(&path).expect("sample opens");
        assert!(save.crypt.all_ok(), "all regions must verify");

        let summary = save.summary();
        assert_eq!(summary.header.magic, 1);
        assert_eq!(summary.account_id, 32_840_096);
        assert_eq!(summary.last_active_slot, 1);
        assert_eq!(summary.slots.len(), 3);
        assert_eq!(summary.slots[0].name, "灰烬");
        assert_eq!(summary.slots[0].hunter_rank, 999);
        assert_eq!(summary.slots[0].zeni, 12_345);
        assert_eq!(summary.slots[0].areas[0].used, 1);
        assert_eq!(summary.slots[0].guiding_lands.total_level, 390_000);
        assert!(summary.slots[1].active);
        assert!(summary.slots[2].empty);
        assert!(summary.dictionary.item_count > 2000);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_a_file_of_the_wrong_size() {
        let dir = std::env::temp_dir().join(format!("sf-test-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("SAVEDATA1000");
        std::fs::write(&path, vec![0u8; BASE_GAME_SAVE_SIZE]).unwrap();

        match LoadedSave::open(&path) {
            Err(SessionError::WrongSize { extra, .. }) => {
                assert!(extra.contains("原版存档"), "base-game saves get a specific hint");
            }
            Err(other) => panic!("expected a size error, got {other}"),
            Ok(_) => panic!("expected a size error, got a loaded save"),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn snapshots_never_overwrite_and_are_pruned() {
        let dir = std::env::temp_dir().join(format!("sf-test-bak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("SAVEDATA1000");
        std::fs::write(&target, b"x").unwrap();

        let first = take_snapshot(&target).unwrap();
        assert!(first.exists());
        assert_eq!(std::fs::read(&first).unwrap(), b"x");
        // the snapshot folder is a sibling, never the game's own directory
        assert_eq!(first.parent().unwrap(), snapshot_dir(&target));

        std::fs::write(&target, b"y").unwrap();
        let second = take_snapshot(&target).unwrap();
        assert_ne!(first, second, "a second save must not overwrite the first snapshot");
        assert_eq!(std::fs::read(&first).unwrap(), b"x", "the older snapshot keeps its bytes");

        for _ in 0..25 {
            take_snapshot(&target).unwrap();
        }
        assert!(list_snapshots(&target).len() <= SNAPSHOT_KEEP, "the folder stays bounded");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn snapshots_stay_out_of_the_cloud_synced_remote_folder() {
        let dir = std::env::temp_dir().join(format!("sf-test-cloud-{}", std::process::id()));
        let app = dir.join("582010");
        let remote = app.join("remote");
        std::fs::create_dir_all(&remote).unwrap();
        let target = remote.join("SAVEDATA1000");
        std::fs::write(&target, b"x").unwrap();

        // Snapshot dir must be a sibling of `remote`, never inside it.
        assert_eq!(snapshot_dir(&target), app.join("saveforge-snapshots"));

        // A legacy folder inside `remote` is migrated on first use.
        let legacy = remote.join("saveforge-snapshots");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("SAVEDATA1000.1.bak"), b"old").unwrap();
        assert_eq!(migrate_legacy_snapshots(&target), 1);
        assert_eq!(
            std::fs::read(app.join("saveforge-snapshots").join("SAVEDATA1000.1.bak")).unwrap(),
            b"old"
        );
        assert!(!legacy.exists(), "empty legacy folder is removed");

        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod equivalence_tests {
    use super::*;

    #[test]
    fn checksum_blocks_do_not_break_equivalence() {
        let mut a = vec![0u8; crypto::SAVE_SIZE];
        a[0..4].copy_from_slice(&1u32.to_le_bytes());
        for (i, b) in a.iter_mut().enumerate().skip(crypto::HEADER_LEN) {
            *b = (i % 97) as u8;
        }
        crypto::refresh_hash(&mut a);

        let mut b = a.clone();
        // simulate an edit inside a region
        b[crypto::REGIONS[1].0 + 32] ^= 0xFF;
        assert!(!images_equivalent(&a, &b));

        // re-encrypt both: the checksum blocks of `a` are then recomputed,
        // which must not count as a content difference
        let original = a.clone();
        let mut encrypted = a.clone();
        crypto::encrypt(&mut encrypted).unwrap();
        let mut decrypted = encrypted;
        crypto::decrypt(&mut decrypted).unwrap();
        assert!(
            images_equivalent(&original, &decrypted),
            "payload must still compare equal after the checksum blocks changed"
        );
    }
}
