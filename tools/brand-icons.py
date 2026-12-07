#!/usr/bin/env python3
"""Build RetsurfIcons.ttf: retsurf's own icon glyphs, on Phosphor's metrics.

    tools/brand-icons.py   (run from the repository root; needs fontTools)

Writes resources/fonts/RetsurfIcons.ttf. Phosphor's metrics place each glyph in the
em square as a Phosphor icon; the code points lie in a private-use plane Phosphor
leaves free. src/ui/theme/fonts.rs names them in `brand`; tools/pixel-icons.py
rasterizes them for the Retro theme.

SUN: the logo's striped sun, a filled disc the sea cuts into bands.
SUNSET: the sun in Phosphor's line style, an outlined dome over horizon and sea bars.
Cuts and bars lie on whole toolbar pixel rows, which keeps them sharp there and on the
pixel grid.
"""

import math

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = "resources/fonts/RetsurfIcons.ttf"
# Phosphor's metrics: its drawing grid scaled into the em.
UPEM = 1024
ASCENT = 960
DESCENT = ASCENT - UPEM
GRID = 256
SCALE = UPEM // GRID
# Glyph size in the toolbar, in pixels: the cuts sit on its rows.
TOOLBAR_PX = 19
ROW = GRID / TOOLBAR_PX
# Points along each side of an arc.
ARC_STEPS = 48

# The sun's disc on the drawing grid, and the rows it keeps, in toolbar pixel rows:
# the dome, then a wide band and a narrow one, a row of sea before each.
SUN_CENTRE, SUN_RADIUS = (128, 139), 96
SUN_ROWS = ((None, 11), (12, 14), (15, 16))

# The sunset in toolbar pixel rows: outline top, stroke width, each bar's top row
# (horizon first).
SUNSET_TOP = 2
SUNSET_STROKE = 2
SUNSET_BARS = (8, 11, 14)

# Name -> code point, in Supplementary Private Use Area-A.
CODE_POINTS = {"SUN": 0xF0000, "SUNSET": 0xF0001}


def to_font(x, y):
    """A drawing-grid point (y down) in font units (y up)."""
    return round(x * SCALE), round(ASCENT - y * SCALE)


def outline(pen, points):
    """Draws drawing-grid `points` as one clockwise contour."""
    points = [to_font(x, y) for x, y in points]
    # Shoelace sum: positive when the font's y-up turn is counter-clockwise.
    if sum(x0 * y1 - x1 * y0 for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1])) > 0:
        points.reverse()
    pen.moveTo(points[0])
    for p in points[1:]:
        pen.lineTo(p)
    pen.closePath()


def disc_slice(pen, centre, radius, top, bottom):
    """Draws the part of the disc between grid rows `top` and `bottom` as one clockwise contour."""
    cx, cy = centre

    def angle(y):
        return math.asin(max(-1.0, min(1.0, (cy - y) / radius)))

    a0, a1 = angle(top), angle(bottom)
    right = [(cx + radius * math.cos(a), cy - radius * math.sin(a))
             for a in (a0 + (a1 - a0) * i / ARC_STEPS for i in range(ARC_STEPS + 1))]
    left = [(2 * cx - x, y) for x, y in reversed(right)]
    outline(pen, right + left)


def half_ring(pen, centre, outer, inner):
    """Draws the upper half of the ring around `centre` between radii `inner` and `outer`, cut square on the centre's row."""
    cx, cy = centre
    steps = [math.pi * i / ARC_STEPS for i in range(ARC_STEPS + 1)]
    over = [(cx - outer * math.cos(a), cy - outer * math.sin(a)) for a in steps]
    back = [(cx + inner * math.cos(a), cy - inner * math.sin(a)) for a in steps]
    outline(pen, over + back)


def bar(pen, cx, half, top, bottom):
    """Draws a round-ended bar between grid rows `top` and `bottom`, its tips `half` either side of `cx`."""
    r = (bottom - top) / 2
    cy = top + r
    steps = [math.pi * i / ARC_STEPS for i in range(ARC_STEPS + 1)]
    right = [(cx + half - r + r * math.sin(a), cy - r * math.cos(a)) for a in steps]
    left = [(cx - half + r - r * math.sin(a), cy + r * math.cos(a)) for a in steps]
    outline(pen, right + left)


def sun():
    pen = TTGlyphPen(None)
    cx, cy = SUN_CENTRE
    for first, last in SUN_ROWS:
        top = cy - SUN_RADIUS if first is None else first * ROW
        disc_slice(pen, SUN_CENTRE, SUN_RADIUS, top, last * ROW)
    return pen.glyph()


def sunset():
    pen = TTGlyphPen(None)
    stroke = SUNSET_STROKE * ROW
    horizon = SUNSET_BARS[0] * ROW + stroke / 2
    radius = horizon - SUNSET_TOP * ROW
    half_ring(pen, (GRID / 2, horizon), radius, radius - stroke)
    for top in SUNSET_BARS:
        depth = top * ROW + stroke / 2 - horizon
        # The horizon runs a row past the disc; a band is the disc's chord.
        half = radius + ROW if depth == 0 else math.sqrt(radius ** 2 - depth ** 2)
        bar(pen, GRID / 2, half, top * ROW, top * ROW + stroke)
    return pen.glyph()


GLYPHS = {"SUN": sun, "SUNSET": sunset}


def main():
    order = [".notdef", *GLYPHS]
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    metrics = {".notdef": (UPEM, 0)}
    for name, draw in GLYPHS.items():
        glyph = draw()
        glyph.recalcBounds(None)
        glyphs[name] = glyph
        metrics[name] = (UPEM, glyph.xMin)
    fb = FontBuilder(UPEM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({CODE_POINTS[name]: name for name in GLYPHS})
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=ASCENT, descent=DESCENT)
    fb.setupOS2(sTypoAscender=ASCENT, sTypoDescender=DESCENT, sTypoLineGap=0,
                usWinAscent=ASCENT, usWinDescent=-DESCENT)
    fb.setupNameTable({"familyName": "Retsurf Icons", "styleName": "Regular"})
    fb.setupPost()
    fb.save(OUT)
    print(f"{OUT}: {len(GLYPHS)} icons")


if __name__ == "__main__":
    main()
