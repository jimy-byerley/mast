#!/usr/bin/env python3
"""draw the launcher icon: icons/mast.svg, the reference, and icons/<size>/mast.png for each
size, from the same description. png files are drawn with Pillow because the build environments
have no svg renderer.
    python3 scripts/make-icons.py

the icon is on one of the base shapes of the Sailfish app icon guide (the fully rounded one, a
circle), greyscale as the ones of sailtree and saillight: 86 units wide, a 0.3 gap on each side.
everything is drawn with round ended strokes
"""
import math
import os
from PIL import Image, ImageDraw

SIZES = [86, 108, 128, 172]
# drawn bigger then reduced, for smooth edges
OVERSAMPLING = 8
BOTTOM_LEFT, TOP_RIGHT = (0x24, 0x24, 0x24), (0x70, 0x70, 0x70)
# the antenna at the top of the mast, where the waves come from
TOP = (43, 29)
ANTENNA = 5
# the mast: two legs and a bar between them. (width, [points])
MAST = [
    (5, [(31, 70), (43, 36), (55, 70)]),
    (4, [(36.4, 55), (49.6, 55)]),
]
# waves on both sides: (radius, width, opacity, [(start, end) in turns from the top, clockwise])
WAVES = [
    (14, 4.6, 1.0, [(0.14, 0.36), (0.64, 0.86)]),
    (23.5, 4.6, 0.6, [(0.14, 0.36), (0.64, 0.86)]),
]


def point(radius, turn):
    angle = turn * 2 * math.pi
    return TOP[0] + radius * math.sin(angle), TOP[1] - radius * math.cos(angle)


def svg():
    lines = [
        '<?xml version="1.0" encoding="utf-8"?>',
        "<!-- launcher icon, written by scripts/make-icons.py with the png files of each size: on the",
        "     fully rounded base shape of the Sailfish app icon guide, greyscale -->",
        '<svg xmlns="http://www.w3.org/2000/svg" width="86" height="86" viewBox="0 0 86 86">',
        "  <defs>",
        '    <linearGradient id="background" gradientUnits="userSpaceOnUse" x1="8" y1="78" x2="78" y2="8">',
        '      <stop offset="0" stop-color="#%02x%02x%02x"/>' % BOTTOM_LEFT,
        '      <stop offset="1" stop-color="#%02x%02x%02x"/>' % TOP_RIGHT,
        "    </linearGradient>",
        "  </defs>",
        '  <circle fill="url(#background)" cx="43" cy="43" r="42.7"/>',
        "  <!-- a mast, its antenna and the waves around it -->",
        '  <g fill="none" stroke="#ffffff" stroke-linecap="round" stroke-linejoin="round">',
    ]
    for width, points in MAST:
        lines.append('    <path stroke-width="%g" d="M%s"/>' % (width, " L".join("%g %g" % corner for corner in points)))
    for radius, width, opacity, spans in WAVES:
        for start, end in spans:
            a, b = point(radius, start), point(radius, end)
            lines.append(
                '    <path stroke-width="%g" stroke-opacity="%g" d="M%.2f %.2f A%g %g 0 0 1 %.2f %.2f"/>'
                % (width, opacity, a[0], a[1], radius, radius, b[0], b[1])
            )
    lines.append("  </g>")
    lines.append('  <circle fill="#ffffff" cx="%g" cy="%g" r="%g"/>' % (TOP[0], TOP[1], ANTENNA))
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

    mask = Image.new("L", (side, side), 0)
    ImageDraw.Draw(mask).ellipse([value * scale for value in (0.3, 0.3, 85.7, 85.7)], fill=255)
    result = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    result.paste(gradient, (0, 0), mask)

    def disc(centre, radius):
        return [(centre[0] - radius) * scale, (centre[1] - radius) * scale,
                (centre[0] + radius) * scale, (centre[1] + radius) * scale]

    def add(shape):
        white = Image.new("RGBA", (side, side), (255, 255, 255, 255))
        white.putalpha(shape)
        return Image.alpha_composite(result, white)

    shape = Image.new("L", (side, side), 0)
    pen = ImageDraw.Draw(shape)
    for width, points in MAST:
        pen.line([(x * scale, y * scale) for x, y in points], fill=255, width=round(width * scale), joint="curve")
        for corner in points:
            pen.ellipse(disc(corner, width / 2), fill=255)
    pen.ellipse(disc(TOP, ANTENNA), fill=255)
    result = add(shape)
    for radius, width, opacity, spans in WAVES:
        level = round(255 * opacity)
        shape = Image.new("L", (side, side), 0)
        pen = ImageDraw.Draw(shape)
        for start, end in spans:
            pen.pieslice(disc(TOP, radius + width / 2), start * 360 - 90, end * 360 - 90, fill=level)
        pen.ellipse(disc(TOP, radius - width / 2), fill=0)
        for start, end in spans:
            for turn in (start, end):
                pen.ellipse(disc(point(radius, turn), width / 2), fill=level)
        result = add(shape)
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
