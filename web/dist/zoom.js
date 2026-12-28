// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Zoom and pan of a drawing by its viewBox. At first all of it is visible.
/** Pixels per unit at which a small drawing stops growing with the window. */
const LARGEST_FIT = 1.5;
const LARGEST = 8;
/** Pixels a pointer may move and still be a click. */
const STILL = 5;
export function zoomable(host, svg) {
    const { width, height } = svg.viewBox.baseVal;
    svg.removeAttribute("width");
    svg.removeAttribute("height");
    svg.setAttribute("preserveAspectRatio", "xMinYMin meet");
    let [x, y, scale] = [0, 0, 1];
    let touched = false;
    const fit = () => Math.min(host.clientWidth / width, host.clientHeight / height, LARGEST_FIT);
    const show = () => {
        if (host.clientWidth === 0 || host.clientHeight === 0)
            return;
        if (!touched)
            [x, y, scale] = [0, 0, fit()];
        const [w, h] = [host.clientWidth / scale, host.clientHeight / scale];
        // some of the drawing always stays in the window
        x = Math.min(Math.max(x, -w * 0.8), width - w * 0.2);
        y = Math.min(Math.max(y, -h * 0.8), height - h * 0.2);
        svg.setAttribute("viewBox", `${x} ${y} ${w} ${h}`);
    };
    /** Around a place in pixels from the corner of the host. */
    const around = (factor, px, py) => {
        const next = Math.min(Math.max(scale * factor, fit() / 2), LARGEST);
        x += px / scale - px / next;
        y += py / scale - py / next;
        scale = next;
        touched = true;
        show();
    };
    const pan = (dx, dy) => {
        x -= dx / scale;
        y -= dy / scale;
        touched = true;
        show();
    };
    const by = (factor) => {
        if (factor === undefined) {
            touched = false;
            show();
        }
        else {
            around(factor, host.clientWidth / 2, host.clientHeight / 2);
        }
    };
    const fingers = new Map();
    let way = 0;
    const place = (event) => {
        const corner = host.getBoundingClientRect();
        return { x: event.clientX - corner.left, y: event.clientY - corner.top };
    };
    host.addEventListener("wheel", (event) => {
        event.preventDefault();
        const at = place(event);
        // lines or pixels, by browser and device
        const step = event.deltaMode === 0 ? event.deltaY / 500 : event.deltaY / 15;
        around(Math.exp(-Math.min(Math.max(step, -0.5), 0.5)), at.x, at.y);
    }, { passive: false });
    host.addEventListener("pointerdown", (event) => {
        if (event.button !== 0)
            return;
        if (fingers.size === 0)
            way = 0;
        fingers.set(event.pointerId, place(event));
    });
    host.addEventListener("pointermove", (event) => {
        const from = fingers.get(event.pointerId);
        if (!from)
            return;
        const to = place(event);
        const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1];
        way += Math.hypot(to.x - from.x, to.y - from.y);
        fingers.set(event.pointerId, to);
        if (other) {
            const [before, after] = [from, to].map((p) => Math.hypot(p.x - other.x, p.y - other.y));
            if (before && after)
                around(after / before, other.x, other.y);
        }
        else if (way > STILL) {
            // from now on it gets the moves outside of the window too
            host.setPointerCapture(event.pointerId);
            pan(to.x - from.x, to.y - from.y);
        }
    });
    for (const end of ["pointerup", "pointercancel", "pointerleave"]) {
        host.addEventListener(end, (event) => fingers.delete(event.pointerId));
    }
    host.addEventListener("keydown", (event) => {
        if (event.ctrlKey || event.metaKey || event.altKey)
            return;
        const keys = {
            "+": () => by(1.25),
            "-": () => by(0.8),
            "0": () => by(),
            ArrowLeft: () => pan(60, 0),
            ArrowRight: () => pan(-60, 0),
            ArrowUp: () => pan(0, 60),
            ArrowDown: () => pan(0, -60),
        };
        const act = keys[event.key];
        if (!act)
            return;
        event.preventDefault();
        act();
    });
    // in the next frame: what changes a size again while sizes are told is a loop to the browser
    new ResizeObserver(() => requestAnimationFrame(show)).observe(host);
    return { by, moved: () => way > STILL };
}
