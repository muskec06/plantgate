// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Every text of the page in every language.

const en = {
  skip: "Skip to the screen",
  units: "Units",
  inside: "units inside",
  overview: "Overview",
  connected: "connected",
  lost: "no connection, values are old",
  alarms: "Alarms",
  urgent: "urgent",
  high: "high",
  medium: "medium",
  low: "low",
  language: "Language",
  theme: "Colours",
  auto: "as the system",
  light: "light",
  dark: "dark",
  missing: "There is no such screen.",
  failed: "The server gave no answer:",
  loading: "Loading…",
  closer: "Closer (+)",
  wider: "Wider (−)",
  whole: "Whole screen (0)",
};

export type Key = keyof typeof en;

const tr: Record<Key, string> = {
  skip: "Ekrana geç",
  units: "Birimler",
  inside: "alt birim",
  overview: "Genel görünüm",
  connected: "bağlı",
  lost: "bağlantı yok, değerler eski",
  alarms: "Alarmlar",
  urgent: "acil",
  high: "yüksek",
  medium: "orta",
  low: "düşük",
  language: "Dil",
  theme: "Renkler",
  auto: "sistem gibi",
  light: "açık",
  dark: "koyu",
  missing: "Böyle bir ekran yok.",
  failed: "Sunucu yanıt vermedi:",
  loading: "Yükleniyor…",
  closer: "Yakınlaştır (+)",
  wider: "Uzaklaştır (−)",
  whole: "Tüm ekran (0)",
};

export const LANGUAGES = { en: "English", tr: "Türkçe" } as const;
export type Language = keyof typeof LANGUAGES;

const TABLES: Record<Language, Record<Key, string>> = { en, tr };
let now: Language = "en";

export function setLanguage(language: Language): void {
  now = language;
  document.documentElement.lang = language;
}

export function t(key: Key): string {
  return TABLES[now][key];
}
