(function () {
    const out = [];
    const vw = window.innerWidth, vh = window.innerHeight;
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
    const els = document.querySelectorAll(
        'a[href], button, input:not([type="hidden"]), select, textarea, summary, ' +
        '[onclick], [role="button"], [role="link"], [role="tab"], [contenteditable="true"]'
    );
    for (const el of els) {
        if (out.length >= 750) break; // 150 hints (5 entries each)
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
        out.push(r.left, r.top, r.width, r.height, href);
    }
    return out;
})()
