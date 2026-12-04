//! Read-only projection of the decrypted save image.
//!
//! Nothing in here owns the buffer: every accessor takes `&[u8]` and reads at a
//! fixed offset from [`super::offsets`], which keeps the plain image cheap to
//! clone, diff and re-encrypt.

pub mod edit;
pub mod offsets;

use serde::Serialize;

pub const EMPTY_SLOT_NAME: &str = "—";

#[inline]
pub fn u8_at(d: &[u8], o: usize) -> u8 {
    d[o]
}

#[inline]
pub fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

#[inline]
pub fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

#[inline]
pub fn i32_at(d: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

#[inline]
pub fn u64_at(d: &[u8], o: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[o..o + 8]);
    u64::from_le_bytes(b)
}

#[inline]
pub fn put_u32(d: &mut [u8], o: usize, v: u32) {
    d[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

#[inline]
pub fn put_u64(d: &mut [u8], o: usize, v: u64) {
    d[o..o + 8].copy_from_slice(&v.to_le_bytes());
}

/// True when every character is something a player name could contain.
/// Saves keep leftover bytes in unused name fields, and those decode to
/// symbols / private-use glyphs; showing them would look like mojibake.
fn looks_like_name(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    text.chars().all(|c| {
        let cp = c as u32;
        (0x20..=0x7E).contains(&cp)          // ASCII printable
            || (0x00A0..=0x024F).contains(&cp) // latin supplement / extended
            || (0x3000..=0x303F).contains(&cp) // CJK punctuation
            || (0x3040..=0x30FF).contains(&cp) // kana
            || (0x4E00..=0x9FFF).contains(&cp) // CJK ideographs
            || (0xAC00..=0xD7AF).contains(&cp) // hangul
            || (0xF900..=0xFAFF).contains(&cp) // CJK compatibility
            || (0xFF00..=0xFFEF).contains(&cp) // full width forms
    })
}

/// A name field: decoded, or `None` when the bytes are leftovers rather than text.
pub fn read_name(d: &[u8], o: usize, len: usize) -> Option<String> {
    let text = fixed_str(d, o, len);
    if text.is_empty() || looks_like_name(&text) {
        Some(text)
    } else {
        None
    }
}

/// Fixed-size C string (hunter / palico names).
///
/// Saves from the PC build store UTF-8. Anything else (hand-edited, console
/// imports) falls back to GBK before giving up on lossy decoding, so a name is
/// never rendered as replacement characters.
pub fn fixed_str(d: &[u8], o: usize, len: usize) -> String {
    let raw = &d[o..o + len];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let bytes = &raw[..end];
    if bytes.is_empty() {
        return String::new();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim().to_string(),
        Err(_) => {
            let (text, _, had_errors) = encoding_rs::GBK.decode(bytes);
            if had_errors {
                String::from_utf8_lossy(bytes).trim().to_string()
            } else {
                text.trim().to_string()
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemSlot {
    pub id: u32,
    pub amount: u32,
}

pub fn item_slot(d: &[u8], o: usize) -> ItemSlot {
    ItemSlot { id: u32_at(d, o), amount: u32_at(d, o + 4) }
}

#[derive(Debug, Clone, Serialize)]
pub struct AreaUsage {
    pub key: &'static str,
    pub used: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuidingLandsAnalysis {
    pub monster_index: i64,
    pub monster: Option<&'static str>,
    pub level: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuidingLands {
    pub total_level: u32,
    pub region_levels: Vec<u32>,
    pub unlocked: Vec<bool>,
    pub analyses: Vec<GuidingLandsAnalysis>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SlotSummary {
    pub index: usize,
    pub empty: bool,
    pub active: bool,
    pub name: String,
    pub palico_name: String,
    pub hunter_rank: u32,
    pub master_rank: u32,
    pub zeni: u32,
    pub research_points: u32,
    pub hunter_rank_xp: u32,
    pub master_rank_xp: u32,
    pub playtime_seconds: u32,
    pub areas: Vec<AreaUsage>,
    pub equipment_used: usize,
    pub guiding_lands: GuidingLands,
    /// Non-zero item ids that the dictionary does not know.
    pub invalid_items: usize,
    /// Equipment entries whose category / type / id are out of range.
    pub invalid_gear: usize,
    /// False when the slot's region does not decode into recognisable structures.
    /// Item ids are the reliable signal: they must all exist in the dictionary.
    pub parse_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HeaderInfo {
    pub magic: u32,
    pub data_size: u64,
    /// Decimal string: a SteamID64 is wider than JavaScript's safe integer range.
    pub steam_id: String,
    pub steam_id_hex: String,
    pub account_id: u32,
    pub hash_hex: String,
    pub hash_ok: bool,
}

impl SlotSummary {
    pub fn read(image: &[u8], index: usize, active_slot: u32) -> Self {
        let base = offsets::section3::slot(index);
        let s = &image[base..base + offsets::section3::SLOT_STRIDE];
        use offsets::slot as so;

        let name = read_name(s, so::HUNTER_NAME, so::HUNTER_NAME_LEN).unwrap_or_default();
        let used = !name.is_empty() && name != "PLAYER 1";
        let hunter_rank = u32_at(s, so::HUNTER_RANK);
        let empty = name.is_empty() && hunter_rank == 0 && u32_at(s, so::ZENI) == 0;

        let mut invalid_items = 0usize;
        let areas = offsets::AREAS
            .iter()
            .map(|area| {
                let mut used = 0;
                for i in 0..area.count {
                    let id = u32_at(s, area.offset + i * offsets::ITEM_SLOT_SIZE);
                    if id == 0 {
                        continue;
                    }
                    used += 1;
                    if crate::data::ITEM_DB.get(id).is_none() {
                        invalid_items += 1;
                    }
                }
                AreaUsage { key: area.key, used, total: area.count }
            })
            .collect();

        let mut equipment_used = 0usize;
        let mut invalid_gear = 0usize;
        for i in 0..so::EQUIPMENT_COUNT {
            let at = so::EQUIPMENT + i * so::EQUIPMENT_STRIDE;
            let id = u32_at(s, at + so::EQUIPMENT_ID);
            if id == 0 {
                continue;
            }
            let cat = i32_at(s, at + so::EQUIPMENT_CATEGORY);
            let ty = i32_at(s, at + so::EQUIPMENT_TYPE);
            if (0..=4).contains(&cat) && (-1..=13).contains(&ty) && id <= 10_000 {
                equipment_used += 1;
            } else {
                // Unused slots keep leftover bytes from the game's template; they
                // are not equipment and must not be counted as such.
                invalid_gear += 1;
            }
        }

        let gl = read_guiding_lands(s);

        SlotSummary {
            index,
            empty,
            active: active_slot as usize == index,
            name: if name.is_empty() { EMPTY_SLOT_NAME.to_string() } else { name },
            palico_name: read_name(s, so::PALICO_NAME, 64).unwrap_or_else(|| "—".to_string()),
            hunter_rank,
            master_rank: u32_at(s, so::MASTER_RANK),
            zeni: u32_at(s, so::ZENI),
            research_points: u32_at(s, so::RESEARCH_POINTS),
            hunter_rank_xp: u32_at(s, so::HUNTER_RANK_XP),
            master_rank_xp: u32_at(s, so::MASTER_RANK_XP),
            playtime_seconds: u32_at(s, so::PLAYTIME),
            areas,
            equipment_used,
            guiding_lands: gl,
            invalid_items,
            invalid_gear,
            // The item box is the reliable probe: a decoded region only ever
            // contains ids from the 2,775-entry table. An unused slot keeps
            // template bytes there and is not meant to be edited at all, so it
            // is never reported as broken.
            parse_ok: !used || invalid_items == 0,
        }
    }
}

fn read_guiding_lands(s: &[u8]) -> GuidingLands {
    use offsets::slot as so;
    let region_levels = (0..so::GL_REGION_COUNT)
        .map(|i| u32_at(s, so::GL_REGION_LEVELS + i * 4))
        .collect::<Vec<_>>();
    let unlocked = (0..so::GL_REGION_COUNT)
        .map(|i| s[so::GUIDING_LANDS + 216 + i] != 0)
        .collect::<Vec<_>>();
    let analyses = (0..so::GL_ANALYSIS_COUNT)
        .map(|i| {
            let o = so::GL_ANALYSES + i * 24;
            let monster_index = u32_at(s, o) as i32 as i64;
            GuidingLandsAnalysis {
                monster_index,
                monster: crate::data::monsters::enemy_name(monster_index),
                level: u32_at(s, o + 4),
            }
        })
        .collect();

    GuidingLands {
        total_level: u32_at(s, so::GL_LEVEL_TOTAL),
        region_levels,
        unlocked,
        analyses,
    }
}

pub fn header_info(image: &[u8], hash_ok: bool) -> HeaderInfo {
    use offsets::header as h;
    let mut hash = String::with_capacity(40);
    for b in &image[h::HASH..h::HASH + h::HASH_LEN] {
        hash.push_str(&format!("{b:02X}"));
    }
    let steam_id = u64_at(image, h::STEAM_ID);
    HeaderInfo {
        magic: u32_at(image, h::MAGIC),
        data_size: u64_at(image, h::DATA_SIZE),
        steam_id: steam_id.to_string(),
        steam_id_hex: format!("0x{steam_id:016X}"),
        account_id: steam_id64_to_account_id(steam_id),
        hash_hex: hash,
        hash_ok,
    }
}

pub fn steam_id64_to_account_id(steam_id: u64) -> u32 {
    (steam_id & 0xFFFF_FFFF) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_little_endian_and_bounded() {
        let mut buf = vec![0u8; crate::crypto::SAVE_SIZE];
        put_u32(&mut buf, offsets::header::MAGIC, 1);
        // steamid64 = account_id + 76561197960265728 (the individual account base)
        put_u64(&mut buf, offsets::header::STEAM_ID, 76_561_197_993_105_824);
        assert_eq!(u32_at(&buf, 0), 1);
        assert_eq!(u64_at(&buf, offsets::header::STEAM_ID), 76_561_197_993_105_824);
        assert_eq!(steam_id64_to_account_id(76_561_197_993_105_824), 32_840_096);
    }
}
