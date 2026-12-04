//! Dry run of the pre-save validation: reports how many entries it would
//! rewrite, without touching any file.
//!
//! ```text
//! cargo run --release --example validate -- <SAVEDATA1000> [...]
//! ```

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{edit, SlotSummary, u32_at};

fn main() {
    for path in std::env::args().skip(1) {
        let mut image = std::fs::read(&path).expect("read");
        crypto::decrypt(&mut image).expect("decrypt");
        let active = u32_at(&image, mhw_save_forge_lib::model::offsets::section1::LAST_ACTIVE_SLOT);
        println!("== {path}");
        for slot in 0..3 {
            let s = SlotSummary::read(&image, slot, active);
            println!("  slot{slot} {:?} parse_ok={}", s.name, s.parse_ok);
        }
        let before = image.clone();
        let fixed = edit::validate_save(&mut image);
        let diff = before
            .iter()
            .zip(image.iter())
            .filter(|(a, b)| a != b)
            .count();
        println!("  validation would rewrite {fixed} entries ({diff} bytes)");
    }
}
