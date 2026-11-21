#!/usr/bin/env python3
"""Extract a 2048-byte raw 8×8 glyph dump (256 characters, one 8-byte
row-major bitmap each, MSB = leftmost pixel) from a Windows FNT or FON
file. Written independently of the font pack; it only reads the documented
FNT v2 layout (dfVersion 0x0200, dfPixWidth/Height 8, a 256-entry width/
offset table, then 8 row bytes per glyph).

Example:
    python3 tools/extract_fon_8x8.py path/to/Bm437_IBM_BIOS.FON out.bin
"""
from __future__ import annotations

import struct
import sys
from pathlib import Path


def find_fnt(data: bytes) -> int:
    """Return the file offset of the 8×8 FNT v2 resource, or raise."""
    # Standalone FNT.
    if len(data) >= 0x76 and struct.unpack_from("<H", data, 0)[0] == 0x0200:
        _, h = struct.unpack_from("<HH", data, 0x56)
        if h == 8:
            return 0
    # FON: MZ/NE container. Scan for a plausible FNT header.
    found = []
    i = 0
    while True:
        j = data.find((0x0200).to_bytes(2, "little"), i)
        if j < 0 or j + 0x76 > len(data):
            break
        pix_w, pix_h = struct.unpack_from("<HH", data, j + 0x56)
        first, last = data[j + 0x5F], data[j + 0x60]
        bits = struct.unpack_from("<I", data, j + 0x71)[0]
        typ = struct.unpack_from("<H", data, j + 0x42)[0]
        if typ == 0 and pix_w == 8 and pix_h == 8 and first == 0 and last == 255 and 0 < bits < len(data):
            found.append(j)
        i = j + 2
    if not found:
        raise SystemExit("no 8×8 256-glyph FNT v2 resource found")
    # Prefer the header whose bits offset lands just after the 256-entry table
    # (0x76 + 256*4 = 0x476, often 0x47A with a short pad).
    def score(off: int) -> int:
        bits = struct.unpack_from("<I", data, off + 0x71)[0]
        return abs(bits - 0x47A)

    found.sort(key=score)
    return found[0]


def extract(data: bytes) -> bytes:
    off = find_fnt(data)
    first, last = data[off + 0x5F], data[off + 0x60]
    table = off + 0x76
    out = bytearray(256 * 8)
    for ch in range(first, last + 1):
        width, rel = struct.unpack_from("<HH", data, table + (ch - first) * 4)
        if width != 8:
            raise SystemExit(f"glyph {ch} width is {width}, not 8")
        rows = data[off + rel : off + rel + 8]
        if len(rows) != 8:
            raise SystemExit(f"glyph {ch} is truncated")
        out[ch * 8 : ch * 8 + 8] = rows
    return bytes(out)


def main() -> None:
    if len(sys.argv) != 3:
        print(__doc__.strip(), file=sys.stderr)
        raise SystemExit(2)
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    dump = extract(src.read_bytes())
    dst.write_bytes(dump)
    print(f"wrote {dst} ({len(dump)} bytes)")


if __name__ == "__main__":
    main()
