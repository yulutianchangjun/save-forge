//! Minimal reader for Capcom's `.gmd` localisation container.
//!
//! Header (40 B) → filename → key dictionary → 256-entry bucket table →
//! key block → string block. Item names live at `index = item_id * 2`; the odd
//! index holds the description.

#[derive(Debug, thiserror::Error)]
pub enum GmdError {
    #[error("gmd 文件过短")]
    TooShort,
    #[error("gmd 魔数不符：0x{0:X}")]
    BadMagic(u32),
    #[error("gmd 字符串块越界")]
    OutOfBounds,
}

pub struct Gmd {
    strings: Vec<String>,
    pub language_id: u32,
}

const HEADER_LEN: usize = 40;

impl Gmd {
    pub fn parse(raw: &[u8]) -> Result<Self, GmdError> {
        if raw.len() < HEADER_LEN {
            return Err(GmdError::TooShort);
        }
        let magic = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        if magic != 0x0044_4D47 {
            return Err(GmdError::BadMagic(magic));
        }
        let language_id = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]);
        let key_count = u32::from_le_bytes([raw[20], raw[21], raw[22], raw[23]]) as usize;
        let string_count = u32::from_le_bytes([raw[24], raw[25], raw[26], raw[27]]) as usize;
        let key_block = u32::from_le_bytes([raw[28], raw[29], raw[30], raw[31]]) as usize;
        let string_block = u32::from_le_bytes([raw[32], raw[33], raw[34], raw[35]]) as usize;
        let name_len = u32::from_le_bytes([raw[36], raw[37], raw[38], raw[39]]) as usize;

        let info_end = HEADER_LEN + name_len + 1 + key_count * 32;
        let buckets_end = info_end + 256 * 8;
        let first_key = buckets_end;
        let first_string = first_key + key_block;
        if first_string + string_block > raw.len() {
            return Err(GmdError::OutOfBounds);
        }

        let block = &raw[first_string..first_string + string_block];
        let mut strings = Vec::with_capacity(string_count);
        let mut start = 0usize;
        for i in 0..block.len() {
            if block[i] == 0 {
                strings.push(String::from_utf8_lossy(&block[start..i]).into_owned());
                start = i + 1;
                if strings.len() == string_count {
                    break;
                }
            }
        }
        while strings.len() < string_count {
            strings.push(String::new());
        }

        Ok(Gmd { strings, language_id })
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.strings.get(index).map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}

/// Strips the inline `<STYL ...>` markup Capcom wraps some names in.
pub fn strip_style(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(open) = rest.find('<') {
        if let Some(close) = rest[open..].find('>') {
            out.push_str(&rest[..open]);
            rest = &rest[open + close + 1..];
            if let Some(tag_end) = rest.find("</STYL>") {
                // keep the wrapped text, drop the closing tag
                let (text, tail) = rest.split_at(tag_end);
                out.push_str(text);
                rest = &tail["</STYL>".len()..];
            }
        } else {
            break;
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::tables;

    #[test]
    fn style_tags_are_stripped_but_text_kept() {
        assert_eq!(strip_style("<STYL TYPE=1>回复药</STYL>"), "回复药");
        assert_eq!(strip_style("普通名称"), "普通名称");
        assert_eq!(strip_style("<STYL TYPE=2>上位</STYL>素材"), "上位素材");
    }

    #[test]
    fn parses_the_embedded_chinese_dictionary() {
        let gmd = Gmd::parse(tables::ITEM_GMD_CHS).expect("chS gmd parses");
        assert_eq!(gmd.language_id, 8, "8 = Simplified Chinese");
        assert!(gmd.len() > 5000);
        assert_eq!(gmd.get(2), Some("回复药"));
    }
}
