//! Dev helper: patch one little-endian u32 in a save and re-seal it, so the
//! write path can be tested with the smallest possible change.
//!
//! ```text
//! cargo run --release --example patch_u32 -- <in> <offset> <value> <out>
//! ```

use mhw_save_forge_lib::crypto;
use mhw_save_forge_lib::model::{put_u32, u32_at};

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("input");
    let offset: usize = usize::from_str_radix(
        args.next().expect("offset").trim_start_matches("0x"),
        16,
    )
    .expect("hex offset");
    let value: u32 = args.next().expect("value").parse().expect("u32 value");
    let output = args.next().expect("output");

    let original = std::fs::read(&input).expect("read");
    let mut image = original.clone();
    crypto::decrypt(&mut image).expect("decrypt");

    let before = u32_at(&image, offset);
    put_u32(&mut image, offset, value);
    println!("offset 0x{offset:X}: {before} -> {value}");

    crypto::refresh_hash(&mut image);
    crypto::encrypt(&mut image).expect("encrypt");
    std::fs::write(&output, &image).expect("write");

    let diff = original
        .iter()
        .zip(image.iter())
        .filter(|(a, b)| a != b)
        .count();
    println!("written {output}; {diff} bytes differ from the original");
}
