#!/usr/bin/env python3
"""Reduces the Phosphor icon font to the glyphs the settings, the command palette,
the toasts and the tabs use (stdlib only).

Source: `src/regular/Phosphor.ttf` of the npm package `@phosphor-icons/web` 2.1.2.
Usage: scripts/subset-icon-font.py <Phosphor.ttf> assets/fonts/phosphor-subset.ttf

Add a code point (see `style.css` of the same package) to `CODE_POINTS` when a new
icon is needed, and keep `section_icon` of the settings view, `group_icon` of the
command palette, `toast_icon` of the bubbles and `TabIcon::glyph` in step. The glyphs of
`DRAWN` are not Phosphor ones: they are drawn here, so the subset itself can be given
as the source to add one.
"""

import math
import struct
import sys

CODE_POINTS = [
    0xE094,  # arrows-clockwise
    0xE0CE,  # bell
    0xE0E6,  # book-open
    0xE0EA,  # bookmark-simple
    0xE196,  # clipboard
    0xE1A0,  # clock-counter-clockwise
    0xE1BC,  # code
    0xE1C2,  # coffee
    0xE1D6,  # crosshair
    0xE1DA,  # cube
    0xE1DE,  # database
    0xE256,  # folder-open
    0xE270,  # gear
    0xE278,  # git-branch
    0xE288,  # globe
    0xE2CE,  # info
    0xE2D8,  # keyboard
    0xE2DE,  # lightning
    0xE2E2,  # link
    0xE390,  # package
    0xE3B4,  # pencil-simple
    0xE3E8,  # question
    0xE3FE,  # rocket-launch
    0xE478,  # tag
    0xE4A2,  # translate
    0xE4C2,  # user
    0xE4E2,  # warning-circle
    0xE4EA,  # wifi-high
    0xE546,  # columns
    0xE5DA,  # app-window
    0xE628,  # gauge
    0xE69A,  # selection
    0xE6A2,  # sparkle
    0xE6C8,  # palette
    0xE6D6,  # layout
    0xE6EE,  # text-aa
    0xE778,  # tabs
    0xE78C,  # shipping-container
    0xE7D8,  # cursor-text
    0xE80E,  # hammer
    0xEAE8,  # terminal-window
    0xEB24,  # file-js
    0xEB28,  # file-rs
    0xEB2C,  # file-py
    0xEB7A,  # scroll
    0xF000,  # robot, drawn below
    0xF001,  # command block, drawn below
    0xF002,  # reset arrow, drawn below
    0xF003,  # projection screen, drawn below
]


def box(left, bottom, right, top, hole=False, cut=0):
    """A contour of a rectangle with its corners cut; a hole turns the other way."""
    points = [
        (left, bottom + cut),
        (left, top - cut),
        (left + cut, top),
        (right - cut, top),
        (right, top - cut),
        (right, bottom + cut),
        (right - cut, bottom),
        (left + cut, bottom),
    ]
    if not cut:
        points = points[::2]
    return points[::-1] if hole else points


def turning_arrow(x, y, radius, thickness, start, end, head):
    """A ring sector from the angle `start` clockwise to `end`, in degrees, with an arrow
    head at `start` pointing counter-clockwise."""

    def at(angle, distance):
        turn = math.radians(angle)
        return (
            round(x + distance * math.cos(turn)),
            round(y + distance * math.sin(turn)),
        )

    steps = 24
    angles = [start + (end - start) * step / steps for step in range(steps + 1)]
    ring = [at(angle, radius) for angle in angles]
    ring += [at(angle, radius - thickness) for angle in reversed(angles)]
    middle = radius - thickness / 2
    base_x, base_y = at(start, middle)
    turn = math.radians(start)
    tip = (
        round(base_x - head * math.sin(turn)),
        round(base_y + head * math.cos(turn)),
    )
    return [ring, [at(start, middle - 0.75 * head), tip, at(start, middle + 0.75 * head)]]


# Glyphs drawn here, on the 1024 units grid of the font: the contours of each.
DRAWN = {
    0xF000: [  # robot: head, eyes, mouth, antenna and ears
        box(144, 64, 880, 672, cut=96),
        box(208, 128, 816, 608, hole=True, cut=48),
        box(320, 368, 416, 464),
        box(608, 368, 704, 464),
        box(352, 208, 672, 272),
        box(480, 640, 544, 800),
        box(448, 768, 576, 896, cut=40),
        box(64, 256, 144, 480, cut=24),
        box(880, 256, 960, 480, cut=24),
    ],
    0xF001: [  # command block: a card, its header line and two lines of output
        box(128, 96, 896, 800, cut=96),
        box(192, 160, 832, 736, hole=True, cut=48),
        box(192, 576, 832, 640),
        box(272, 408, 688, 472),
        box(272, 264, 560, 328),
    ],
    # Reset: a counter-clockwise arrow.
    0xF002: turning_arrow(528, 448, 368, 88, 140, -170, 224),
    0xF003: [  # projection screen: its case, the screen, and the two legs of its stand
        box(480, 832, 544, 928, cut=24),
        box(64, 752, 960, 832, cut=24),
        box(128, 272, 896, 752),
        box(192, 336, 832, 688, hole=True),
        [(272, 64), (432, 272), (512, 272), (352, 64)],
        [(672, 64), (512, 272), (592, 272), (752, 64)],
    ],
}


def drawn_glyph(contours):
    """A simple TrueType glyph of straight contours."""
    points = [point for contour in contours for point in contour]
    xs, ys = zip(*points)
    glyph = struct.pack(">hhhhh", len(contours), min(xs), min(ys), max(xs), max(ys))
    end = -1
    for contour in contours:
        end += len(contour)
        glyph += struct.pack(">H", end)
    glyph += struct.pack(">H", 0)  # no instructions
    glyph += b"\x01" * len(points)  # on the curve, coordinates on two bytes
    for values in (xs, ys):
        previous = 0
        for value in values:
            glyph += struct.pack(">h", value - previous)
            previous = value
    return glyph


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
    codes = [None] + CODE_POINTS

    long_loca = struct.unpack_from(">h", tables["head"], 50)[0]
    loca = tables["loca"]
    if long_loca:
        offsets = struct.unpack(f">{len(loca) // 4}I", loca)
    else:
        offsets = [2 * value for value in struct.unpack(f">{len(loca) // 2}H", loca)]

    metrics_count = struct.unpack_from(">H", tables["hhea"], 34)[0]
    glyf, new_offsets, hmtx = b"", [0], b""
    for code in codes:
        if code in DRAWN:
            glyph = drawn_glyph(DRAWN[code])
            glyf += glyph + b"\0" * (-len(glyph) % 4)
            new_offsets.append(len(glyf))
            hmtx += struct.pack(">Hh", 1024, min(x for c in DRAWN[code] for x, _ in c))
            continue
        old = 0 if code is None else mapping[code]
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
    struct.pack_into(">H", hhea, 34, len(codes))
    maxp = bytearray(tables["maxp"])
    struct.pack_into(">H", maxp, 4, len(codes))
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
