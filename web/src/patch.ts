// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Puts a new drawing in place of an old one and keeps the elements where they are the same ones,
// so that what moves goes on moving and a level can glide to its new place.

/** What the page itself adds to a drawing. */
const OWN = ["tabindex", "role", "aria-label"];

/** Whether two elements differ in their attributes and texts only. */
function alike(old: Element, next: Element): boolean {
  if (old.tagName !== next.tagName || old.children.length !== next.children.length) return false;
  return [...old.children].every((child, i) => alike(child, next.children[i] as Element));
}

function take(old: Element, next: Element): void {
  for (const { name } of [...old.attributes]) {
    if (!next.hasAttribute(name) && !OWN.includes(name)) old.removeAttribute(name);
  }
  for (const { name, value } of [...next.attributes]) {
    if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  }
  if (old.children.length === 0) {
    if (old.textContent !== next.textContent) old.textContent = next.textContent;
    return;
  }
  [...old.children].forEach((child, i) => take(child, next.children[i] as Element));
}

/** Makes `old` look like `next` and returns what stands there now: `old` itself, or `next`. */
export function patch(old: Element, next: Element): Element {
  if (alike(old, next)) {
    take(old, next);
    return old;
  }
  old.replaceWith(next);
  return next;
}
