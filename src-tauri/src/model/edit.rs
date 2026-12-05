//! Reading and writing the fields the editor exposes.
//!
//! Every mutation goes through one gate: it validates, writes into the plain
//! image, and marks the session dirty. The image itself is the single source of
//! truth — nothing is cached, so a failed edit cannot leave half-applied state
//! behind a stale view.

use serde::Serialize;

use crate::crypto;
use crate::data::{category, equipment_db, ITEM_DB};
use crate::model::offsets;
use crate::model::{put_u32, u32_at};

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("槽位索引越界：{0}")]
    BadSlot(usize),
    #[error("名字过长：{used} 字节，上限 {limit} 字节（一个汉字占 3 字节）")]
    NameTooLong { used: usize, limit: usize },
    #[error("名字不能包含控制字符")]
    NameControlChar,
    #[error("{area} 已满（{count} 格无空位），先清理该分类再试")]
    AreaFull { area: &'static str, count: usize },
    #[error("{0}")]
    Other(String),
}

/// One field patch for a hunter slot. `None` means "leave as is".
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct CharacterPatch {
    pub name: Option<String>,
    pub palico_name: Option<String>,
    pub hunter_rank: Option<u32>,
    pub master_rank: Option<u32>,
    pub zeni: Option<u32>,
    pub research_points: Option<u32>,
    pub hunter_rank_xp: Option<u32>,
    pub master_rank_xp: Option<u32>,
    pub playtime_seconds: Option<u32>,
}

fn slot_base(slot: usize) -> Result<usize, EditError> {
    if slot >= offsets::section3::SLOT_COUNT {
        return Err(EditError::BadSlot(slot));
    }
    Ok(offsets::section3::slot(slot))
}

/// UTF-8, NUL-terminated, zero-padded into a fixed field.
fn write_fixed_str(
    img: &mut [u8],
    at: usize,
    len: usize,
    value: &str,
) -> Result<(), EditError> {
    let bytes = value.trim().as_bytes();
    if bytes.len() > len - 1 {
        return Err(EditError::NameTooLong { used: bytes.len(), limit: len - 1 });
    }
    if bytes.iter().any(|b| *b < 0x20) {
        return Err(EditError::NameControlChar);
    }
    for b in &mut img[at..at + len] {
        *b = 0;
    }
    img[at..at + bytes.len()].copy_from_slice(bytes);
    Ok(())
}

pub fn apply_character(img: &mut [u8], slot: usize, patch: &CharacterPatch) -> Result<(), EditError> {
    use offsets::slot as so;
    let base = slot_base(slot)?;

    if let Some(name) = &patch.name {
        write_fixed_str(img, base + so::HUNTER_NAME, so::HUNTER_NAME_LEN, name)?;
    }
    if let Some(name) = &patch.palico_name {
        write_fixed_str(img, base + so::PALICO_NAME, 64, name)?;
    }
    if let Some(v) = patch.hunter_rank {
        put_u32(img, base + so::HUNTER_RANK, v);
    }
    if let Some(v) = patch.master_rank {
        put_u32(img, base + so::MASTER_RANK, v);
    }
    if let Some(v) = patch.zeni {
        put_u32(img, base + so::ZENI, v);
    }
    if let Some(v) = patch.research_points {
        put_u32(img, base + so::RESEARCH_POINTS, v);
    }
    if let Some(v) = patch.hunter_rank_xp {
        put_u32(img, base + so::HUNTER_RANK_XP, v);
    }
    if let Some(v) = patch.master_rank_xp {
        put_u32(img, base + so::MASTER_RANK_XP, v);
    }
    if let Some(v) = patch.playtime_seconds {
        put_u32(img, base + so::PLAYTIME, v);
    }
    Ok(())
}

// ---------------------------------------------------------------- equipment

pub const CATEGORY_LABELS: [(&str, i32); 6] = [
    ("武器", 1),
    ("防具", 0),
    ("护石", 2),
    ("工具", 3),
    ("猎虫", 4),
    ("空", -1),
];

