#!/usr/bin/env python3
"""Reduces the Phosphor icon font to the glyphs the settings use (stdlib only).

Source: `src/regular/Phosphor.ttf` of the npm package `@phosphor-icons/web` 2.1.2.
Usage: scripts/subset-icon-font.py <Phosphor.ttf> assets/fonts/phosphor-subset.ttf

Add a code point (see `style.css` of the same package) to `CODE_POINTS` when a new
icon is needed, and keep `section_icon` of the settings view in step.
"""

import struct
import sys

CODE_POINTS = [
    0xE094,  # arrows-clockwise
    0xE0CE,  # bell
    0xE1BC,  # code
    0xE1D6,  # crosshair
    0xE2D8,  # keyboard
    0xE2DE,  # lightning
    0xE2E2,  # link
    0xE3E8,  # question
    0xE478,  # tag
    0xE4A2,  # translate
    0xE4C2,  # user
    0xE5DA,  # app-window
    0xE69A,  # selection
    0xE6A2,  # sparkle
    0xE6C8,  # palette
    0xE6D6,  # layout
    0xE6EE,  # text-aa
    0xE778,  # tabs
    0xE7D8,  # cursor-text
    0xEAE8,  # terminal-window
    0xEB7A,  # scroll
]


def read_tables(data):
    count = struct.unpack_from(">H", data, 4)[0]
    tables = {}
    for index in range(count):
        tag, _, offset, length = struct.unpack_from(">4sIII", data, 12 + 16 * index)
        tables[tag.decode("ascii")] = data[offset : offset + length]
    return tables


def glyph_ids(cmap):
    """The code point to glyph map of the Unicode BMP subtable (format 4)."""
    for index in range(struct.unpack_from(">H", cmap, 2)[0]):
        offset = struct.unpack_from(">I", cmap, 4 + 8 * index + 4)[0]
        if struct.unpack_from(">H", cmap, offset)[0] == 4:
            break
    else:
        raise SystemExit("no format 4 cmap subtable")
    segments = struct.unpack_from(">H", cmap, offset + 6)[0] // 2
    ends = offset + 14
    starts = ends + 2 * segments + 2
    deltas = starts + 2 * segments
    ranges = deltas + 2 * segments
    mapping = {}
    for segment in range(segments):
        end, start, delta, spread = (
            struct.unpack_from(">H", cmap, base + 2 * segment)[0]
            for base in (ends, starts, deltas, ranges)
        )
        for code in range(start, min(end, 0xFFFE) + 1):
            if spread:
                where = ranges + 2 * segment + spread + 2 * (code - start)
                glyph = struct.unpack_from(">H", cmap, where)[0]
                glyph = (glyph + delta) & 0xFFFF if glyph else 0
            else:
                glyph = (code + delta) & 0xFFFF
            mapping[code] = glyph
    return mapping


def build_cmap(codes):
    """A format 4 table mapping `codes[i]` to glyph `i + 1`."""
    segments = [(code, code, (index + 1 - code) & 0xFFFF) for index, code in enumerate(codes)]
    segments.append((0xFFFF, 0xFFFF, 1))
    count = len(segments)
    power = 1 << (count.bit_length() - 1)
    body = struct.pack(
        ">HHHH", 2 * count, 2 * power, power.bit_length() - 1, 2 * (count - power)
    )
    body += b"".join(struct.pack(">H", end) for _, end, _ in segments) + b"\0\0"
    body += b"".join(struct.pack(">H", start) for start, _, _ in segments)
    body += b"".join(struct.pack(">H", delta) for _, _, delta in segments)
    body += b"\0\0" * count
    subtable = struct.pack(">HHH", 4, 6 + len(body), 0) + body
    # One record: Windows platform, Unicode BMP.
    return struct.pack(">HHHHI", 0, 1, 3, 1, 12) + subtable


def checksum(data):
    data = data + b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def subset(data):
    tables = read_tables(data)
    mapping = glyph_ids(tables["cmap"])
    old_ids = [0] + [mapping[code] for code in CODE_POINTS]

    long_loca = struct.unpack_from(">h", tables["head"], 50)[0]
    loca = tables["loca"]
    if long_loca:
        offsets = struct.unpack(f">{len(loca) // 4}I", loca)
    else:
        offsets = [2 * value for value in struct.unpack(f">{len(loca) // 2}H", loca)]

    metrics_count = struct.unpack_from(">H", tables["hhea"], 34)[0]
    glyf, new_offsets, hmtx = b"", [0], b""
    for old in old_ids:
        glyph = tables["glyf"][offsets[old] : offsets[old + 1]]
        if glyph and struct.unpack_from(">h", glyph)[0] < 0:
            raise SystemExit(f"glyph {old} is composite: not handled")
        glyf += glyph + b"\0" * (-len(glyph) % 4)
        new_offsets.append(len(glyf))
        advance = struct.unpack_from(">H", tables["hmtx"], 4 * min(old, metrics_count - 1))[0]
        if old < metrics_count:
            bearing = tables["hmtx"][4 * old + 2 : 4 * old + 4]
        else:
            start = 4 * metrics_count + 2 * (old - metrics_count)
            bearing = tables["hmtx"][start : start + 2]
        hmtx += struct.pack(">H", advance) + bearing

    head = bytearray(tables["head"])
    struct.pack_into(">I", head, 8, 0)
    struct.pack_into(">h", head, 50, 1)
    hhea = bytearray(tables["hhea"])
    struct.pack_into(">H", hhea, 34, len(old_ids))
    maxp = bytearray(tables["maxp"])
    struct.pack_into(">H", maxp, 4, len(old_ids))
    os2 = bytearray(tables["OS/2"])
    struct.pack_into(">HH", os2, 64, CODE_POINTS[0], CODE_POINTS[-1])

    output = {
        "OS/2": bytes(os2),
        "cmap": build_cmap(CODE_POINTS),
        "glyf": glyf,
        "head": bytes(head),
        "hhea": bytes(hhea),
        "hmtx": hmtx,
        "loca": struct.pack(f">{len(new_offsets)}I", *new_offsets),
        "maxp": bytes(maxp),
        "name": tables["name"],
        # Version 3.0: no glyph names.
        "post": struct.pack(">I", 0x00030000) + tables["post"][4:32],
    }

    count = len(output)
    power = 1 << (count.bit_length() - 1)
    font = struct.pack(
        ">IHHHH", 0x00010000, count, 16 * power, power.bit_length() - 1, 16 * (count - power)
    )
    offset = 12 + 16 * count
    body, head_offset = b"", 0
    for tag, table in sorted(output.items()):
        if tag == "head":
            head_offset = offset
        font += struct.pack(">4sIII", tag.encode("ascii"), checksum(table), offset, len(table))
        padded = table + b"\0" * (-len(table) % 4)
        body += padded
        offset += len(padded)
    font = bytearray(font + body)
    struct.pack_into(">I", font, head_offset + 8, (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF)
    return bytes(font)


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    with open(sys.argv[1], "rb") as source:
        data = source.read()
    with open(sys.argv[2], "wb") as target:
        target.write(subset(data))


if __name__ == "__main__":
    main()
