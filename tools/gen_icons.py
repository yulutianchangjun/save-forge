#!/usr/bin/env python3
"""Generate SAVE FORGE app icons without any third-party dependency.

Draws a cut-corner plate with a "//" glyph mark, in the tactical-terminal palette,
then writes PNGs plus a multi-size ICO (PNG payloads, Vista+).
"""
import os, struct, zlib, math

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src-tauri", "icons")
MINT = (0x00, 0xFF, 0xA2)
SIGNAL = (0xFF, 0xFA, 0x00)
INK = (0x16, 0x16, 0x16)
PAPER = (0x19, 0x19, 0x19)


def blank(size):
    return [[(0, 0, 0, 0) for _ in range(size)] for _ in range(size)]


def put(px, x, y, c, size):
    if 0 <= x < size and 0 <= y < size:
        px[y][x] = c


def fill_poly(px, pts, c, size):
    ys = [p[1] for p in pts]
    for y in range(int(min(ys)), int(max(ys)) + 1):
        xs = []
        for i in range(len(pts)):
            x1, y1 = pts[i]
            x2, y2 = pts[(i + 1) % len(pts)]
            if y1 == y2:
                continue
            if min(y1, y2) <= y < max(y1, y2):
                xs.append(x1 + (y - y1) * (x2 - x1) / (y2 - y1))
        xs.sort()
        for i in range(0, len(xs) - 1, 2):
            for x in range(int(round(xs[i])), int(round(xs[i + 1]))):
                put(px, x, y, c, size)


def render(size):
    px = blank(size)
    s = size / 128.0
    cut = 22 * s
    m = 6 * s
    n = size - m
    # outer plate with a bottom-right cut
    plate = [(m, m), (n, m), (n, n - cut), (n - cut, n), (m, n)]
    fill_poly(px, plate, PAPER + (255,), size)
    # 1px-ish frame inset
    inset = 4 * s
    frame = [(m + inset, m + inset), (n - inset, m + inset),
             (n - inset, n - cut - inset), (n - cut - inset, n - inset), (m + inset, n - inset)]
    for i in range(len(frame)):
        x1, y1 = frame[i]
        x2, y2 = frame[(i + 1) % len(frame)]
        steps = int(max(abs(x2 - x1), abs(y2 - y1))) + 1
        for t in range(steps + 1):
            xx = x1 + (x2 - x1) * t / steps
            yy = y1 + (y2 - y1) * t / steps
            put(px, int(round(xx)), int(round(yy)), MINT + (255,), size)
    # three-colour strip along the top of the frame
    strip = 5 * s
    for x in range(int(m + inset), int(n - inset)):
        seg = (x - (m + inset)) / max(1.0, (n - inset) - (m + inset))
        c = (0xFF, 0x00, 0xF0) if seg < 1 / 3 else (SIGNAL if seg < 2 / 3 else MINT)
        for y in range(int(m + inset), int(m + inset + strip)):
            put(px, x, y, c + (255,), size)
    # two slashes "//" in signal yellow
    th = max(2, int(7 * s))
    for k in (0.30, 0.55):
        x0 = m + size * k
        for y in range(int(size * 0.34), int(size * 0.70)):
            t = (y - size * 0.34) / (size * 0.70 - size * 0.34)
            xb = x0 + t * size * 0.11
            for d in range(th):
                for dy in range(max(1, int(1.6 * s))):
                    put(px, int(xb) + d, y + dy, SIGNAL + (255,), size)
    # base rule
    for x in range(int(size * 0.30), int(size * 0.74)):
        for y in range(int(size * 0.755), int(size * 0.755 + max(2, 4 * s))):
            put(px, x, y, (0xED, 0xED, 0xED, 255), size)
    return px


def write_png(path, px, size):
    raw = b""
    for row in px:
        raw += b"\x00" + b"".join(bytes(p) for p in row)

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    open(path, "wb").write(png)
    return png


def write_ico(path, pngs):
    n = len(pngs)
    header = struct.pack("<HHH", 0, 1, n)
    offset = 6 + 16 * n
    entries, blobs = b"", b""
    for size, data in pngs:
        w = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        blobs += data
    open(path, "wb").write(header + entries + blobs)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    targets = {"32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512}
    made = []
    for name, size in targets.items():
        px = render(size)
        write_png(os.path.join(OUT, name), px, size)
        made.append((size, px))
        print("wrote", name, size)
    ico_sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    pngs = []
    for size, _ in ico_sizes:
        px = render(size)
        p = os.path.join(OUT, f"_tmp_{size}.png")
        data = write_png(p, px, size)
        pngs.append((size, data))
        os.remove(p)
    write_ico(os.path.join(OUT, "icon.ico"), pngs)
    print("wrote icon.ico")
