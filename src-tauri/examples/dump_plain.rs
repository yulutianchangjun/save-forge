//! Dev helper: decrypt a save and write the plain image next to it, so the
//! checksum maths can be inspected outside the app.
//!
//! ```text
//! cargo run --example dump_plain -- <SAVEDATA1000> <out.bin>
//! ```

use mhw_save_forge_lib::crypto;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("input path");
    let output = args.next().expect("output path");
    let mut raw = std::fs::read(&input).expect("read input");
    let report = crypto::decrypt(&mut raw).expect("decrypt");
    std::fs::write(&output, &raw).expect("write plain");
    println!("plain -> {output}");
    println!("hash_ok={}", report.hash_ok);
    for r in &report.regions {
        println!("region slot={} offset=0x{:X} len={} checksum_ok={}", r.slot, r.offset, r.length, r.checksum_ok);
    }
}
