//! Byte offsets into the decrypted `SAVEDATA1000` image.
//!
//! Derived from the packed C layout of the reference core
//! (`types/mhw_save.h`) by `tools/extract_layout.py`; the script also proves the
//! numbers by reproducing `sizeof(mhw_ib_save) == 11_284_704` and
//! `sizeof(mhw_save_slot) == 2_136_768` exactly. See [`tests`] for the guards.

/// File header (64 bytes).
pub mod header {
    pub const LEN: usize = 0x40;
    pub const MAGIC: usize = 0x00;
    pub const HASH: usize = 0x0C;
    pub const HASH_LEN: usize = 20;
    /// File size minus the header.
    pub const DATA_SIZE: usize = 0x20;
    pub const STEAM_ID: usize = 0x28;
}

/// Section table: four absolute u64 offsets follow the header.
pub mod sections {
    pub const OFFSETS: usize = 0x40;
    pub const SECTION0: usize = 0x60;
    pub const SECTION1: usize = 0x300_070;
    pub const SECTION2: usize = 0x301_080;
    pub const SECTION3: usize = 0x301_0C8;
}

/// `mhw_section1` — global settings.
pub mod section1 {
    pub const LAST_ACTIVE_SLOT: usize = super::sections::SECTION1 + 20;
}

/// `mhw_section3` — the three hunter slots.
pub mod section3 {
    pub const HEADER_LEN: usize = 16;
    pub const SAVES: usize = super::sections::SECTION3 + HEADER_LEN; // 0x3010D8
    pub const SLOT_COUNT: usize = 3;
    /// `sizeof(mhw_save_slot)`, checksum block included.
    pub const SLOT_STRIDE: usize = 2_136_768; // 0x209AC0
    /// AES payload of a slot; the trailing 0x200 bytes hold its checksum block.
    pub const SLOT_PAYLOAD: usize = SLOT_STRIDE - 0x200; // 0x2098C0

    #[inline]
    pub fn slot(index: usize) -> usize {
        SAVES + index * SLOT_STRIDE
    }
}

/// Offsets inside one `mhw_save_slot`.
pub mod slot {
    pub const HUNTER: usize = 4;
    pub const HUNTER_NAME: usize = HUNTER;
    pub const HUNTER_NAME_LEN: usize = 64;
    pub const HUNTER_RANK: usize = HUNTER + 64;
    pub const MASTER_RANK: usize = HUNTER + 68;
    pub const ZENI: usize = HUNTER + 72;
    pub const RESEARCH_POINTS: usize = HUNTER + 76;
    pub const HUNTER_RANK_XP: usize = HUNTER + 80;
    pub const MASTER_RANK_XP: usize = HUNTER + 84;
    pub const PLAYTIME: usize = HUNTER + 88;

    /// `item_pouch` (616 B): 24 items, 16 ammo, 296 padding.
    pub const ITEM_POUCH: usize = 1_138_840;
    pub const POUCH_ITEMS: usize = ITEM_POUCH;
    pub const POUCH_ITEM_COUNT: usize = 24;
    pub const POUCH_AMMO: usize = ITEM_POUCH + 24 * 8;
    pub const POUCH_AMMO_COUNT: usize = 16;

    /// `storage` (17_200 B): item box, ammo box, material box, decoration box.
    pub const STORAGE: usize = 1_139_456;
    pub const STORE_ITEMS: usize = STORAGE;
    pub const STORE_ITEM_COUNT: usize = 200;
    pub const STORE_AMMO: usize = STORAGE + 200 * 8;
    pub const STORE_AMMO_COUNT: usize = 200;
    pub const STORE_MATERIALS: usize = STORAGE + 400 * 8;
    pub const STORE_MATERIAL_COUNT: usize = 1250;
    pub const STORE_DECORATIONS: usize = STORAGE + (400 + 1250) * 8;
    pub const STORE_DECORATION_COUNT: usize = 500;

    /// `mhw_equipment equipment[2500]`, 126 B each: sort(0) cat(4) type(8) id(12).
    pub const EQUIPMENT: usize = 1_156_656;
    pub const EQUIPMENT_COUNT: usize = 2500;
    /// `equipment_index_table[2500]`: the inverse map of `equipment[].sort_index`.
    pub const EQUIPMENT_INDEX_TABLE: usize = 1_693_416;
    pub const EQUIPMENT_STRIDE: usize = 126;
    pub const EQUIPMENT_CATEGORY: usize = 4;
    pub const EQUIPMENT_TYPE: usize = 8;
    pub const EQUIPMENT_ID: usize = 12;

    pub const PALICO_NAME: usize = 1_757_139;

    /// `mhw_guiding_lands` (1440 B).
    pub const GUIDING_LANDS: usize = 2_123_887;
    pub const GL_REGION_LEVELS: usize = GUIDING_LANDS + 4;
    pub const GL_REGION_COUNT: usize = 8;
    pub const GL_LEVEL_TOTAL: usize = GUIDING_LANDS + 36;
    pub const GL_ANALYSES: usize = GUIDING_LANDS + 224;
    pub const GL_ANALYSIS_COUNT: usize = 8;
}

/// `mhw_item_slot`: `{ u32 id; u32 amount; }`.
pub const ITEM_SLOT_SIZE: usize = 8;

/// Item-box regions that a save slot exposes, in the reference core's order.
pub struct Area {
    pub key: &'static str,
    pub offset: usize,
    pub count: usize,
}

pub const AREAS: [Area; 6] = [
    Area { key: "pouch_items", offset: slot::POUCH_ITEMS, count: slot::POUCH_ITEM_COUNT },
    Area { key: "pouch_ammo", offset: slot::POUCH_AMMO, count: slot::POUCH_AMMO_COUNT },
    Area { key: "box_items", offset: slot::STORE_ITEMS, count: slot::STORE_ITEM_COUNT },
    Area { key: "box_ammo", offset: slot::STORE_AMMO, count: slot::STORE_AMMO_COUNT },
    Area { key: "box_materials", offset: slot::STORE_MATERIALS, count: slot::STORE_MATERIAL_COUNT },
    Area { key: "box_decorations", offset: slot::STORE_DECORATIONS, count: slot::STORE_DECORATION_COUNT },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_geometry_matches_the_reference_core() {
        assert_eq!(section3::SAVES, 0x30_10D8);
        assert_eq!(section3::SLOT_STRIDE, 0x20_9AC0);
        assert_eq!(section3::SLOT_PAYLOAD, 0x20_98C0);
        assert_eq!(section3::slot(1), 0x50_AB98);
        assert_eq!(section3::slot(2), 0x71_4658);
    }

    #[test]
    fn every_offset_stays_inside_the_image() {
        let limit = crate::crypto::SAVE_SIZE;
        let last_slot_tail = section3::slot(2) + section3::SLOT_STRIDE;
        assert_eq!(last_slot_tail, 0x91_E118);
        assert!(last_slot_tail <= limit);
        for area in AREAS {
            assert!(area.offset + area.count * ITEM_SLOT_SIZE <= limit);
        }
        assert!(slot::EQUIPMENT + slot::EQUIPMENT_COUNT * slot::EQUIPMENT_STRIDE < limit);
        assert!(slot::GUIDING_LANDS + 1440 <= limit);
    }
}
