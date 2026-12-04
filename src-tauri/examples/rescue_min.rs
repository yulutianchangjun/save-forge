//! Conservative rescue: start from a save the game itself wrote (same account,
//! same patch) and touch as little as possible.
//!
//! - hunter identity (name / HR / MR / money / research / playtime) + appearance
//! - item boxes and equipment take the donor's bytes, because the base keeps
//!   template junk there and a used slot needs something decodable
//!
//! Everything else — file header, the 0x200 blocks, palico, quest logs, the
//! global region — stays exactly as the game wrote it.
//!
//! ```text
//! cargo run --release --example rescue_min -- <base> <identity-src> <donor> <out>
//! ```

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{offsets, put_u32, read_name, u32_at, SlotSummary};

fn load(path: &str) -> Vec<u8> {
    let mut raw = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(raw.len(), crypto::SAVE_SIZE, "{path} 不是冰原存档");
    crypto::decrypt(&mut raw).unwrap_or_else(|e| panic!("{path}: {e}"));
    raw
}

fn main() {
    let mut args = std::env::args().skip(1);
    let base_path = args.next().expect("base (game-written) save");
    let ident_path = args.next().expect("identity source");
    let donor_path = args.next().expect("donor with readable item boxes");
    let out_path = args.next().expect("output");

    let mut base = load(&base_path);
    let ident = load(&ident_path);
    let donor = load(&donor_path);

    let base_slot = offsets::section3::slot(0);
    let ident_slot = offsets::section3::slot(0);
    let donor_slot = offsets::section3::slot(0);

    let name = read_name(&ident, ident_slot + 4, 64).unwrap_or_default();
    println!("identity: {name} HR {}", u32_at(&ident, ident_slot + 68));

    // 1. hunter struct (4..96) and appearance (96..264)
    base[base_slot + 4..base_slot + 264]
        .copy_from_slice(&ident[ident_slot + 4..ident_slot + 264]);

    // 2. item boxes + equipment, taken whole from the donor
    let data_start = base_slot + offsets::slot::POUCH_ITEMS;
    let data_end = base_slot
        + offsets::slot::EQUIPMENT
        + offsets::slot::EQUIPMENT_COUNT * offsets::slot::EQUIPMENT_STRIDE;
    let donor_start = donor_slot + offsets::slot::POUCH_ITEMS;
    let donor_end = donor_slot
        + offsets::slot::EQUIPMENT
        + offsets::slot::EQUIPMENT_COUNT * offsets::slot::EQUIPMENT_STRIDE;
    base[data_start..data_end].copy_from_slice(&donor[donor_start..donor_end]);

    // Mark the slot as holding a character. Unused slots keep 0x2204
    // (8708); a played slot carries 0x2206 (8710) — that is what the other
    // save on this machine shows for its character.
    put_u32(&mut base, base_slot, 8710);
    put_u32(&mut base, offsets::section1::LAST_ACTIVE_SLOT, 0);

    crypto::refresh_hash(&mut base);
    crypto::encrypt(&mut base).expect("encrypt");
    std::fs::write(&out_path, &base).expect("write");
    println!("written -> {out_path}");

    let mut check = std::fs::read(&out_path).unwrap();
    let report = crypto::decrypt(&mut check).expect("decrypt back");
    println!("verify: hash_ok={} ", report.hash_ok);
    let active = u32_at(&check, offsets::section1::LAST_ACTIVE_SLOT);
    for slot in 0..3 {
        let s = SlotSummary::read(&check, slot, active);
        println!(
            "  slot{slot} {:?} HR{} MR{} zeni={} items_ok={} gear={}",
            s.name, s.hunter_rank, s.master_rank, s.zeni, s.parse_ok, s.equipment_used
        );
    }
}
