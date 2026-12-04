#!/usr/bin/env python3
"""Parse MHWISaveEditor's packed C structs and emit layout data (offsets/sizes).

Used once at dev time to derive byte offsets for the Rust headless core.
"""
import re, sys, json, os

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "..", "MHWISaveEditor", "types")

PRIM = {
    "u8": 1, "i8": 1, "u16": 2, "i16": 2, "u32": 4, "i32": 4,
    "u64": 8, "i64": 8, "f32": 4, "f64": 8, "byte": 1, "bool": 1,
}

def strip_comments(text):
    text = re.sub(r"//[^\n]*", "", text)
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return text

def parse_enums(text):
    enums = {}
    for m in re.finditer(r"enum\s+(\w+)\s*:\s*(\w+)\s*\{(.*?)\};", text, re.S):
        name, base, body = m.group(1), m.group(2), m.group(3)
        vals = {}
        cur = -1
        for part in body.split(","):
            part = part.strip()
            if not part or "=" not in part:
                cur += 1
                if part:
                    vals[part] = cur
                continue
            k, v = part.split("=", 1)
            k = k.strip(); v = v.strip()
            cur = int(v, 0)
            vals[k] = cur
        enums[name] = {"base": base, "values": vals}
    return enums

STRUCT_RE = re.compile(r"struct\s+(\w+)\s*\{(.*?)\n\};", re.S)

def parse_structs(text):
    out = {}
    for m in STRUCT_RE.finditer(text):
        out[m.group(1)] = m.group(2)
    return out

def split_top(text, sep):
    parts, depth, cur = [], 0, ""
    for ch in text:
        if ch in "[(":
            depth += 1
        elif ch in "])":
            depth -= 1
        if ch == sep and depth == 0:
            parts.append(cur); cur = ""
        else:
            cur += ch
    parts.append(cur)
    return [p.strip() for p in parts]


def split_fields(body):
    body = body.replace("\n", " ")
    return [p for p in split_top(body, ";") if p]

def eval_expr(expr, ctx):
    expr = expr.strip()
    expr = re.sub(r"\bsizeof\s*\(\s*(\w+)\s*\)", lambda m: str(ctx["sym"](m.group(1))), expr)
    expr = re.sub(r"\bCOUNTOF\s*\(\s*(\w+)::(\w+)\s*\)", lambda m: str(ctx["countof"](m.group(1), m.group(2))), expr)
    expr = re.sub(r"\bSIZEOF\s*\(\s*(\w+)\s*\)", lambda m: str(ctx["sym"](m.group(1))), expr)
    expr = expr.replace("/", "//")
    return eval(expr, {"__builtins__": {}}, {})

def main():
    text = ""
    for name in ["types.h", "mhw_enums.h", "constants.h", "mhw_struct_constants.h", "mhw_save.h"]:
        p = os.path.join(SRC, name)
        if os.path.exists(p):
            text += strip_comments(open(p, encoding="utf-8").read()) + "\n"

    enums = parse_enums(text)
    structs = parse_structs(text)

    typedefs = {}
    for m in re.finditer(r"typedef\s+char\s+(\w+)\s*\[\s*(\d+)\s*\]\s*;", text):
        typedefs[m.group(1)] = int(m.group(2))
    for m in re.finditer(r"typedef\s+(\w+)\s+(\w+)\s*;", text):
        if m.group(1) not in ("struct", "unsigned", "signed"):
            typedefs[m.group(2)] = m.group(1)

    def type_size(t):
        if t in PRIM: return PRIM[t]
        if t in typedefs:
            base = typedefs[t]
            return base if isinstance(base, int) else type_size(base)
        if t in enums: return PRIM[enums[t]["base"]]
        if t in structs: return sizes[t]
        if t.startswith("str") and t[3:].isdigit(): return int(t[3:])
        raise KeyError("unknown type " + t)

    sizes = {}
    layouts = {}     # struct -> list of (name, offset, size, kind)
    countof_memo = {}

    def countof(struct, field):
        key = (struct, field)
        if key in countof_memo: return countof_memo[key]
        for f in layouts[struct]:
            if f[0] == field:
                countof_memo[key] = f[2] // f[3] if False else f[4]
                return f[4]
        raise KeyError(f"countof {struct}::{field}")

    ctx = {"sizes": sizes, "countof": countof, "sym": lambda n: type_size(n)}
    pending = list(structs.keys())
    while pending:
        progressed = False
        for name in list(pending):
            body = structs[name]
            try:
                fields = split_fields(body)
                layout = []
                off = 0
                bit_bits = 0
                bit_unit = None
                def flush_bits():
                    nonlocal off, bit_bits, bit_unit
                    if bit_bits:
                        unit = PRIM[bit_unit]
                        off += ((bit_bits + unit * 8 - 1) // (unit * 8)) * unit
                        bit_bits = 0
                        bit_unit = None
                for f in fields:
                    if ":" in f:
                        decl, bits = f.split(":", 1)
                        decl = decl.strip()
                        bits = bits.strip()
                        parts = decl.split()
                        btype, fname = parts[-2], parts[-1]
                        if bit_unit is None:
                            bit_unit = btype
                        if bit_unit != btype:
                            flush_bits(); bit_unit = btype
                        layout.append((fname, None, 0, PRIM[btype], 1))
                        bit_bits += int(bits, 0)
                        continue
                    flush_bits()
                    decls = split_top(f, ",")
                    head = decls[0]
                    arr_at = head.find("[")
                    proto = head if arr_at < 0 else head[:arr_at]
                    hp = proto.split()
                    ftype = hp[-2]
                    first = hp[-1]
                    fsize = type_size(ftype)
                    for idx, d in enumerate(decls):
                        name_token = d if idx == 0 else d
                        arr = re.search(r"\[\s*(.+?)\s*\]", name_token)
                        count = 1
                        if arr:
                            name_token = name_token[:arr.start()]
                            count = int(eval_expr(arr.group(1), ctx))
                        fname = name_token.split()[-1] if idx else first
                        layout.append((fname, off, fsize * count, fsize, count))
                        off += fsize * count
                flush_bits()
                sizes[name] = off
                layouts[name] = layout
                pending.remove(name)
                progressed = True
            except Exception as e:
                if os.environ.get("DBG"):
                    print(f"  ! {name}: {type(e).__name__}: {e}", file=sys.stderr)
                continue
        if not progressed:
            print("FAILED TO RESOLVE:", pending, file=sys.stderr)
            for n in pending:
                try:
                    print(n, [f for f in split_fields(structs[n])][:6], file=sys.stderr)
                except Exception as e:
                    print(n, "split error", e, file=sys.stderr)
            return 1

    for want in ["mhw_ib_save", "mhw_ps4_save", "mhw_save_slot", "mhw_section3", "mhw_storage",
                 "mhw_item_pouch", "mhw_equipment", "mhw_hunter", "mhw_section0", "mhw_section1",
                 "mhw_section2", "mhw_header_placeholder"]:
        if want in sizes:
            print(f"{want} = {sizes[want]} (0x{sizes[want]:X})")

    json.dump({"sizes": sizes, "layouts": {k: v for k, v in layouts.items()}},
              open(os.path.join(HERE, "layout.json"), "w"), indent=1)
    return 0

if __name__ == "__main__":
    sys.exit(main())
