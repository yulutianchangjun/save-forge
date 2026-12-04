//! Dev helper: score a save / backup file the same way the app does on open.
//!
//! ```text
//! cargo run --release --example inspect -- <file> [<file> ...]
//! ```

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{u32_at, SlotSummary, offsets};

fn main() {
    for path in std::env::args().skip(1) {
        println!("==== {path}");
        let raw = match std::fs::read(&path) {
            Ok(v) => v,
            Err(e) => {
                println!("  read error: {e}");
                continue;
            }
        };
        println!("  size = {}", raw.len());
        if raw.len() != crypto::SAVE_SIZE {
            println!("  !! wrong size, expected {}", crypto::SAVE_SIZE);
        }

        let magic_before = u32_at(&raw, offsets::header::MAGIC);
        let mut image = raw.clone();
        match crypto::decrypt(&mut image) {
            Ok(report) => {
                println!("  hash_ok={} regions_match={}", report.hash_ok, report.regions_match());
                for r in &report.regions {
                    println!(
                        "    region slot={} offset=0x{:X} len={} block_match={}",
                        r.slot, r.offset, r.length, r.checksum_ok
                    );
                }
            }
            Err(e) => {
                println!("  decrypt failed: {e} (magic before decrypt = 0x{magic_before:X})");
                continue;
            }
        }

        let active = u32_at(&image, offsets::section1::LAST_ACTIVE_SLOT);
        println!("  magic after decrypt = {} last_active_slot = {active}", u32_at(&image, offsets::header::MAGIC));
        for slot in 0..3 {
            let s: SlotSummary = SlotSummary::read(&image, slot, active);
            let box0 = s.areas.first().map(|a| (a.used, a.total)).unwrap_or((0, 0));
            println!(
                "  slot{slot} name={:?} palico={:?} hr={} mr={} zeni={} box_used={}/{} gear_used={} invalid_items={} invalid_gear={} parse_ok={}",
                s.name,
                s.palico_name,
                s.hunter_rank,
                s.master_rank,
                s.zeni,
                box0.0,
                box0.1,
                s.equipment_used,
                s.invalid_items,
                s.invalid_gear,
                s.parse_ok
            );
        }
    }
}
