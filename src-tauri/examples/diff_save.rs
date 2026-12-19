//! Print decrypted byte ranges where two saves differ.
//!
//! ```text
//! cargo run --example diff_save -- <before> <after>
//! ```

use mhw_save_forge_lib::crypto;

fn main() {
    let mut args = std::env::args().skip(1);
    let a_path = args.next().expect("save a");
    let b_path = args.next().expect("save b");

    let mut a = std::fs::read(&a_path).expect("read a");
    let mut b = std::fs::read(&b_path).expect("read b");
    crypto::decrypt(&mut a).expect("decrypt a");
    crypto::decrypt(&mut b).expect("decrypt b");

    if a.len() != b.len() {
        println!("length differs: {} vs {}", a.len(), b.len());
        return;
    }

    let mut ranges = Vec::new();
    let mut i = 0;
    while i < a.len() {
        if a[i] == b[i] {
            i += 1;
            continue;
        }
        let start = i;
        let mut last = i;
        let mut j = i + 1;
        while j < a.len() {
            if a[j] != b[j] {
                last = j;
                j += 1;
            } else if j - last <= 32 {
                j += 1;
            } else {
                break;
            }
        }
        ranges.push((start, last));
        i = last + 1;
    }

    println!("{a_path}  ->  {b_path}");
    println!("{} differing range(s)", ranges.len());
    for (start, last) in ranges.iter().take(80) {
        let len = last - start + 1;
        let show = len.min(24);
        let a_hex: Vec<String> = a[*start..*start + show].iter().map(|v| format!("{v:02X}")).collect();
        let b_hex: Vec<String> = b[*start..*start + show].iter().map(|v| format!("{v:02X}")).collect();
        println!("  0x{start:X}..0x{last:X}  ({len} bytes)");
        println!("    before {}", a_hex.join(" "));
        println!("    after  {}", b_hex.join(" "));
    }
}
