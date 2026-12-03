#!/usr/bin/env python3
"""Pixel Phosphor: the Phosphor icons retsurf draws, rasterized 1-bit at 16 px into
the TrueType fonts the Retro theme sets them in, so they sit on the VGA font's grid.

Run from the repository root after adding an icon; needs Pillow and fontTools:

    tools/pixel-icons.py

It finds the egui-phosphor checkout Cargo.lock pins, collects every `bold::NAME` and
`fill::NAME` under src/, and writes resources/fonts/PhosphorPixel-{Bold,Fill}.ttf.
Each glyph maps the icon's em square onto a 16x16 grid filling two VGA cells: the
fonts share the VGA face's units per em, ascent and descent, so a row lines up.
An icon missing from these fonts still draws, from Phosphor itself, smoothed.
"""

import glob
import os
import re
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from PIL import Image, ImageDraw, ImageFont

GRID = 16
UNIT = 100
UPEM = GRID * UNIT
ASCENT = 12 * UNIT
DESCENT = ASCENT - UPEM
OUT = "resources/fonts/PhosphorPixel-{}.ttf"


def checkout():
    lock = open("Cargo.lock").read()
    rev = re.search(r'name = "egui-phosphor"\n[^\n]*\nsource = "git\+[^#]*#([0-9a-f]+)"', lock).group(1)
    home = os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo"))
    found = glob.glob(f"{home}/git/checkouts/egui-phosphor-*/{rev[:7]}")
    if not found:
        sys.exit(f"no egui-phosphor checkout for {rev}: run cargo fetch")
    return found[0]


def code_points(root, variant):
    text = open(f"{root}/src/variants/{variant}.rs").read()
    return {name: int(cp, 16) for name, cp in re.findall(r'pub const (\w+): &str = "\\u\{([0-9A-F]+)\}";', text)}


def used_names():
    used = {"bold": set(), "fill": set()}
    for path in glob.glob("src/**/*.rs", recursive=True):
        text = open(path).read()
        for variant, name in re.findall(r"\b(bold|fill)::([A-Z][A-Z0-9_]*)\b", text):
            used[variant].add(name)
        for variant, names in re.findall(r"egui_phosphor::(bold|fill)::\{([^}]*)\}", text):
            used[variant].update(n.strip() for n in names.split(",") if n.strip())
    return used


def pixels(font, cp):
    image = Image.new("1", (GRID, GRID), 0)
    draw = ImageDraw.Draw(image)
    draw.fontmode = "1"
    draw.text((0, 0), chr(cp), font=font, fill=1, anchor="la")
    return [[image.getpixel((x, y)) for x in range(GRID)] for y in range(GRID)]


def rectangles(grid):
    """Runs of lit pixels per row, stacked down while the next row repeats them."""
    rects, open_runs = [], {}
    for y in range(GRID + 1):
        runs = set()
        if y < GRID:
            x = 0
            while x < GRID:
                if grid[y][x]:
                    start = x
                    while x < GRID and grid[y][x]:
                        x += 1
                    runs.add((start, x))
                x += 1
        for run in list(open_runs):
            if run not in runs:
                rects.append((*run, open_runs.pop(run), y))
        for run in runs:
            open_runs.setdefault(run, y)
    return rects


def glyph(grid):
    """The glyph of `grid`'s lit pixels, and its left side bearing."""
    pen = TTGlyphPen(None)
    rects = rectangles(grid)
    for x0, x1, y0, y1 in rects:
        top, bottom = ASCENT - y0 * UNIT, ASCENT - y1 * UNIT
        pen.moveTo((x0 * UNIT, top))
        pen.lineTo((x1 * UNIT, top))
        pen.lineTo((x1 * UNIT, bottom))
        pen.lineTo((x0 * UNIT, bottom))
        pen.closePath()
    # Hinting places the outline by the bearing, so it must be the outline's left edge.
    return pen.glyph(), min((x0 for x0, _, _, _ in rects), default=0) * UNIT


def build(root, variant, names):
    points = code_points(root, variant)
    font = ImageFont.truetype(f"{root}/res/Phosphor-{variant.title()}.ttf", GRID)
    order, cmap, glyphs, metrics = [".notdef"], {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": (UPEM, 0)}
    for name in sorted(names):
        if name not in points:
            continue
        order.append(name)
        cmap[points[name]] = name
        glyphs[name], bearing = glyph(pixels(font, points[name]))
        metrics[name] = (UPEM, bearing)
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT)
    fb.setupOS2(sTypoAscender=ASCENT, sTypoDescender=DESCENT, sTypoLineGap=0,
                usWinAscent=ASCENT, usWinDescent=-DESCENT)
    fb.setupNameTable({"familyName": "Phosphor Pixel", "styleName": variant.title()})
    fb.setupPost()
    fb.save(OUT.format(variant.title()))
    print(f"{OUT.format(variant.title())}: {len(order) - 1} icons")


def main():
    root = checkout()
    for variant, names in used_names().items():
        build(root, variant, names)


if __name__ == "__main__":
    main()
