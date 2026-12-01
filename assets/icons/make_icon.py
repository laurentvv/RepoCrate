"""Render the RepoCrate logo (rounded blue tile + stacked layers) to PNG and ICO.

Pure standard library: `uv run --no-project python assets/icons/make_icon.py`.
Outputs `repocrate.png` (256 px) and `repocrate.ico` (16-256 px) next to this script.
"""

import math
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent
SS = 4  # supersampling factor per axis

TOP = (0x2B, 0x9B, 0xE6)
BOTTOM = (0x0B, 0x4F, 0x80)


def seg_dist(px, py, ax, ay, bx, by):
    vx, vy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)))
    cx, cy = ax + t * vx, ay + t * vy
    return math.hypot(px - cx, py - cy)


def in_diamond(px, py, cx, cy, w, h):
    return abs(px - cx) / w + abs(py - cy) / h <= 1.0


def render(size):
    """Return RGBA bytes for a `size` x `size` icon (coordinates on a 96-unit grid)."""
    n = size * SS
    scale = 96.0 / n
    radius = 22.0
    stroke = 6.0
    # Polylines of the two lower chevrons and the top diamond outline (96-unit grid).
    diamond = [(48, 20), (78, 36), (48, 52), (18, 36), (48, 20)]
    chevrons = [[(18, 50), (48, 66), (78, 50)], [(18, 64), (48, 80), (78, 64)]]
    acc = [[0.0] * 4 for _ in range(size * size)]
    for sy in range(n):
        y = (sy + 0.5) * scale
        t = y / 96.0
        bg = [TOP[i] * (1 - t) + BOTTOM[i] * t for i in range(3)]
        for sx in range(n):
            x = (sx + 0.5) * scale
            # Rounded-rectangle coverage.
            dx = max(radius - x, x - (96 - radius), 0.0)
            dy = max(radius - y, y - (96 - radius), 0.0)
            if math.hypot(dx, dy) > radius:
                continue
            color = bg
            # Translucent fill of the top layer.
            if in_diamond(x, y, 48, 36, 30, 16):
                color = [c * 0.8 + 255 * 0.2 for c in color]
            lines = [diamond] + chevrons
            if any(
                seg_dist(x, y, *a, *b) <= stroke / 2
                for line in lines
                for a, b in zip(line, line[1:])
            ):
                color = [255.0, 255.0, 255.0]
            cell = acc[(sy // SS) * size + (sx // SS)]
            cell[0] += color[0]
            cell[1] += color[1]
            cell[2] += color[2]
            cell[3] += 1.0
    out = bytearray()
    for r, g, b, cov in acc:
        if cov == 0:
            out += b"\x00\x00\x00\x00"
        else:
            out += bytes((round(r / cov), round(g / cov), round(b / cov), round(255 * cov / SS / SS)))
    return bytes(out)


def png(size, rgba):
    raw = b"".join(b"\x00" + rgba[y * size * 4:(y + 1) * size * 4] for y in range(size))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    sizes = [256, 128, 64, 48, 32, 24, 16]
    images = {s: png(s, render(s)) for s in sizes}
    (OUT / "repocrate.png").write_bytes(images[256])
    header = struct.pack("<HHH", 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries, blobs = b"", b""
    for s in sizes:
        data = images[s]
        entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    (OUT / "repocrate.ico").write_bytes(header + entries + blobs)
    print("wrote", OUT / "repocrate.png", OUT / "repocrate.ico")


if __name__ == "__main__":
    main()
