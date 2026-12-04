//! Dev helper: synthesise an encrypted `SAVEDATA1000`-shaped file so the codec
//! and the UI can be exercised end to end without touching a real save.
//!
//! ```text
//! cargo run --example make_sample -- ../sample/SAVEDATA1000
//! ```
//!
//! The image is structurally valid (magic, hash, four AES regions, three hunter
//! slots) but every value is fabricated.

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{offsets, put_u32, put_u64};
use std::path::PathBuf;

/// Writes a NUL-terminated UTF-8 string into a fixed-size field.
fn put_str(buf: &mut [u8], at: usize, len: usize, value: &str) {
    for b in &mut buf[at..at + len] {
        *b = 0;
    }
    let bytes = value.as_bytes();
    let n = bytes.len().min(len - 1);
    buf[at..at + n].copy_from_slice(&bytes[..n]);
}

fn put_item(buf: &mut [u8], at: usize, id: u32, amount: u32) {
    put_u32(buf, at, id);
    put_u32(buf, at + 4, amount);
}

fn main() {
    let out = PathBuf::from(
        std::env::args().nth(1).unwrap_or_else(|| "SAVEDATA1000".to_string()),
    );

    let mut img = vec![0u8; crypto::SAVE_SIZE];
    put_u32(&mut img, offsets::header::MAGIC, 1);
    put_u64(&mut img, offsets::header::DATA_SIZE, (crypto::SAVE_SIZE - crypto::HEADER_LEN) as u64);
    put_u64(&mut img, offsets::header::STEAM_ID, 76_561_197_993_105_824);
    put_u32(&mut img, offsets::section1::LAST_ACTIVE_SLOT, 0);

    // Slot 0 — a full hunter.
    let s0 = offsets::section3::slot(0);
    put_str(&mut img, s0 + offsets::slot::HUNTER_NAME, 64, "灰烬");
    put_u32(&mut img, s0 + offsets::slot::HUNTER_RANK, 999);
    put_u32(&mut img, s0 + offsets::slot::MASTER_RANK, 999);
    put_u32(&mut img, s0 + offsets::slot::ZENI, 9_999_999);
    put_u32(&mut img, s0 + offsets::slot::RESEARCH_POINTS, 986_420);
    put_u32(&mut img, s0 + offsets::slot::HUNTER_RANK_XP, 2_002_960);
    put_u32(&mut img, s0 + offsets::slot::MASTER_RANK_XP, 1_983_720);
    put_u32(&mut img, s0 + offsets::slot::PLAYTIME, 1_843_290);
    put_str(&mut img, s0 + offsets::slot::PALICO_NAME, 64, "铁头");

    // Pouch + boxes: a handful of real item ids so names resolve.
    let pouch = [
        (1, 10), (2, 10), (3, 5), (4, 5), (5, 10), (6, 10), (7, 5), (8, 5),
        (26, 3), (27, 3), (28, 3), (29, 3), (55, 5), (19, 2),
    ];
    for (i, (id, n)) in pouch.iter().enumerate() {
        put_item(&mut img, s0 + offsets::slot::POUCH_ITEMS + i * offsets::ITEM_SLOT_SIZE, *id, *n);
    }

    let box_items = [(1, 999), (2, 999), (3, 200), (4, 200), (5, 300), (55, 120), (56, 80), (57, 40)];
    for (i, (id, n)) in box_items.iter().enumerate() {
        put_item(&mut img, s0 + offsets::slot::STORE_ITEMS + i * offsets::ITEM_SLOT_SIZE, *id, *n);
    }

    let materials = [(101, 400), (102, 250), (103, 180), (104, 90), (105, 60)];
    for (i, (id, n)) in materials.iter().enumerate() {
        put_item(&mut img, s0 + offsets::slot::STORE_MATERIALS + i * offsets::ITEM_SLOT_SIZE, *id, *n);
    }

    // Decorations: sgpa index 0..12 resolved to item ids by the item DB.
    let deco_ids = [1001u32, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012];
    for (i, id) in deco_ids.iter().enumerate() {
        put_item(&mut img, s0 + offsets::slot::STORE_DECORATIONS + i * offsets::ITEM_SLOT_SIZE, *id, 3);
    }
    // Every equipment entry starts with -1 (no decoration) in the three slots.
    for i in 0..8 {
        let at = s0 + offsets::slot::EQUIPMENT + i * offsets::slot::EQUIPMENT_STRIDE;
        for d in 0..3 {
            put_u32(&mut img, at + 24 + d * 4, u32::MAX);
        }
    }

    // Guiding lands: six regions unlocked at 65,000, total at the cap.
    for i in 0..6 {
        put_u32(&mut img, s0 + offsets::slot::GL_REGION_LEVELS + i * 4, 65_000);
        img[s0 + offsets::slot::GUIDING_LANDS + 216 + i] = 1;
    }
    put_u32(&mut img, s0 + offsets::slot::GL_LEVEL_TOTAL, 390_000);
    for (i, (monster, level)) in [(79u32, 7u32), (91, 7), (101, 7), (87, 6), (97, 7), (76, 5), (64, 7)].iter().enumerate() {
        let at = s0 + offsets::slot::GL_ANALYSES + i * 24;
        put_u32(&mut img, at, *monster);
        put_u32(&mut img, at + 4, *level);
    }
    // Eight equipment entries so the "used" counter is not zero.
    for i in 0..8 {
        let at = s0 + offsets::slot::EQUIPMENT + i * offsets::slot::EQUIPMENT_STRIDE + offsets::slot::EQUIPMENT_ID;
        put_u32(&mut img, at, 100 + i as u32);
    }

    // Slot 1 — a second hunter, deliberately thinner.
    let s1 = offsets::section3::slot(1);
    put_str(&mut img, s1 + offsets::slot::HUNTER_NAME, 64, "霜见");
    put_u32(&mut img, s1 + offsets::slot::HUNTER_RANK, 412);
    put_u32(&mut img, s1 + offsets::slot::MASTER_RANK, 236);
    put_u32(&mut img, s1 + offsets::slot::ZENI, 4_213_870);
    put_u32(&mut img, s1 + offsets::slot::RESEARCH_POINTS, 214_905);
    put_u32(&mut img, s1 + offsets::slot::PLAYTIME, 742_110);
    put_str(&mut img, s1 + offsets::slot::PALICO_NAME, 64, "白牙");
    for i in 0..6 {
        put_u32(&mut img, s1 + offsets::slot::GL_REGION_LEVELS + i * 4, 20_000 + i as u32 * 3_000);
        img[s1 + offsets::slot::GUIDING_LANDS + 216 + i] = 1;
    }
    put_u32(&mut img, s1 + offsets::slot::GL_LEVEL_TOTAL, 138_000);

    crypto::encrypt(&mut img).expect("encrypt sample");

    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    std::fs::write(&out, &img).expect("write sample");
    println!("wrote {} ({} bytes)", out.display(), img.len());

    // Round-trip it immediately so a broken sample never reaches the UI.
    let mut check = std::fs::read(&out).expect("read back");
    let report = crypto::decrypt(&mut check).expect("decrypt sample");
    println!(
        "verified: hash={} regions={}/{}",
        report.hash_ok,
        report.regions.iter().filter(|r| r.checksum_ok).count(),
        report.regions.len()
    );
}
