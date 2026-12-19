#!/usr/bin/env python3
"""Build the Phosphor Pixel fonts: the Phosphor icons retsurf uses, rasterized 1-bit
onto the VGA font's grid for the Retro theme.

    tools/pixel-icons.py   (run from the repository root after adding an icon;
                            needs Pillow and fontTools)

Reads the egui-phosphor checkout Cargo.lock pins, collects every `bold::NAME` and
`fill::NAME` under src/, and writes resources/fonts/PhosphorPixel-{Bold,Fill}.ttf.
The filled font takes the outlined names too: a lit glyph swaps to its fill.
Every `brand_icons::NAME` joins the bold font from resources/fonts/RetsurfIcons.ttf
(tools/brand-icons.py) at its code point there.
A glyph maps the icon's em square onto a GRID-pixel square two VGA cells wide; the
fonts share the VGA face's units per em, ascent and descent, so rows line up.
An icon missing from these fonts falls back to Phosphor, smoothed.
"""

import glob
import os
import re
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

GRID = 16
UNIT = 100
UPEM = GRID * UNIT
ASCENT = 12 * UNIT
DESCENT = ASCENT - UPEM
OUT = "resources/fonts/PhosphorPixel-{}.ttf"
BRAND = "resources/fonts/RetsurfIcons.ttf"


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


def brand_points():
    """The brand font's code point per glyph name."""
    return {name: cp for cp, name in TTFont(BRAND).getBestCmap().items()}


def used_names():
    used = {"bold": set(), "fill": set(), "brand": set()}
    for path in glob.glob("src/**/*.rs", recursive=True):
        text = open(path).read()
        for variant, name in re.findall(r"\b(bold|fill|brand_icons)::([A-Z][A-Z0-9_]*)\b", text):
            used["brand" if variant == "brand_icons" else variant].add(name)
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


def build(variant, sources):
    """Writes the pixel font of `variant` from `sources`: (font path, code points by
    name, names to take, glyph name prefix) each."""
    order, cmap, glyphs, metrics = [".notdef"], {}, {".notdef": TTGlyphPen(None).glyph()}, {".notdef": (UPEM, 0)}
    for path, points, names, prefix in sources:
        font = ImageFont.truetype(path, GRID)
        for name in sorted(names):
            if name not in points:
                continue
            key = prefix + name
            order.append(key)
            cmap[points[name]] = key
            glyphs[key], bearing = glyph(pixels(font, points[name]))
            metrics[key] = (UPEM, bearing)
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
    used = used_names()
    # Prefixed: a brand glyph may share a name with a Phosphor one.
    brand = (BRAND, brand_points(), used.pop("brand"), "brand.")
    used["fill"] |= used["bold"]
    for variant, names in used.items():
        sources = [(f"{root}/res/Phosphor-{variant.title()}.ttf", code_points(root, variant), names, "")]
        if variant == "bold":
            sources.append(brand)
        build(variant, sources)


if __name__ == "__main__":
    main()
