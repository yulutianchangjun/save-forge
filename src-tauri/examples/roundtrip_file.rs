//! Dev helper: prove that opening and re-saving an untouched save reproduces
//! the original file byte for byte.
//!
//! ```text
//! cargo run --release --example roundtrip_file -- <SAVEDATA1000> [...]
//! ```

use mhw_save_forge_lib::crypto;

fn main() {
    for path in std::env::args().skip(1) {
        let original = std::fs::read(&path).expect("read");
        let mut work = original.clone();
        crypto::decrypt(&mut work).expect("decrypt");
        crypto::refresh_hash(&mut work);
        let report = crypto::encrypt(&mut work).expect("encrypt");

        let same = work == original;
        println!("{path}");
        println!("  byte identical after decrypt → encrypt: {same}");
        println!("  hash_ok={} block_match={}", report.hash_ok, report.regions_match());
        if !same {
            let diff: Vec<usize> = original
                .iter()
                .zip(work.iter())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| i)
                .take(8)
                .collect();
            let total = original.iter().zip(work.iter()).filter(|(a, b)| a != b).count();
            println!("  {total} differing bytes, first at {diff:#X?}");
        }
    }
}
