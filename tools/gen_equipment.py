#!/usr/bin/env python3
"""Generate equipment_names.csv for the save editor.

The reference checkout (MHWISaveEditor) ships the game's binary tables and
localisation GMDs, so equipment ids can be resolved to real names without
committing the large raw chunks to this repository.

Output columns: category,type,id,name_chs,name_eng
  category 0 = armor / charm (am_dat; charms share the same table)
  category 1 = weapon (wp_dat for 0-10, wp_dat_g for 11-13)
  category 4 = kinsect (rod_inse)

Chinese names: weapons and kinsects use the official Simplified Chinese GMD;
armor has no _chS build, so the official Traditional Chinese (chT) one is used.
"""
from __future__ import annotations

import re
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "MHWISaveEditor" / "res" / "chunk" / "common"
OUT = ROOT / "src-tauri" / "assets" / "gamedata" / "equipment_names.tsv"

# (type id, basename, table kind) — mirrors EquipmentDB::BindMapping
WEAPONS = [
    (0, "l_sword", "dat"),
    (1, "sword", "dat"),
    (2, "w_sword", "dat"),
    (3, "tachi", "dat"),
    (4, "hammer", "dat"),
    (5, "whistle", "dat"),
    (6, "lance", "dat"),
    (7, "g_lance", "dat"),
    (8, "s_axe", "dat"),
    (9, "c_axe", "dat"),
    (10, "rod", "dat"),
    (11, "bow", "dat_g"),
    (12, "hbg", "dat_g"),
    (13, "lbg", "dat_g"),
]

HEADER_LEN = 10  # u32 magic + u16 version + u32 entry_count, packed

# Packed entry sizes and the offsets we read, measured from the reference .h files.
WP_DAT_LEN = 66
WP_DAT_ID = 56
WP_DAT_NAME = 58

WP_DAT_G_LEN = 69
WP_DAT_G_ID = 59
WP_DAT_G_NAME = 61

AM_DAT_LEN = 60
AM_SLOT = 10
AM_VARIANT = 6
AM_SET_GROUP = 53
AM_NAME = 55

ROD_LEN = 28
ROD_EQUIP_ID = 26

ICON = {"<ICON BETA>": " β", "<ICON ALPHA>": " α", "<ICON GAMMA>": " γ"}
STYL_OPEN = re.compile(r"<STYL[^>]*>")
ANY_TAG = re.compile(r"<[^>]*>")


def u8(buf: bytes, off: int) -> int:
    return buf[off]


def u16(buf: bytes, off: int) -> int:
    return struct.unpack_from("<H", buf, off)[0]


def u32(buf: bytes, off: int) -> int:
    return struct.unpack_from("<I", buf, off)[0]


def gmd_strings(path: Path) -> list[str]:
    raw = path.read_bytes()
    if len(raw) < 40 or u32(raw, 0) != 0x00444D47:
        raise SystemExit(f"not a gmd file: {path}")
    key_count = u32(raw, 20)
    string_count = u32(raw, 24)
    key_block = u32(raw, 28)
    string_block = u32(raw, 32)
    name_len = u32(raw, 36)
    first_string = 40 + name_len + 1 + key_count * 32 + 256 * 8 + key_block
    block = raw[first_string:first_string + string_block]

    out: list[str] = []
    start = 0
    for i, byte in enumerate(block):
        if byte == 0:
            out.append(block[start:i].decode("utf-8", "replace"))
            start = i + 1
            if len(out) == string_count:
                break
    while len(out) < string_count:
        out.append("")
    return out


def clean(text: str) -> str:
    for tag, glyph in ICON.items():
        text = text.replace(tag, glyph)
    text = STYL_OPEN.sub("", text).replace("</STYL>", "")
    text = ANY_TAG.sub("", text)
    return text.strip()


def name_at(strings: list[str], index: int) -> str:
    return clean(strings[index]) if 0 <= index < len(strings) else ""


def parse_wp_dat(raw: bytes, chs: list[str], eng: list[str], type_id: int) -> list[tuple]:
    rows = []
    count = u32(raw, 6)
    for i in range(count):
        off = HEADER_LEN + i * WP_DAT_LEN
        if off + WP_DAT_LEN > len(raw):
            break
        item_id = u16(raw, off + WP_DAT_ID)
        gmd = u16(raw, off + WP_DAT_NAME)
        rows.append((1, type_id, item_id, name_at(chs, gmd), name_at(eng, gmd)))
    return rows


