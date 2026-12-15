#!/usr/bin/env python3
"""draw the launcher icon: icons/mast.svg, the reference, and icons/<size>/mast.png for each
size, from the same description. png files are drawn with Pillow because the build environments
have no svg renderer.
    python3 scripts/make-icons.py

the icon is the grid of the state chart of the app, kept schematic: its rings and the line the arcs
start from, without arcs. it is on one of the base shapes of the Sailfish app icon guide: a circle
with one angular corner. greyscale as the ones of sailtree and
saillight: 86 units wide, a 0.3 gap on each side
"""
import math
import os
from PIL import Image, ImageDraw

SIZES = [86, 108, 128, 172]
# drawn bigger then reduced, for smooth edges
OVERSAMPLING = 8
BOTTOM_LEFT, TOP_RIGHT = (0x24, 0x24, 0x24), (0x70, 0x70, 0x70)
EDGE = 0.3
# radius of the three rounded corners. the bottom right one is angular
CORNER = 42.7
CENTRE = (43, 43)
# circles separating the rings: (radius, width, opacity)
RINGS = [(11, 3.4, 1.0), (21.5, 3.4, 1.0), (32, 3.4, 1.0)]
# the line arcs start from, down from the first circle: (from radius, to radius, width, opacity)
ZERO = (11, 38, 3.4, 1.0)
# arcs from the bottom, clockwise: (radius, width, opacity, length in turns). none: only the grid
ARCS = []
# where arcs start, in turns from the top
START = 0.5


def point(radius, turn):
    angle = turn * 2 * math.pi
    return CENTRE[0] + radius * math.sin(angle), CENTRE[1] - radius * math.cos(angle)


def svg():
    low, high = EDGE, 86 - EDGE
    lines = [
        '<?xml version="1.0" encoding="utf-8"?>',
        "<!-- launcher icon, written by scripts/make-icons.py with the png files of each size: the state",
        "     chart of the app on a base shape of the Sailfish app icon guide, a circle with one",
        "     angular corner. greyscale -->",
        '<svg xmlns="http://www.w3.org/2000/svg" width="86" height="86" viewBox="0 0 86 86">',
        "  <defs>",
        '    <linearGradient id="background" gradientUnits="userSpaceOnUse" x1="8" y1="78" x2="78" y2="8">',
        '      <stop offset="0" stop-color="#%02x%02x%02x"/>' % BOTTOM_LEFT,
        '      <stop offset="1" stop-color="#%02x%02x%02x"/>' % TOP_RIGHT,
        "    </linearGradient>",
        "  </defs>",
        '  <path fill="url(#background)" d="M%g %g H%g A%g %g 0 0 1 %g %g V%g H%g A%g %g 0 0 1 %g %g V%g A%g %g 0 0 1 %g %g Z"/>'
        % (low + CORNER, low, high - CORNER, CORNER, CORNER, high, low + CORNER, high, low + CORNER,
           CORNER, CORNER, low, high - CORNER, low + CORNER, CORNER, CORNER, low + CORNER, low),
        "  <!-- the rings and the line the arcs start from -->",
        '  <g fill="none" stroke="#ffffff">',
    ]
    for radius, width, opacity in RINGS:
        lines.append('    <circle stroke-width="%g" stroke-opacity="%g" cx="%g" cy="%g" r="%g"/>'
                     % (width, opacity, CENTRE[0], CENTRE[1], radius))
    a, b = point(ZERO[0], START), point(ZERO[1], START)
    lines.append('    <path stroke-width="%g" stroke-opacity="%g" d="M%.2f %.2f L%.2f %.2f"/>' % (ZERO[2], ZERO[3], a[0], a[1], b[0], b[1]))
    for radius, width, opacity, length in ARCS:
        a, b = point(radius, START), point(radius, START + length)
        lines.append('    <path stroke-width="%g" stroke-opacity="%g" d="M%.2f %.2f A%g %g 0 %d 1 %.2f %.2f"/>'
                     % (width, opacity, a[0], a[1], radius, radius, 1 if length > 0.5 else 0, b[0], b[1]))
    lines.append("  </g>")
    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def icon(size):
    scale = size * OVERSAMPLING / 86
    side = size * OVERSAMPLING

    # background: gradient from the bottom left to the top right
    gradient = Image.new("RGB", (side, side))
    pixels = gradient.load()
    for y in range(side):
        for x in range(side):
            # position along the diagonal from (8, 78) to (78, 8), in icon units
            t = ((x / scale - 8) + (78 - y / scale)) / 140
            t = min(1, max(0, t))
            pixels[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(BOTTOM_LEFT, TOP_RIGHT))

    low, high = EDGE * scale, (86 - EDGE) * scale
    mask = Image.new("L", (side, side), 0)
    pen = ImageDraw.Draw(mask)
    pen.rounded_rectangle([low, low, high, high], radius=CORNER * scale, fill=255)
    # the angular corner
    pen.rectangle([side / 2, side / 2, high, high], fill=255)
    result = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    result.paste(gradient, (0, 0), mask)

    def disc(radius):
        return [(CENTRE[0] - radius) * scale, (CENTRE[1] - radius) * scale,
                (CENTRE[0] + radius) * scale, (CENTRE[1] + radius) * scale]

    def add(shape):
        white = Image.new("RGBA", (side, side), (255, 255, 255, 255))
        white.putalpha(shape)
        return Image.alpha_composite(result, white)

    def band(radius, width, opacity, start, length):
        """a piece of ring, flat at both ends"""
        level = round(255 * opacity)
        shape = Image.new("L", (side, side), 0)
        pen = ImageDraw.Draw(shape)
        if length >= 1:
            pen.ellipse(disc(radius + width / 2), fill=level)
        else:
            pen.pieslice(disc(radius + width / 2), start * 360 - 90, (start + length) * 360 - 90, fill=level)
        pen.ellipse(disc(radius - width / 2), fill=0)
        return shape

    for radius, width, opacity in RINGS:
        result = add(band(radius, width, opacity, 0, 1))
    shape = Image.new("L", (side, side), 0)
    a, b = point(ZERO[0], START), point(ZERO[1], START)
    ImageDraw.Draw(shape).line([(a[0] * scale, a[1] * scale), (b[0] * scale, b[1] * scale)],
                               fill=round(255 * ZERO[3]), width=round(ZERO[2] * scale))
    result = add(shape)
    for radius, width, opacity, length in ARCS:
        result = add(band(radius, width, opacity, START, length))
    return result.resize((size, size), Image.LANCZOS)


def main():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    os.makedirs(os.path.join(root, "icons"), exist_ok=True)
    with open(os.path.join(root, "icons", "mast.svg"), "w") as file:
        file.write(svg())
    print("icons/mast.svg")
    for size in SIZES:
        folder = os.path.join(root, "icons", f"{size}x{size}")
        os.makedirs(folder, exist_ok=True)
        icon(size).save(os.path.join(folder, "mast.png"))
        print(f"icons/{size}x{size}/mast.png")


if __name__ == "__main__":
    main()
