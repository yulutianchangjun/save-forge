//! Item / decoration dictionary, decoded from the embedded game data.
//!
//! Mirrors the reference core's `ItemDB`: the `.itm` table gives ids, categories,
//! rarities, prices and engine flags; `CustomFlags.bin` adds the editor-only
//! classification (obtainable / discoverable / appraisal / unavailable …);
//! `skillGemParam.sgpa` maps a decoration slot index to an item id; the `.gmd`
//! files give localised names at `id * 2`.

use once_cell::sync::Lazy;
use serde::Serialize;

use super::gmd::{strip_style, Gmd};
use super::tables;

/// `itemFlag` bits that matter outside the engine.
pub mod flag {
    pub const PERMANENT_ITEM: u32 = 1 << 0;
    pub const SUPPLY_ITEM: u32 = 1 << 1;
    pub const ITEM_BAR: u32 = 1 << 3;
    pub const FEYSTONE: u32 = 1 << 4;
    pub const LOADOUT_ITEM: u32 = 1 << 5;
    pub const YELLOW_STAR: u32 = 1 << 6;
    pub const PALICO_GADGET: u32 = 1 << 7;
    pub const AMMO_LVL1: u32 = 1 << 8;
    pub const AMMO_LVL2: u32 = 1 << 9;
    pub const AMMO_LVL3: u32 = 1 << 10;
    pub const GLOW_EFFECT: u32 = 1 << 11;
    pub const CARRIABLE: u32 = 1 << 12;
    pub const NO_STORE: u32 = 1 << 13;

    pub const CUSTOM_TRIPLE_Q: u32 = 1 << 25;
    pub const CUSTOM_HARDUMMY: u32 = 1 << 26;
    pub const CUSTOM_UNAVAILABLE: u32 = 1 << 27;
    pub const CUSTOM_APPRAISAL: u32 = 1 << 28;
    pub const CUSTOM_SLINGER_AMMO: u32 = 1 << 29;
    pub const CUSTOM_OBTAINABLE: u32 = 1 << 30;
    pub const CUSTOM_DISCOVERABLE: u32 = 1 << 31;
}

/// Bit positions inside `CustomFlags.bin`.
const FLAG_DISCOVERABLE: usize = 0;
const FLAG_OBTAINABLE: usize = 1;
const FLAG_SLINGER_AMMO: usize = 2;
const FLAG_APPRAISAL: usize = 3;
const FLAG_UNAVAILABLE: usize = 4;
const FLAG_HARDUMMY: usize = 5;
const FLAG_TRIPLE_Q: usize = 6;

/// `itemCategory`.
pub mod category {
    pub const ITEM: u32 = 0;
    pub const MATERIAL: u32 = 1;
    pub const ACCOUNT: u32 = 2;
    pub const AMMO: u32 = 3;
    pub const DECORATION: u32 = 4;
    pub const FURNITURE: u32 = 5;

    pub fn label(value: u32) -> &'static str {
        match value {
            ITEM => "道具",
            MATERIAL => "素材",
            ACCOUNT => "账户道具",
            AMMO => "弹药",
            DECORATION => "装饰品",
            FURNITURE => "家具",
            _ => "未分类",
        }
    }
}

// Ids that share their display name with a sibling; the reference core swaps
// them before looking the name up.
const SURVIVAL_JEWEL_ID: u32 = 2270;
const SMOKE_JEWEL_ID: u32 = 819;
const IGNI_SIGN_ID: u32 = 956;
const HUNTER_RUNESTONE_ID: u32 = 957;
const MEGA_DASH_JUICE_ID: u32 = 19;
const EXHAUST_COATING_ID: u32 = 179;

