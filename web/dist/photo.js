// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The photo of an equipment in its faceplate: it helps to find the right pump on site.
import { h } from "./dom.js";
import { t } from "./text.js";
export function photo(id, name) {
    const text = `${t("photoOf")} ${name}`;
    const image = () => h("img", { src: `/api/photo?of=${encodeURIComponent(id)}`, alt: text });
    const large = h("dialog", { class: "photo", "aria-label": text });
    const small = image();
    const button = h("button", { type: "button", class: "photo", title: t("larger"), "aria-label": `${text}, ${t("larger")}` }, small);
    const element = h("section", {}, button, large);
    button.addEventListener("click", () => {
        const copy = small.cloneNode();
        large.replaceChildren(h("button", { type: "button", class: "close", "aria-label": t("close"), title: t("close") }, "×"), copy);
        // the bar with the alarms stays in sight
        const bar = document.querySelector("header")?.getBoundingClientRect().bottom ?? 0;
        large.style.setProperty("--bar", `${bar}px`);
        large.showModal();
    });
    // anywhere, as it covers the page
    large.addEventListener("click", () => large.close());
    small.addEventListener("error", () => element.replaceChildren(h("p", { class: "source" }, t("noPhoto"))));
    return { element, large: () => large.open };
}
