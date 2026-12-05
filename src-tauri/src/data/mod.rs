//! Static game-data dictionaries, decoded once and cached for the process.
//!
//! The binaries are embedded so the app has no external file dependencies:
//! * `itemData.itm` — item table (id, category, rarity, flags, prices).
//! * `skillGemParam.sgpa` — decoration slot → item id resolution.
//! * `item_chS.gmd` / `item_eng.gmd` — localised item names.
//! * `CustomFlags.bin` — seven bitmasks classifying every item id
//!   (discoverable / obtainable / slinger ammo / appraisal / unavailable / dummy).

pub mod equipment_db;
pub mod gmd;
pub mod item_db;
pub mod monsters;
pub mod tables;

pub use item_db::{category, CategoryCount, ItemPage, ITEM_DB};
