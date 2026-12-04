//! Compares the checksum block stored in a save against the one our port of
//! `GenerateSlotChecksum` produces from the *decrypted* payload.
//!
//! If a file the game accepts satisfies `stored == recomputed` for all four
//! regions, the algorithm is right and the block is what the game validates.
//! A mismatch means either the decryption or the checksum port is off, and the
//! per-region breakdown below says which.

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{offsets, SlotSummary};

fn main() {
    let path = std::env::args().nth(1).expect("usage: analyze <SAVEDATA1000>");
    let raw = std::fs::read(&path).expect("read save");

    let mut image = raw.clone();
    let report = crypto::decrypt(&mut image).expect("decrypt");
    println!("file            {}", path);
    println!(
        "header          hash_ok={} regions_match={}",
        report.hash_ok,
        report.regions_match()
    );

    for (offset, length, slot) in crypto::REGIONS {
        let stored = &image[offset + length..offset + length + crypto::CHECKSUM_LEN];
        let recomputed = crypto::checksum_block(&image, offset, length, slot);
        let diff = stored
            .iter()
            .zip(recomputed.iter())
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "region off=0x{offset:X} len=0x{length:X} slot={slot} block_diff={diff}/512 stored={:02X?} calc={:02X?}",
            &stored[..4],
            &recomputed[..4]
        );
    }

    let active = mhw_save_forge_lib::model::u32_at(&image, offsets::section1::LAST_ACTIVE_SLOT);
    for i in 0..3usize {
        let summary = SlotSummary::read(&image, i, active);
        println!(
            "slot{i}           name={:?} hr={} mr={} zeni={} parse_ok={} invalid_items={} items_used={:?}",
            summary.name,
            summary.hunter_rank,
            summary.master_rank,
            summary.zeni,
            summary.parse_ok,
            summary.invalid_items,
            summary.areas.iter().map(|a| a.used).collect::<Vec<_>>()
        );
    }

    // First few item-box entries of slot 0, straight from the region.
    let base = offsets::section3::slot(0);
    let store = base + offsets::slot::STORE_ITEMS;
    print!("box_items[0..8] ");
    for i in 0..8 {
        let at = store + i * 8;
        let id = mhw_save_forge_lib::model::u32_at(&image, at);
        let amount = mhw_save_forge_lib::model::u32_at(&image, at + 4);
        print!("({id},{amount}) ");
    }
    println!();
}