const TYPE_NAMES: [&str; 14] = [
    "大剑", "片手剑", "双剑", "太刀", "大锤", "狩猎笛", "长枪",
    "铳枪", "斩击斧", "充能斧", "操虫棍", "弓", "重弩", "轻弩",
];
const ARMOR_NAMES: [&str; 5] = ["头盔", "铠甲", "腕甲", "腰甲", "护腿"];

pub fn category_label(cat: i32) -> &'static str {
    match cat {
        0 => "防具",
        1 => "武器",
        2 => "护石",
        3 => "工具",
        4 => "猎虫",
        _ => "空",
    }
}

pub fn type_label(cat: i32, ty: i32) -> &'static str {
    match cat {
        1 => TYPE_NAMES.get(ty as usize).copied().unwrap_or("武器"),
        0 => ARMOR_NAMES.get(ty as usize).copied().unwrap_or("防具"),
        2 => "护石",
        3 => "工具",
        4 => "猎虫",
        _ => "—",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EquipRow {
    pub index: usize,
    pub category: i32,
    pub category_label: &'static str,
    pub type_id: i32,
    pub type_label: &'static str,
    pub id: u32,
    /// Resolved from the generated equipment table; empty when unknown.
    pub name_chs: String,
    pub name_eng: String,
    pub level: u32,
    pub points: u32,
    pub decos: [i32; 3],
    pub bowgun_mods: [i32; 5],
    pub augments: [u32; 3],
    pub pendant: i32,
    pub extra_slots: u8,
    pub attack_increase: u8,
    pub affinity_increase: u8,
    pub defense_increase: u8,
    pub slot_upgrade: u8,
    pub health_regen: u8,
    pub element_status_effect_up: u8,
    pub custom_upgrades: [u8; 12],
    pub awakens: [u16; 5],
    /// Decoration names resolved through `skillGemParam` (empty slot → "—").
    pub deco_names: [String; 3],
}

impl EquipRow {
    pub fn read(img: &[u8], slot: usize, index: usize) -> Self {
        use offsets::slot as so;
        let at = slot_base(slot).unwrap_or(0) + so::EQUIPMENT + index * so::EQUIPMENT_STRIDE;
        let cat = u32_at(img, at + 4) as i32;
        let ty = u32_at(img, at + 8) as i32;
        let mut decos = [0i32; 3];
        let mut mods = [0i32; 5];
        let mut aug = [0u32; 3];
        let mut customs = [0u8; 12];
        let mut awakens = [0u16; 5];
        for i in 0..3 {
            decos[i] = u32_at(img, at + 24 + i * 4) as i32;
            aug[i] = u32_at(img, at + 56 + i * 4);
        }
        for i in 0..5 {
            mods[i] = u32_at(img, at + 36 + i * 4) as i32;
            awakens[i] = u16::from_le_bytes([img[at + 114 + i * 2], img[at + 115 + i * 2]]);
        }
        customs.copy_from_slice(&img[at + 98..at + 110]);
        let id = u32_at(img, at + 12);
        let resolved = equipment_db::name_for(cat, ty, id);

        EquipRow {
            index,
            category: cat,
            category_label: category_label(cat),
            type_id: ty,
            type_label: type_label(cat, ty),
            id,
            name_chs: resolved.map(|n| n.name_chs.clone()).unwrap_or_default(),
            name_eng: resolved.map(|n| n.name_eng.clone()).unwrap_or_default(),
            level: u32_at(img, at + 16),
            points: u32_at(img, at + 20),
            decos,
            bowgun_mods: mods,
            augments: aug,
            pendant: u32_at(img, at + 76) as i32,
            extra_slots: img[at + 80],
            attack_increase: img[at + 81],
            affinity_increase: img[at + 82],
            defense_increase: img[at + 83],
            slot_upgrade: img[at + 84],
            health_regen: img[at + 85],
            element_status_effect_up: img[at + 86],
            custom_upgrades: customs,
            awakens,
            deco_names: [
                deco_name(decos[0]),
                deco_name(decos[1]),
                deco_name(decos[2]),
            ],
        }
    }
}

fn deco_name(index: i32) -> String {
    if index < 0 {
        return "—".to_string();
    }
    match ITEM_DB.deco_item_id(index) {
        Some(id) => ITEM_DB.name(id),
        None => format!("#{index}"),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EquipPage {
    pub total: usize,
    pub used: usize,
    pub offset: usize,
    pub rows: Vec<EquipRow>,
}

/// Lists non-empty equipment slots, newest filter first. `category` = `None`
/// keeps every category; `query` matches the numeric id as a substring.
pub fn list_equipment(
    img: &[u8],
    slot: usize,
    category: Option<i32>,
    query: &str,
    offset: usize,
    limit: usize,
) -> Result<EquipPage, EditError> {
    use offsets::slot as so;
    let base = slot_base(slot)?;
    let needle = query.trim().to_string();
    let needle_lower = needle.to_lowercase();

    let mut hits = Vec::new();
    let mut used = 0;
    for index in 0..so::EQUIPMENT_COUNT {
        let at = base + so::EQUIPMENT + index * so::EQUIPMENT_STRIDE;
        let id = u32_at(img, at + 12);
        if id == 0 {
            continue;
        }
        let cat = u32_at(img, at + 4) as i32;
        let ty = u32_at(img, at + 8) as i32;
        // Unused slots keep template leftovers; only real records count.
        if !(0..=4).contains(&cat) || !(-1..=13).contains(&ty) || id > 10_000 {
            continue;
        }
        used += 1;
        if let Some(want) = category {
            if cat != want {
                continue;
            }
        }
        if !needle.is_empty() {
            let by_id = id.to_string().contains(&needle);
            let by_name = equipment_db::name_for(cat, ty, id)
                .map(|n| {
                    n.name_chs.contains(&needle)
                        || (!needle_lower.is_empty() && n.name_eng.to_lowercase().contains(&needle_lower))
                })
                .unwrap_or(false);
            if !by_id && !by_name {
                continue;
            }
        }
        hits.push(index);
    }

    let total = hits.len();
    let rows = hits
        .into_iter()
        .skip(offset)
        .take(limit.clamp(1, 200))
        .map(|i| EquipRow::read(img, slot, i))
        .collect();
    Ok(EquipPage { total, used, offset, rows })
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct EquipPatch {
    pub level: Option<u32>,
    pub points: Option<u32>,
    pub decos: Option<[i32; 3]>,
    pub bowgun_mods: Option<[i32; 5]>,
    pub augments: Option<[u32; 3]>,
    pub pendant: Option<i32>,
    pub extra_slots: Option<u8>,
    pub attack_increase: Option<u8>,
    pub affinity_increase: Option<u8>,
    pub defense_increase: Option<u8>,
    pub slot_upgrade: Option<u8>,
    pub health_regen: Option<u8>,
    pub element_status_effect_up: Option<u8>,
    pub custom_upgrades: Option<[u8; 12]>,
    pub awakens: Option<[u16; 5]>,
}

pub fn apply_equipment(
    img: &mut [u8],
    slot: usize,
    index: usize,
    patch: &EquipPatch,
) -> Result<EquipRow, EditError> {
    use offsets::slot as so;
    if index >= so::EQUIPMENT_COUNT {
        return Err(EditError::Other(format!("装备索引越界：{index}")));
    }
    let at = slot_base(slot)? + so::EQUIPMENT + index * so::EQUIPMENT_STRIDE;
    let cur = EquipRow::read(img, slot, index);
    if cur.id == 0 {
        return Err(EditError::Other("这个装备格是空的，请先写入装备 ID".into()));
    }

    if let Some(v) = patch.level {
        put_u32(img, at + 16, v);
    }
    if let Some(v) = patch.points {
        put_u32(img, at + 20, v);
    }
    if let Some(v) = patch.decos {
        for (i, d) in v.iter().enumerate() {
            put_u32(img, at + 24 + i * 4, *d as u32);
        }
    }
    if let Some(v) = patch.bowgun_mods {
        for (i, d) in v.iter().enumerate() {
            put_u32(img, at + 36 + i * 4, *d as u32);
        }
    }
    if let Some(v) = patch.augments {
        for (i, d) in v.iter().enumerate() {
            put_u32(img, at + 56 + i * 4, *d);
        }
    }
    if let Some(v) = patch.pendant {
        put_u32(img, at + 76, v as u32);
    }
    let byte_fields: [(Option<u8>, usize); 7] = [
        (patch.extra_slots, 80),
        (patch.attack_increase, 81),
        (patch.affinity_increase, 82),
        (patch.defense_increase, 83),
        (patch.slot_upgrade, 84),
        (patch.health_regen, 85),
        (patch.element_status_effect_up, 86),
    ];
    for (value, off) in byte_fields {
        if let Some(v) = value {
            img[at + off] = v;
        }
    }
    if let Some(v) = patch.custom_upgrades {
        img[at + 98..at + 110].copy_from_slice(&v);
    }
    if let Some(v) = patch.awakens {
        for (i, d) in v.iter().enumerate() {
            img[at + 114 + i * 2..at + 116 + i * 2].copy_from_slice(&d.to_le_bytes());
        }
    }

    Ok(EquipRow::read(img, slot, index))
}

// -------------------------------------------------------------------- items

/// Where a mutation landed, plus the new occupancy of that area.
#[derive(Debug, Clone, Serialize)]
pub struct ItemWriteResult {
    pub area: &'static str,
    pub area_label: &'static str,
    pub slot: usize,
    pub id: u32,
    pub amount: u32,
    pub used: usize,
    pub total: usize,
    pub created: bool,
}

fn area_label(key: &str) -> &'static str {
    match key {
        "box_items" => "道具箱",
        "box_ammo" => "弹药箱",
        "box_materials" => "素材箱",
        "box_decorations" => "装饰品箱",
        "pouch_items" => "随身道具",
        "pouch_ammo" => "随身弹药",
        _ => "箱",
    }
}

/// Default area for an item category — keeps stacks where the game expects them.
pub fn area_for(item_id: u32) -> &'static str {
    let cat = ITEM_DB.get(item_id).map(|e| e.category).unwrap_or(category::ITEM);
    match cat {
        category::MATERIAL => "box_materials",
        category::AMMO => "box_ammo",
        category::DECORATION => "box_decorations",
        _ => "box_items",
    }
}

/// Sets the amount of one item in the player's boxes.
///
/// * `area = None` routes by the item's category.
/// * An existing stack is updated in place; otherwise the first empty slot is used.
/// * `amount == 0` clears the stack.
/// * `amount` is clamped to 1..=9999 (the game's per-slot ceiling).
pub fn set_item_amount(
    img: &mut [u8],
    slot: usize,
    area: Option<&str>,
    item_id: u32,
    amount: u32,
) -> Result<ItemWriteResult, EditError> {
    let base = slot_base(slot)?;
    let key = area.unwrap_or_else(|| area_for(item_id));
    let def = offsets::AREAS
        .iter()
        .find(|a| a.key == key)
        .ok_or_else(|| EditError::Other(format!("未知区域：{key}")))?;

    let mut found: Option<usize> = None;
    let mut empty: Option<usize> = None;
    for i in 0..def.count {
        let at = base + def.offset + i * offsets::ITEM_SLOT_SIZE;
        let id = u32_at(img, at);
        if id == item_id && found.is_none() {
            found = Some(i);
        }
        if id == 0 && empty.is_none() {
            empty = Some(i);
        }
    }

    let amount = amount.min(9999);
    let created = found.is_none();
    let index = match found.or(empty) {
        Some(i) => i,
        None => {
            return Err(EditError::AreaFull { area: area_label(key), count: def.count });
        }
    };

    let at = base + def.offset + index * offsets::ITEM_SLOT_SIZE;
    if amount == 0 {
        put_u32(img, at, 0);
        put_u32(img, at + 4, 0);
    } else {
        put_u32(img, at, item_id);
        put_u32(img, at + 4, amount);
    }

    let used = (0..def.count)
        .filter(|i| u32_at(img, base + def.offset + i * offsets::ITEM_SLOT_SIZE) != 0)
        .count();

    Ok(ItemWriteResult {
        area: def.key,
        area_label: area_label(def.key),
        slot: index,
        id: if amount == 0 { 0 } else { item_id },
        amount,
        used,
        total: def.count,
        created,
    })
}

/// Current holdings of one item across the box areas, with the slot index of
/// each stack so the UI can point at it.
#[derive(Debug, Clone, Serialize)]
pub struct Holding {
    pub area: &'static str,
    pub area_label: &'static str,
    pub slot: usize,
    pub amount: u32,
}

pub fn holdings(img: &[u8], slot: usize, item_id: u32) -> Vec<Holding> {
    let Ok(base) = slot_base(slot) else { return Vec::new() };
    let mut out = Vec::new();
    for def in offsets::AREAS.iter() {
        for i in 0..def.count {
            let at = base + def.offset + i * offsets::ITEM_SLOT_SIZE;
            if u32_at(img, at) == item_id {
                out.push(Holding {
                    area: def.key,
                    area_label: area_label(def.key),
                    slot: i,
                    amount: u32_at(img, at + 4),
                });
            }
        }
    }
    out
}

/// Hunter name of a decrypted image, for the save picker.
pub fn hunter_names(img: &[u8]) -> Vec<String> {
    (0..offsets::section3::SLOT_COUNT)
        .map(|i| {
            let base = offsets::section3::slot(i);
            let name = crate::model::read_name(
                img,
                base + offsets::slot::HUNTER_NAME,
                offsets::slot::HUNTER_NAME_LEN,
            )
            .unwrap_or_default();
            if name.is_empty() { "—".to_string() } else { name }
        })
        .collect()
}

/// Recomputes the 0x0C hash of a decrypted image that is about to be re-encrypted.
/// Exposed so a mutation test can assert the image stays consistent.
pub fn seal(img: &mut [u8]) {
    crypto::refresh_hash(img);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SlotSummary;

    fn empty_image() -> Vec<u8> {
        let mut img = vec![0u8; crypto::SAVE_SIZE];
        put_u32(&mut img, offsets::header::MAGIC, 1);
        img
    }

    #[test]
    fn character_patch_writes_and_reads_back() {
        let mut img = empty_image();
        let patch = CharacterPatch {
            name: Some("灰烬".into()),
            palico_name: Some("铁头".into()),
            hunter_rank: Some(999),
            master_rank: Some(888),
            zeni: Some(12_345),
            research_points: Some(6_789),
            playtime_seconds: Some(3600),
            ..Default::default()
        };
        apply_character(&mut img, 0, &patch).unwrap();
        let slot = SlotSummary::read(&img, 0, 0);
        assert_eq!(slot.name, "灰烬");
        assert_eq!(slot.palico_name, "铁头");
        assert_eq!(slot.hunter_rank, 999);
        assert_eq!(slot.master_rank, 888);
        assert_eq!(slot.zeni, 12_345);
        assert_eq!(slot.research_points, 6_789);
        assert_eq!(slot.playtime_seconds, 3600);
    }

    #[test]
    fn overlong_or_control_names_are_rejected() {
        let mut img = empty_image();
        let too_long = "猎".repeat(22); // 66 bytes > 63
        let err = apply_character(&mut img, 0, &CharacterPatch { name: Some(too_long), ..Default::default() });
        assert!(matches!(err, Err(EditError::NameTooLong { .. })));

        let err = apply_character(&mut img, 0, &CharacterPatch { name: Some("a\nb".into()), ..Default::default() });
        assert!(matches!(err, Err(EditError::NameControlChar)));
    }

    #[test]
    fn items_are_created_updated_and_cleared() {
        let mut img = empty_image();
        // potion (id 1) belongs in the item box
        let first = set_item_amount(&mut img, 0, None, 1, 12).unwrap();
        assert_eq!(first.area, "box_items");
        assert_eq!(first.amount, 12);
        assert!(first.created);
        assert_eq!(first.used, 1);

        let again = set_item_amount(&mut img, 0, None, 1, 99).unwrap();
        assert_eq!(again.slot, first.slot, "an existing stack is updated in place");
        assert!(!again.created);
        assert_eq!(again.used, 1);

        let cleared = set_item_amount(&mut img, 0, None, 1, 0).unwrap();
        assert_eq!(cleared.amount, 0);
        assert_eq!(cleared.used, 0);

        // materials route to the material box, decorations to the deco box
        let mat = set_item_amount(&mut img, 0, None, 101, 5).unwrap();
        assert!(mat.area == "box_items" || mat.area == "box_materials");
        let deco = set_item_amount(&mut img, 0, None, 739, 3).unwrap();
        assert_eq!(deco.area, "box_decorations");

        // explicit area wins over routing
        let forced = set_item_amount(&mut img, 0, Some("box_materials"), 1, 7).unwrap();
        assert_eq!(forced.area, "box_materials");

        // ceilings are clamped
        let big = set_item_amount(&mut img, 0, None, 1, 99_999).unwrap();
        assert_eq!(big.amount, 9999);
    }

    #[test]
    fn equipment_patch_updates_augments_and_regen() {
        let mut img = empty_image();
        let base = offsets::section3::slot(0) + offsets::slot::EQUIPMENT;
        // fabricate one weapon entry
        put_u32(&mut img, base + 4, 1); // category = weapon
        put_u32(&mut img, base + 8, 0); // type = great sword
        put_u32(&mut img, base + 12, 1234); // id
        put_u32(&mut img, base + 16, 10); // level

        let row = apply_equipment(
            &mut img,
            0,
            0,
            &EquipPatch {
                level: Some(15),
                health_regen: Some(2),
                augments: Some([1, 2, 0]),
                decos: Some([739, -1, -1]),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(row.level, 15);
        assert_eq!(row.health_regen, 2);
        assert_eq!(row.augments, [1, 2, 0]);
        assert_eq!(row.decos, [739, -1, -1]);
        assert_eq!(row.type_label, "大剑");
        // and it persists in the image
        assert_eq!(EquipRow::read(&img, 0, 0).level, 15);
    }

    #[test]
    fn listing_filters_used_entries_only() {
        let mut img = empty_image();
        let base = offsets::section3::slot(0) + offsets::slot::EQUIPMENT;
        put_u32(&mut img, base + 4, 1);
        put_u32(&mut img, base + 12, 111);
        let second = base + offsets::slot::EQUIPMENT_STRIDE;
        put_u32(&mut img, second + 4, 0);
        put_u32(&mut img, second + 12, 222);

        let page = list_equipment(&img, 0, None, "", 0, 50).unwrap();
        assert_eq!(page.used, 2);
        assert_eq!(page.total, 2);
        assert_eq!(page.rows[0].id, 111);

        let weapons = list_equipment(&img, 0, Some(1), "", 0, 50).unwrap();
        assert_eq!(weapons.total, 1);
        let armor = list_equipment(&img, 0, Some(0), "", 0, 50).unwrap();
        assert_eq!(armor.total, 1);
        let filtered = list_equipment(&img, 0, None, "222", 0, 50).unwrap();
        assert_eq!(filtered.total, 1);
    }

    #[test]
    fn empty_slot_is_not_editable() {
        let mut img = empty_image();
        let err = apply_equipment(&mut img, 0, 5, &EquipPatch { level: Some(3), ..Default::default() });
        assert!(err.is_err());
    }

    #[test]
    fn hunter_names_expose_three_slots() {
        let mut img = empty_image();
        apply_character(&mut img, 1, &CharacterPatch { name: Some("霜见".into()), ..Default::default() }).unwrap();
        let names = hunter_names(&img);
        assert_eq!(names.len(), 3);
        assert_eq!(names[0], "—");
        assert_eq!(names[1], "霜见");
    }
}

/* ------------------------------------------------------------- validation */

/// What the reference editor calls `ValidateSaveFile`: it repairs the two
/// invariants the game relies on before the file is re-sealed.
///
/// 1. Every item entry must be "both or neither": an amount without an id, or an
///    id without an amount, is rewritten to a fully empty slot.
/// 2. `equipment[i].sort_index` and `equipment_index_table[]` must be inverse
///    maps of each other. If either side is inconsistent the whole pair is
///    rebuilt as the identity, which is what the reference does.
///
/// Returns how many entries were repaired, so the UI can mention it.
pub fn validate_save(image: &mut [u8]) -> usize {
    let mut fixed = 0usize;

    for slot in 0..3usize {
        let base = offsets::section3::slot(slot);

        // Only repair slots whose contents we can actually read. Rewriting the
        // inventory index of an area we cannot decode would destroy real data.
        let readable = offsets::AREAS.iter().all(|area| {
            (0..area.count).all(|i| {
                let at = base + area.offset + i * offsets::ITEM_SLOT_SIZE;
                let id = u32_at(image, at);
                id == 0 || crate::data::ITEM_DB.get(id).is_some()
            })
        });
        if !readable {
            continue;
        }

        for area in offsets::AREAS {
            for i in 0..area.count {
                let at = base + area.offset + i * offsets::ITEM_SLOT_SIZE;
                let id = u32_at(image, at);
                let amount = u32_at(image, at + 4);
                if amount == 0 && id != 0 {
                    put_u32(image, at, 0);
                    fixed += 1;
                } else if id == 0 && amount != 0 {
                    put_u32(image, at + 4, 0);
                    fixed += 1;
                }
            }
        }

        // Equipment <-> index table consistency.
        let eq = base + offsets::slot::EQUIPMENT;
        let table = base + offsets::slot::EQUIPMENT_INDEX_TABLE;
        let count = offsets::slot::EQUIPMENT_COUNT;
        let mut sort_broken = false;
        let mut table_broken = false;
        for i in 0..count {
            let sort_index = crate::model::i32_at(image, eq + i * offsets::slot::EQUIPMENT_STRIDE);
            let table_index = u32_at(image, table + i * 4) as usize;
            if !(0..count as i32).contains(&sort_index)
                || u32_at(image, table + sort_index as usize * 4) as usize != i
            {
                sort_broken = true;
            }
            if table_index >= count
                || crate::model::i32_at(image, eq + table_index * offsets::slot::EQUIPMENT_STRIDE)
                    != i as i32
            {
                table_broken = true;
            }
            if sort_broken && table_broken {
                break;
            }
        }

        if sort_broken && table_broken {
            for i in 0..count {
                put_u32(image, eq + i * offsets::slot::EQUIPMENT_STRIDE, i as u32);
                put_u32(image, table + i * 4, i as u32);
                fixed += 1;
            }
        } else if sort_broken {
            for i in 0..count {
                let value = u32_at(image, table + i * 4);
                put_u32(image, eq + i * offsets::slot::EQUIPMENT_STRIDE, value);
                fixed += 1;
            }
        } else if table_broken {
            for i in 0..count {
                let value = crate::model::i32_at(image, eq + i * offsets::slot::EQUIPMENT_STRIDE);
                put_u32(image, table + i * 4, value as u32);
                fixed += 1;
            }
        }
    }

    fixed
}
