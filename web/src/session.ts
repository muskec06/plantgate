// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Who is signed in, where somebody has to be, and the form for it.

import { Refused, getJson, postJson } from "./api.js";
import { h } from "./dom.js";
import { t } from "./text.js";

interface Session {
  required: boolean;
  name?: string;
  role?: string;
  /** May acknowledge and shelve. */
  operate?: boolean;
}

let now: Session = { required: false };

/** Asks the server; false when somebody has to sign in first. */
export async function mayEnter(): Promise<boolean> {
  now = await getJson<Session>("/api/session");
  return !now.required || now.name !== undefined;
}

/** The name that the server knows; without one the page asks for it (D-042). */
export function signedIn(): string | undefined {
  return now.name;
}

export function mayOperate(): boolean {
  return !now.required || now.operate === true;
}

export async function signOut(): Promise<void> {
  await postJson("/api/session/end", {});
}

export function signInForm(done: () => void): HTMLElement {
  const name = h("input", { type: "text", autocomplete: "username", required: true, maxlength: "64", id: "name" });
  const password = h("input", { type: "password", autocomplete: "current-password", required: true, id: "password" });
  const trouble = h("p", { role: "alert", class: "trouble" });
  const button = h("button", { type: "submit" }, t("signIn"));
  const form = h(
    "form",
    { class: "page sign-in" },
    h("h2", {}, t("signIn")),
    h("label", { for: "name" }, t("name")),
    name,
    h("label", { for: "password" }, t("password")),
    password,
    button,
    trouble,
  );
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    button.disabled = true;
    postJson("/api/session", { name: name.value, password: password.value })
      .then(done)
      .catch((error: unknown) => {
        const status = error instanceof Refused ? error.status : 0;
        trouble.textContent = status === 401 ? t("wrongPassword") : status === 429 ? t("waitABit") : `${t("failed")} ${String(error)}`;
        password.value = "";
        password.focus();
      })
      .finally(() => (button.disabled = false));
  });
  window.setTimeout(() => name.focus());
  return form;
}
