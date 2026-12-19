//! Read-only structural audit: invalid gear residue, index-table consistency,
//! over-limit item stacks. Run on the current save and on old snapshots.

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::data::ITEM_DB;
use mhw_save_forge_lib::model::{i32_at, offsets, u32_at, SlotSummary};

fn main() {
    for path in std::env::args().skip(1) {
        println!("==== {path}");
        let mut raw = match std::fs::read(&path) {
            Ok(v) => v,
            Err(e) => { println!("  read error: {e}"); continue; }
        };
        if raw.len() != crypto::SAVE_SIZE {
            println!("  bad size {}", raw.len());
            continue;
        }
        match crypto::decrypt(&mut raw) {
            Ok(r) => println!("  hash_ok={} regions_ok={}", r.hash_ok, r.regions_match()),
            Err(e) => { println!("  decrypt error: {e}"); continue; }
        }
        let active = u32_at(&raw, offsets::section1::LAST_ACTIVE_SLOT);

        for slot in 0..3usize {
            use offsets::slot as so;
            let base = offsets::section3::slot(slot);
            let s = SlotSummary::read(&raw, slot, active);
            println!(
                "  slot{slot} '{}' hr={} mr={} parse_ok={} invalid_items={} invalid_gear={} gear_used={}",
                s.name, s.hunter_rank, s.master_rank, s.parse_ok, s.invalid_items, s.invalid_gear, s.equipment_used
            );

            let eq = base + so::EQUIPMENT;
            let table = base + so::EQUIPMENT_INDEX_TABLE;
            let count = so::EQUIPMENT_COUNT;

            let mut shown = 0;
            for i in 0..count {
                let at = eq + i * so::EQUIPMENT_STRIDE;
                let cat = u32_at(&raw, at + so::EQUIPMENT_CATEGORY) as i32;
                let ty = u32_at(&raw, at + so::EQUIPMENT_TYPE) as i32;
                let id = u32_at(&raw, at + so::EQUIPMENT_ID);
                if id == 0 {
                    continue;
                }
                let ok = (0..=4).contains(&cat) && (-1..=13).contains(&ty) && id <= 10_000;
                if !ok && shown < 6 {
                    shown += 1;
                    println!(
                        "      invalid gear i={i} cat={cat} type={ty} id={id} sort={} lvl={} table[i]={}",
                        i32_at(&raw, at),
                        u32_at(&raw, at + 16),
                        u32_at(&raw, table + i * 4)
                    );
                }
            }

            let mut sort_bad = 0usize;
            let mut table_bad = 0usize;
            for i in 0..count {
                let sort = i32_at(&raw, eq + i * so::EQUIPMENT_STRIDE);
                let ti = u32_at(&raw, table + i * 4) as usize;
                if !(0..count as i32).contains(&sort)
                    || u32_at(&raw, table + sort as usize * 4) as usize != i
                {
                    sort_bad += 1;
                }
                if ti >= count || i32_at(&raw, eq + ti * so::EQUIPMENT_STRIDE) != i as i32 {
                    table_bad += 1;
                }
            }
            println!("      sort_bad={sort_bad} table_bad={table_bad}");

            let mut over = 0usize;
            for area in offsets::AREAS {
                for i in 0..area.count {
                    let at = base + area.offset + i * offsets::ITEM_SLOT_SIZE;
                    let id = u32_at(&raw, at);
                    let amt = u32_at(&raw, at + 4);
                    if id == 0 || amt == 0 {
                        continue;
                    }
                    if let Some(e) = ITEM_DB.get(id) {
                        if e.carry_limit > 0 && amt > e.carry_limit as u32 {
                            if over < 6 {
                                println!(
                                    "      over-limit: item {} '{}' amt={} limit={} in {}",
                                    id, e.name_chs, amt, e.carry_limit, area.key
                                );
                            }
                            over += 1;
                        }
                    }
                }
            }
            if over > 0 {
                println!("      total over-limit stacks: {over}");
            }
        }
    }
}