def parse_wp_dat_g(raw: bytes, chs: list[str], eng: list[str], type_id: int) -> list[tuple]:
    rows = []
    count = u32(raw, 6)
    for i in range(count):
        off = HEADER_LEN + i * WP_DAT_G_LEN
        if off + WP_DAT_G_LEN > len(raw):
            break
        item_id = u16(raw, off + WP_DAT_G_ID)
        gmd = u16(raw, off + WP_DAT_G_NAME)
        rows.append((1, type_id, item_id, name_at(chs, gmd), name_at(eng, gmd)))
    return rows


def parse_am_dat(raw: bytes, chs: list[str], eng: list[str]) -> list[tuple]:
    """One row per (equip_slot, set_group); variant 0 wins so α sets beat β."""
    best: dict[tuple[int, int], tuple[int, str, str]] = {}
    count = u32(raw, 6)
    for i in range(count):
        off = HEADER_LEN + i * AM_DAT_LEN
        if off + AM_DAT_LEN > len(raw):
            break
        slot = u8(raw, off + AM_SLOT)
        variant = u8(raw, off + AM_VARIANT)
        group = u16(raw, off + AM_SET_GROUP)
        gmd = u16(raw, off + AM_NAME)
        chs_name = name_at(chs, gmd)
        eng_name = name_at(eng, gmd)
        if not chs_name and not eng_name:
            continue
        key = (slot, group)
        current = best.get(key)
        if current is None or variant < current[0]:
            best[key] = (variant, chs_name, eng_name)
    return [(0, slot, group, chs_name, eng_name) for (slot, group), (_, chs_name, eng_name) in best.items()]


def parse_rod(raw: bytes, chs: list[str], eng: list[str]) -> list[tuple]:
    rows = []
    count = u32(raw, 6)
    for i in range(count):
        off = HEADER_LEN + i * ROD_LEN
        if off + ROD_LEN > len(raw):
            break
        invite = u16(raw, off + ROD_EQUIP_ID)
        gmd = u32(raw, off)
        rows.append((4, 0, invite, name_at(chs, gmd), name_at(eng, gmd)))
    return rows


def main() -> None:
    rows: list[tuple] = []

    for type_id, base, kind in WEAPONS:
        chs = gmd_strings(REF / "text" / "steam" / f"{base}_chS.gmd")
        eng = gmd_strings(REF / "text" / "steam" / f"{base}_eng.gmd")
        if kind == "dat":
            raw = (REF / "equip" / f"{base}.wp_dat").read_bytes()
            rows += parse_wp_dat(raw, chs, eng, type_id)
        else:
            raw = (REF / "equip" / f"{base}.wp_dat_g").read_bytes()
            rows += parse_wp_dat_g(raw, chs, eng, type_id)

    armor_chs = gmd_strings(REF / "text" / "steam" / "armor_chT.gmd")
    armor_eng = gmd_strings(REF / "text" / "steam" / "armor_eng.gmd")
    rows += parse_am_dat((REF / "equip" / "armor.am_dat").read_bytes(), armor_chs, armor_eng)

    # The reference copy of rod_insect.rod_inse is encrypted, so kinsect names
    # cannot be resolved from it; the UI falls back to type + id for those.
    rod_raw = (REF / "equip" / "rod_insect.rod_inse").read_bytes()
    if len(rod_raw) >= 10 and struct.unpack_from("<I", rod_raw, 0)[0] == 0x18091001:
        kin_chs = gmd_strings(REF / "text" / "vfont" / "rod_insect_chS.gmd")
        kin_eng = gmd_strings(REF / "text" / "vfont" / "rod_insect_eng.gmd")
        rows += parse_rod(rod_raw, kin_chs, kin_eng)
    else:
        print("note: rod_insect.rod_inse is encrypted; skipping kinsect names")

    # Drop placeholder entries (id 0 / "Unavailable") the game keeps in the tables.
    rows = [
        row for row in rows
        if row[2] != 0 and row[3] != "Unavailable" and row[4] != "Unavailable"
    ]

    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="utf-8", newline="") as fh:
        fh.write("category\ttype\tid\tname_chs\tname_eng\n")
        for row in rows:
            fh.write("\t".join(str(value) for value in row) + "\n")

    weapons = sum(1 for r in rows if r[0] == 1)
    armor = sum(1 for r in rows if r[0] == 0)
    kinsects = sum(1 for r in rows if r[0] == 4)
    named = sum(1 for r in rows if r[3] or r[4])
    print(f"wrote {len(rows)} rows ({weapons} weapons, {armor} armor/charm, {kinsects} kinsects)")
    print(f"rows with at least one name: {named}")
    print(f"output: {OUT} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
