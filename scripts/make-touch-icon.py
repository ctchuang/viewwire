#!/usr/bin/env python3
"""Renders web/favicon.svg to web/apple-touch-icon.png.

Uses only the Python standard library. It understands only what the favicon
uses: <rect> elements with x, y, width, height, rx, and a #rrggbb fill.

The first rect is the background. iOS rounds the corners of home screen
icons itself and shows transparent pixels as black, so the background is
drawn as a full, unrounded square and the image has no alpha channel.
"""

import struct
import sys
import xml.etree.ElementTree as ElementTree
import zlib
from pathlib import Path

SIZE = 180
# Samples per pixel along each axis, for antialiasing.
SUPERSAMPLE = 4

WEB = Path(__file__).resolve().parent.parent / "web"


def read_rects(svg_path):
    root = ElementTree.parse(svg_path).getroot()
    view_box = [float(v) for v in root.get("viewBox").split()]
    rects = []
    for element in root.iter("{http://www.w3.org/2000/svg}rect"):
        fill = element.get("fill").lstrip("#")
        rects.append(
            {
                "x": float(element.get("x", 0)),
                "y": float(element.get("y", 0)),
                "width": float(element.get("width")),
                "height": float(element.get("height")),
                "rx": float(element.get("rx", 0)),
                "color": tuple(int(fill[i : i + 2], 16) for i in (0, 2, 4)),
            }
        )
    return view_box, rects


def inside(rect, x, y):
    """Whether (x, y) is inside the rounded rectangle."""
    half_w, half_h = rect["width"] / 2, rect["height"] / 2
    radius = min(rect["rx"], half_w, half_h)
    dx = abs(x - (rect["x"] + half_w)) - (half_w - radius)
    dy = abs(y - (rect["y"] + half_h)) - (half_h - radius)
    if dx <= 0 or dy <= 0:
        return dx <= radius and dy <= radius
    return dx * dx + dy * dy <= radius * radius


def render(view_box, rects):
    min_x, min_y, width, height = view_box
    background, layers = rects[0], rects[1:]
    samples = SUPERSAMPLE * SUPERSAMPLE
    rows = []
    for py in range(SIZE):
        row = bytearray([0])  # PNG filter type: none
        for px in range(SIZE):
            total = [0, 0, 0]
            for sy in range(SUPERSAMPLE):
                for sx in range(SUPERSAMPLE):
                    x = min_x + (px + (sx + 0.5) / SUPERSAMPLE) * width / SIZE
                    y = min_y + (py + (sy + 0.5) / SUPERSAMPLE) * height / SIZE
                    color = background["color"]
                    for layer in layers:
                        if inside(layer, x, y):
                            color = layer["color"]
                    for channel in range(3):
                        total[channel] += color[channel]
            row.extend(round(value / samples) for value in total)
        rows.append(bytes(row))
    return b"".join(rows)


def png(pixels):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 2, 0, 0, 0)  # 8-bit RGB
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(pixels, 9))
        + chunk(b"IEND", b"")
    )


def main():
    view_box, rects = read_rects(WEB / "favicon.svg")
    output = WEB / "apple-touch-icon.png"
    output.write_bytes(png(render(view_box, rects)))
    print(f"Wrote {output}", file=sys.stderr)


if __name__ == "__main__":
    main()
