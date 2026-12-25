(function (PAGE_COLORS) {
    const out = [];
    const vw = window.innerWidth, vh = window.innerHeight;
    const MAX_HINTS = 150, ENTRIES = 7;
    // A hit test walks the whole page, so a few probes find the fixed and sticky
    // boxes floating over it, and one more per pair of layers tells which is on top.
    const position = new Map();
    const floating = (hit) => {
        for (let n = hit; n !== null; n = n.parentElement) {
            if (!position.has(n)) position.set(n, window.getComputedStyle(n).position);
            const p = position.get(n);
            if (p === 'fixed' || p === 'sticky') return n;
        }
        return null;
    };
    const covers = [];
    for (const [fx, fy] of [[0.5, 0], [0.5, 0.5], [0.5, 1], [0, 0.5], [1, 0.5]]) {
        const hit = document.elementFromPoint(Math.min(fx * vw, vw - 1), Math.min(fy * vh, vh - 1));
        const box = hit && floating(hit);
        if (box && !covers.some((c) => c.box === box)) {
            covers.push({ box, rect: box.getBoundingClientRect() });
        }
    }
    // Whether a floating box is drawn over `el` at (x, y). A cover is taken as
    // opaque over its whole rect: decided once per cover and per layer `el` sits in.
    const onTop = new Map();
    const covered = (el, x, y) => {
        const layer = covers.findIndex((c) => c.box.contains(el));
        return covers.some((cover, i) => {
            const { box, rect } = cover;
            if (box.contains(el) || x < rect.left || x >= rect.right || y < rect.top || y >= rect.bottom) {
                return false;
            }
            const key = i + ':' + layer;
            if (!onTop.has(key)) {
                // A hit test finds nothing off the viewport: probe at its edge instead.
                const hit = document.elementFromPoint(
                    Math.min(Math.max(x, 0), vw - 1), Math.min(Math.max(y, 0), vh - 1));
                if (hit === null) return false;
                onTop.set(key, box.contains(hit));
            }
            return onTop.get(key);
        });
    };

    // With PAGE_COLORS, each hint also carries the colors its element is drawn
    // in, as 0xRRGGBB (-1 unknown): its text, and the ground under it.
    const root = document.documentElement;
    // Forced dark paints its own root and inverts the rest: colors are read off
    // the light page, then turned as the filter turns them.
    const inverted = PAGE_COLORS && window.getComputedStyle(root).filter.includes('invert');
    // The Filter Effects spec's luminance weights.
    const LUMA = [0.213, 0.715, 0.072];
    const WHITE = [255, 255, 255];
    // A computed `rgb()`/`rgba()` color; null for any other color space.
    const parse = (css) => {
        if (!css.startsWith('rgb')) return null;
        const v = css.match(/[\d.]+/g).map(Number);
        return { rgb: v.slice(0, 3), a: v.length > 3 ? v[3] : 1 };
    };
    // `top` laid over the opaque `under`; null when either is unknown.
    const over = (top, under) =>
        top && under && top.rgb.map((c, k) => c * top.a + under[k] * (1 - top.a));
    const grounds = new Map();
    const groundOf = (n) => {
        if (n === null || (inverted && n === root)) return WHITE;
        if (!grounds.has(n)) {
            const bg = parse(window.getComputedStyle(n).backgroundColor);
            grounds.set(n, bg && bg.a >= 1 ? bg.rgb : over(bg, groundOf(n.parentElement)));
        }
        return grounds.get(n);
    };
    // A color as the page shows it: `invert(1) hue-rotate(180deg)` under forced
    // dark, where the half turn mirrors a color through its luma exactly.
    const shown = (rgb) => {
        if (!inverted) return rgb;
        const flipped = rgb.map((c) => 255 - c);
        const luma = flipped.reduce((sum, c, k) => sum + c * LUMA[k], 0);
        return flipped.map((c) => Math.min(255, Math.max(0, 2 * luma - c)));
    };
    const hex = (rgb) => shown(rgb).reduce((n, c) => n * 256 + Math.round(c), 0);

    const els = document.querySelectorAll(
        'a[href], button, input:not([type="hidden"]), select, textarea, summary, ' +
        '[onclick], [role="button"], [role="link"], [role="tab"], [contenteditable="true"]'
    );
    for (const el of els) {
        if (out.length >= MAX_HINTS * ENTRIES) break;
        const r = el.getBoundingClientRect();
        if (r.width < 2 || r.height < 2) continue;
        if (r.bottom < 0 || r.right < 0 || r.top > vh || r.left > vw) continue;
        const s = window.getComputedStyle(el);
        if (s.visibility !== 'visible' || s.pointerEvents === 'none') continue;
        // A hint's click lands at the box's center.
        if (covered(el, r.left + r.width / 2, r.top + r.height / 2)) continue;
        // el.href on an <a> is the resolved absolute URL; restrict to http(s)
        // so "open in new tab" skips javascript:/mailto:/fragment links (those
        // fall back to a normal click). '' marks a non-link clickable.
        const href = (el.tagName === 'A' && /^https?:/i.test(el.href)) ? el.href : '';
        let ink = null, ground = null;
        if (PAGE_COLORS) {
            ground = groundOf(el);
            ink = over(parse(s.color), ground);
        }
        out.push(r.left, r.top, r.width, r.height, href, ink ? hex(ink) : -1, ink ? hex(ground) : -1);
    }
    return out;
})
