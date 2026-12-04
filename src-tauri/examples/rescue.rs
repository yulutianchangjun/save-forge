//! Rescue tool: rebuild a loadable save from a damaged one.
//!
//! A damaged file still holds readable data in the first ~8 KB of each slot
//! (name, HR/MR, money, research points, appearance, guild card). The item and
//! equipment blocks below that are not recoverable, so this tool transplants
//! the readable fields into a *structurally valid* save — the one the game
//! wrote itself when it rejected the damaged file — and re-encrypts.
//!
//! ```text
//! cargo run --release --example rescue -- <valid-base> <damaged> <out>
//! ```
//!
//! Everything outside the transplanted fields comes from `valid-base`, so the
//! result is a normal save the game accepts: characters keep their rank, money
//! and appearance, with empty boxes.

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{offsets, put_u32, read_name, u32_at, SlotSummary};

/// Version word the game writes for a slot that holds a character.
const SLOT_VERSION_USED: u32 = 8710;
/// Copy range: `unknown0` up to the end of the guild card. Everything in here
/// decodes correctly even in a damaged file.
const HEAD_START: usize = 0;
const HEAD_END: usize = 8477;

fn load(path: &str) -> Vec<u8> {
    let mut raw = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(raw.len(), crypto::SAVE_SIZE, "{path} 不是冰原存档");
    crypto::decrypt(&mut raw).unwrap_or_else(|e| panic!("{path}: {e}"));
    raw
}

fn main() {
    let mut args = std::env::args().skip(1);
    let base_path = args.next().expect("valid base save");
    let src_path = args.next().expect("damaged save");
    let out_path = args.next().expect("output path");

    let mut base = load(&base_path);
    let src = load(&src_path);

    let mut transplanted = 0;
    let mut first_used: Option<u32> = None;

    for slot in 0..3usize {
        let at = offsets::section3::slot(slot);
        let name = read_name(&src, at + 4, 64).unwrap_or_default();
        let is_used = !name.is_empty() && name != "PLAYER 1";
        if !is_used {
            println!("slot{slot}: 空槽，保留基底");
            continue;
        }

        base[at + HEAD_START..at + HEAD_END]
            .copy_from_slice(&src[at + HEAD_START..at + HEAD_END]);
        put_u32(&mut base, at, SLOT_VERSION_USED);

        transplanted += 1;
        if first_used.is_none() {
            first_used = Some(slot as u32);
        }
        println!("slot{slot}: 移植 {name} (HR {})", u32_at(&src, at + 68));
    }

    // Slots the base marks as unused keep template bytes where the item boxes
    // live. A transplanted character needs a decodable body, so such slots take
    // the body of the first usable slot (the item boxes start empty-handed,
    // which is exactly what a rescue should leave behind).
    if let Some(donor) = first_used {
        let d = offsets::section3::slot(donor as usize);
        let len = offsets::section3::SLOT_PAYLOAD;
        let body = base[d + HEAD_END..d + len].to_vec();
        for slot in 0..3usize {
            if slot as u32 == donor {
                continue;
            }
            let at = offsets::section3::slot(slot);
            let name = read_name(&src, at + 4, 64).unwrap_or_default();
            if name.is_empty() || name == "PLAYER 1" {
                continue;
            }
            let probe = SlotSummary::read(&base, slot, 0);
            if probe.parse_ok {
                continue;
            }
            base[at + HEAD_END..at + len].copy_from_slice(&body);
            println!("slot{slot}: 身体区不可读，改用槽位 {} 的可读结构", donor + 1);
        }
    }

    if transplanted == 0 {
        panic!("源文件里没有可识别的角色");
    }

    if let Some(slot) = first_used {
        put_u32(&mut base, offsets::section1::LAST_ACTIVE_SLOT, slot);
    }
    let _ = first_used;

    // The header carries the Steam account; keep the owner of the damaged file
    // or the game refuses the save.
    base[..crypto::HEADER_LEN].copy_from_slice(&src[..crypto::HEADER_LEN]);

    crypto::refresh_hash(&mut base);
    crypto::encrypt(&mut base).expect("encrypt");
    std::fs::write(&out_path, &base).expect("write output");
    println!("written -> {out_path}");

    // Read back: the app must be able to open what we just produced.
    let mut check = std::fs::read(&out_path).expect("read back");
    let report = crypto::decrypt(&mut check).expect("decrypt back");
    println!("verify: hash_ok={} regions_match={}", report.hash_ok, report.regions_match());
    let active = u32_at(&check, offsets::section1::LAST_ACTIVE_SLOT);
    for slot in 0..3usize {
        let s = SlotSummary::read(&check, slot, active);
        println!(
            "  slot{slot} {:?} HR{}/MR{} zeni={} playtime={}s",
            s.name, s.hunter_rank, s.master_rank, s.zeni, s.playtime_seconds
        );
    }
}
