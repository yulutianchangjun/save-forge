//! The embedded game-data blobs.
//!
//! Paths are resolved at compile time; `cargo` re-runs the build when the files
//! change. Keeping them inside the binary means the shipped app cannot drift
//! away from its own dictionaries.

pub const ITEM_DATA_ITM: &[u8] = include_bytes!("../../assets/gamedata/itemData.itm");
pub const SKILL_GEM_SGPA: &[u8] = include_bytes!("../../assets/gamedata/skillGemParam.sgpa");
pub const CUSTOM_FLAGS: &[u8] = include_bytes!("../../assets/gamedata/CustomFlags.bin");
pub const ITEM_GMD_CHS: &[u8] = include_bytes!("../../assets/gamedata/item_chS.gmd");
pub const ITEM_GMD_ENG: &[u8] = include_bytes!("../../assets/gamedata/item_eng.gmd");

/// `itm` header: `{ u32 magic1; u16 magic2; u32 entry_count; }`, then 32 B entries.
pub const ITM_HEADER_LEN: usize = 10;
pub const ITM_ENTRY_LEN: usize = 32;

/// `sgpa` header: `{ u32 magic1; u16 magic2; u32 entry_count; }`, then 28 B entries.
pub const SGPA_HEADER_LEN: usize = 10;
pub const SGPA_ENTRY_LEN: usize = 28;

/// 7 bitmask blocks of 400 B — one bit per item id.
pub const FLAG_BLOCKS: usize = 7;
pub const FLAG_BLOCK_LEN: usize = 400;