#[derive(Debug, Clone, Serialize)]
pub struct ItemEntry {
    pub id: u32,
    pub category: u32,
    pub category_label: &'static str,
    pub subtype: u8,
    pub rarity: u8,
    pub carry_limit: u8,
    pub sort_order: u16,
    pub flags: u32,
    pub icon_id: u32,
    pub icon_color: u16,
    pub sell_price: u32,
    pub buy_price: u32,
    pub name_chs: String,
    pub name_eng: String,
    pub obtainable: bool,
    pub discoverable: bool,
    pub appraisal: bool,
    pub unavailable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryCount {
    pub category: u32,
    pub label: &'static str,
    pub total: usize,
    pub obtainable: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemPage {
    pub total: usize,
    pub offset: usize,
    pub items: Vec<ItemEntry>,
    pub categories: Vec<CategoryCount>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecoEntry {
    pub index: usize,
    pub item_id: u32,
    pub size: u32,
    pub skill1: u32,
    pub skill1_level: u32,
    pub skill2: u32,
    pub skill2_level: u32,
}

pub struct ItemDb {
    entries: Vec<ItemEntry>,
    /// Lower-cased haystack per id, for substring search.
    haystack: Vec<String>,
    /// `sgpa` decorations, in slot-index order.
    decorations: Vec<DecoEntry>,
    pub gmd_language_chs: u32,
    pub gmd_language_eng: u32,
    pub flags_loaded: bool,
    pub itm_ok: bool,
    pub sgpa_ok: bool,
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

impl ItemDb {
    fn load() -> Self {
        let mut itm_ok = false;
        let mut entries: Vec<ItemEntry> = Vec::new();

        let chs = Gmd::parse(tables::ITEM_GMD_CHS).ok();
        let eng = Gmd::parse(tables::ITEM_GMD_ENG).ok();
        let (chs_lang, eng_lang) = (
            chs.as_ref().map(|g| g.language_id).unwrap_or(0),
            eng.as_ref().map(|g| g.language_id).unwrap_or(0),
        );

        let flags_loaded = tables::CUSTOM_FLAGS.len() >= tables::FLAG_BLOCKS * tables::FLAG_BLOCK_LEN;

        if tables::ITEM_DATA_ITM.len() > tables::ITM_HEADER_LEN {
            let count = u32_at(tables::ITEM_DATA_ITM, 6) as usize;
            let available = (tables::ITEM_DATA_ITM.len() - tables::ITM_HEADER_LEN) / tables::ITM_ENTRY_LEN;
            itm_ok = count > 0 && count <= available;

            for index in 0..count.min(available) {
                let o = tables::ITM_HEADER_LEN + index * tables::ITM_ENTRY_LEN;
                let e = &tables::ITEM_DATA_ITM[o..o + tables::ITM_ENTRY_LEN];
                let id = u32_at(e, 0);
                let mut cat = u32_at(e, 5);
                let mut fl = u32_at(e, 14);

                if id == MEGA_DASH_JUICE_ID {
                    cat = category::ITEM;
                }
                if id == EXHAUST_COATING_ID {
                    cat = category::AMMO;
                }

                let (mut obtainable, mut discoverable, mut appraisal, mut unavailable) =
                    (false, false, false, false);

                if flags_loaded && id > 0 {
                    let block = |which: usize| -> bool {
                        let base = which * tables::FLAG_BLOCK_LEN;
                        let byte = tables::CUSTOM_FLAGS[base + (id as usize / 8)];
                        byte & (1 << (id % 8)) != 0
                    };
                    discoverable = block(FLAG_DISCOVERABLE);
                    obtainable = block(FLAG_OBTAINABLE);
                    appraisal = block(FLAG_APPRAISAL);
                    unavailable = block(FLAG_UNAVAILABLE);

                    if discoverable {
                        fl |= flag::CUSTOM_DISCOVERABLE;
                    }
                    if obtainable {
                        fl |= flag::CUSTOM_OBTAINABLE;
                    }
                    if appraisal {
                        fl |= flag::CUSTOM_APPRAISAL;
                    }
                    if unavailable {
                        fl |= flag::CUSTOM_UNAVAILABLE;
                    }
                    if block(FLAG_SLINGER_AMMO) {
                        fl |= flag::CUSTOM_SLINGER_AMMO;
                    }
                    if block(FLAG_HARDUMMY) {
                        fl |= flag::CUSTOM_HARDUMMY;
                    }
                    if block(FLAG_TRIPLE_Q) {
                        fl |= flag::CUSTOM_TRIPLE_Q;
                    }
                }

                entries.push(ItemEntry {
                    id,
                    category: cat,
                    category_label: category::label(cat),
                    subtype: e[4],
                    rarity: e[9],
                    carry_limit: e[10],
                    sort_order: u16_at(e, 12),
                    flags: fl,
                    icon_id: u32_at(e, 18),
                    icon_color: u16_at(e, 22),
                    sell_price: u32_at(e, 24),
                    buy_price: u32_at(e, 28),
                    name_chs: String::new(),
                    name_eng: String::new(),
                    obtainable,
                    discoverable,
                    appraisal,
                    unavailable,
                });
            }
        }

        let name_of = |gmd: &Option<Gmd>, index: usize| -> String {
            gmd.as_ref()
                .and_then(|g| g.get(index))
                .map(strip_style)
                .unwrap_or_default()
        };

        for entry in entries.iter_mut() {
            let adjusted = adjust_item_id(entry.id) as usize * 2;
            entry.name_chs = name_of(&chs, adjusted);
            entry.name_eng = name_of(&eng, adjusted);
            if entry.name_chs.is_empty() {
                entry.name_chs = entry.name_eng.clone();
            }
        }

        let haystack = entries
            .iter()
            .map(|e| {
                format!(
                    "{} {} {} {}",
                    e.id,
                    e.name_chs.to_lowercase(),
                    e.name_eng.to_lowercase(),
                    e.category_label
                )
            })
            .collect();

        let mut decorations = Vec::new();
        let mut sgpa_ok = false;
        if tables::SKILL_GEM_SGPA.len() > tables::SGPA_HEADER_LEN {
            let count = u32_at(tables::SKILL_GEM_SGPA, 6) as usize;
            let available = (tables::SKILL_GEM_SGPA.len() - tables::SGPA_HEADER_LEN) / tables::SGPA_ENTRY_LEN;
            sgpa_ok = count > 0 && count <= available;
            for index in 0..count.min(available) {
                let o = tables::SGPA_HEADER_LEN + index * tables::SGPA_ENTRY_LEN;
                let e = &tables::SKILL_GEM_SGPA[o..o + tables::SGPA_ENTRY_LEN];
                decorations.push(DecoEntry {
                    index,
                    item_id: u32_at(e, 0),
                    size: u32_at(e, 8),
                    skill1: u32_at(e, 12),
                    skill1_level: u32_at(e, 16),
                    skill2: u32_at(e, 20),
                    skill2_level: u32_at(e, 24),
                });
            }
        }

        ItemDb {
            entries,
            haystack,
            decorations,
            gmd_language_chs: chs_lang,
            gmd_language_eng: eng_lang,
            flags_loaded,
            itm_ok,
            sgpa_ok,
        }
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn all(&self) -> &[ItemEntry] {
        &self.entries
    }

    pub fn get(&self, id: u32) -> Option<&ItemEntry> {
        self.entries.get(id as usize)
    }

    /// Display name for an item id, falling back to a synthetic label.
    pub fn name(&self, id: u32) -> String {
        match self.get(id) {
            Some(e) if !e.name_chs.is_empty() => e.name_chs.clone(),
            Some(e) if !e.name_eng.is_empty() => e.name_eng.clone(),
            _ => format!("未知物品 #{id}"),
        }
    }

    pub fn decorations(&self) -> &[DecoEntry] {
        &self.decorations
    }

    pub fn deco_item_id(&self, index: i32) -> Option<u32> {
        if index < 0 {
            return None;
        }
        self.decorations.get(index as usize).map(|d| d.item_id)
    }

    pub fn category_counts(&self) -> Vec<CategoryCount> {
        let mut out = Vec::new();
        for cat in [
            category::ITEM,
            category::MATERIAL,
            category::AMMO,
            category::DECORATION,
            category::FURNITURE,
            category::ACCOUNT,
        ] {
            let subset: Vec<&ItemEntry> = self.entries.iter().filter(|e| e.category == cat).collect();
            out.push(CategoryCount {
                category: cat,
                label: category::label(cat),
                total: subset.len(),
                obtainable: subset.iter().filter(|e| e.obtainable).count(),
            });
        }
        out
    }

    /// Paginated search. `query` matches id, Chinese name or English name;
    /// `category` = `None` keeps everything.
    /// `group = Some("gems")` keeps only the "gem" materials (宝玉 / 红玉 / 天玉 …),
    /// which share no category of their own.
    pub fn search(
        &self,
        query: &str,
        category: Option<u32>,
        group: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> ItemPage {
        let needle = query.trim().to_lowercase();
        let limit = limit.clamp(1, 500);
        let gems_only = group == Some("gems");

        let hits: Vec<&ItemEntry> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                if e.id == 0 {
                    return false;
                }
                if gems_only && !is_gem(e) {
                    return false;
                }
                if let Some(cat) = category {
                    if e.category != cat {
                        return false;
                    }
                }
                if needle.is_empty() {
                    return true;
                }
                self.haystack[*i].contains(&needle)
            })
            .map(|(_, e)| e)
            .collect();

        let total = hits.len();
        let items = hits.into_iter().skip(offset).take(limit).cloned().collect();
        ItemPage { total, offset, items, categories: self.category_counts() }
    }
}

/// “宝玉”类素材：名称含「玉」，且排除强化用的铠玉（Armor Sphere）。
/// 这一组没有自己的 itemCategory，只能按名字归类。
fn is_gem(entry: &ItemEntry) -> bool {
    entry.category == category::MATERIAL
        && entry.name_chs.contains('玉')
        && !entry.name_eng.to_lowercase().contains("armor sphere")
}

pub fn adjust_item_id(id: u32) -> u32 {
    match id {
        SURVIVAL_JEWEL_ID => SMOKE_JEWEL_ID,
        SMOKE_JEWEL_ID => SURVIVAL_JEWEL_ID,
        IGNI_SIGN_ID => HUNTER_RUNESTONE_ID,
        HUNTER_RUNESTONE_ID => IGNI_SIGN_ID,
        other => other,
    }
}

pub static ITEM_DB: Lazy<ItemDb> = Lazy::new(ItemDb::load);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_is_decoded() {
        let db = &*ITEM_DB;
        assert!(db.itm_ok, "itm table must parse");
        assert!(db.sgpa_ok, "sgpa table must parse");
        assert!(db.flags_loaded, "custom flags must be present");
        assert_eq!(db.count(), 2775);
        assert!(db.decorations().len() > 100);
        assert!(db.get(0).is_some());
        assert_eq!(db.name(1), "回复药");
        assert!(db.get(1).unwrap().obtainable);
    }

    #[test]
    fn search_matches_id_and_names() {
        let db = &*ITEM_DB;
        let page = db.search("回复药", None, None, 0, 10);
        assert!(page.total >= 1);
        assert!(page.items.iter().any(|e| e.name_chs.contains("回复药")));

        let by_id = db.search("1", Some(category::ITEM), None, 0, 5);
        assert!(by_id.total >= 1);

        let deco = db.search("", Some(category::DECORATION), None, 0, 5);
        assert_eq!(deco.items.len(), 5, "page size is respected");
        assert!(deco.total > 5, "there are more decorations than one page");
        assert!(deco.items.iter().all(|e| e.category == category::DECORATION));
        assert!(deco.categories.iter().any(|c| c.category == category::DECORATION));

        let gems = db.search("", None, Some("gems"), 0, 200);
        assert!(gems.total >= 30, "the gem group spans every 宝玉/红玉/天玉 variant");
        assert!(gems.items.iter().all(|e| e.name_chs.contains('玉')));
        assert!(
            !gems.items.iter().any(|e| e.name_eng.to_lowercase().contains("armor sphere")),
            "armor spheres are excluded from the gem group"
        );
        assert!(gems.items.iter().any(|e| e.name_chs.contains("零玉")));
        assert!(gems.items.iter().any(|e| e.name_chs.contains("天玉")));
    }
}
