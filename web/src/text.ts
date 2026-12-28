// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Every text of the page in every language.

const en = {
  skip: "Skip to the screen",
  units: "Units",
  inside: "units inside",
  overview: "Overview",
  connected: "connected",
  noConnection: "no connection, values are old",
  alarms: "Alarms",
  urgent: "urgent",
  high: "high",
  medium: "medium",
  low: "low",
  shelved: "Shelved",
  journal: "Journal",
  priority: "Priority",
  state: "State",
  since: "Since",
  alarm: "Alarm",
  place: "Place",
  normal: "normal",
  active: "active",
  acknowledged: "acknowledged",
  returned: "returned, not acknowledged",
  unknown: "value unknown",
  shelvedUntil: "shelved until",
  acknowledge: "Acknowledge",
  shelve: "Shelve",
  unshelve: "Unshelve",
  yourName: "Your name",
  whoFirst: "Write your name first, it goes into the journal.",
  refused: "That did not work:",
  nothing: "No alarms.",
  nothingShelved: "Nothing is shelved.",
  time: "Time",
  change: "Change",
  by: "By",
  until: "until",
  raised: "raised",
  over: "back to normal",
  wasShelved: "shelved",
  unshelved: "unshelved",
  lost: "device lost",
  found: "device found",
  window: "Time window",
  hour: "last hour",
  day: "last 24 hours",
  week: "last 7 days",
  month: "last 30 days",
  find: "Find in text or place",
  older: "Older",
  nothingHappened: "Nothing happened in this time.",
  trend: "Trend",
  addTag: "Add a tag",
  tenMinutes: "last 10 minutes",
  live: "Live",
  text: "Text",
  lowest: "Lowest",
  highest: "Highest",
  last: "Last",
  remove: "Remove",
  chooseTags: "Choose up to eight tags.",
  tooMany: "Eight tags are the most.",
  earlier: "Earlier",
  later: "Later",
  language: "Language",
  theme: "Colours",
  auto: "as the system",
  light: "light",
  dark: "dark",
  missing: "There is no such screen.",
  failed: "The server gave no answer:",
  loading: "Loading…",
  close: "Close",
  noValues: "Nothing is measured here.",
  noHistory: "This server keeps no history.",
  bad: "bad value",
  offline: "device does not answer",
  none: "not read yet",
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
  noConnection: "bağlantı yok, değerler eski",
  alarms: "Alarmlar",
  urgent: "acil",
  high: "yüksek",
  medium: "orta",
  low: "düşük",
  shelved: "Susturulmuş",
  journal: "Olay günlüğü",
  priority: "Öncelik",
  state: "Durum",
  since: "Başlangıç",
  alarm: "Alarm",
  place: "Yer",
  normal: "normal",
  active: "aktif",
  acknowledged: "onaylandı",
  returned: "düzeldi, onaylanmadı",
  unknown: "değer bilinmiyor",
  shelvedUntil: "şu zamana kadar susturuldu:",
  acknowledge: "Onayla",
  shelve: "Sustur",
  unshelve: "Susturmayı kaldır",
  yourName: "Adınız",
  whoFirst: "Önce adınızı yazın; günlüğe kaydedilir.",
  refused: "Bu yapılamadı:",
  nothing: "Alarm yok.",
  nothingShelved: "Susturulmuş alarm yok.",
  time: "Zaman",
  change: "Değişiklik",
  by: "Yapan",
  until: "bitiş:",
  raised: "oluştu",
  over: "normale döndü",
  wasShelved: "susturuldu",
  unshelved: "susturma bitti",
  lost: "cihaz kayboldu",
  found: "cihaz geri geldi",
  window: "Zaman aralığı",
  hour: "son 1 saat",
  day: "son 24 saat",
  week: "son 7 gün",
  month: "son 30 gün",
  find: "Metin veya yer ara",
  older: "Daha eski",
  nothingHappened: "Bu sürede bir şey olmadı.",
  trend: "Trend",
  addTag: "Etiket ekle",
  tenMinutes: "son 10 dakika",
  live: "Canlı",
  text: "Açıklama",
  lowest: "En düşük",
  highest: "En yüksek",
  last: "Son",
  remove: "Kaldır",
  chooseTags: "En çok sekiz etiket seçin.",
  tooMany: "En çok sekiz etiket gösterilir.",
  earlier: "Geri",
  later: "İleri",
  language: "Dil",
  theme: "Renkler",
  auto: "sistem gibi",
  light: "açık",
  dark: "koyu",
  missing: "Böyle bir ekran yok.",
  failed: "Sunucu yanıt vermedi:",
  loading: "Yükleniyor…",
  close: "Kapat",
  noValues: "Burada ölçüm yok.",
  noHistory: "Bu sunucu geçmiş tutmuyor.",
  bad: "hatalı değer",
  offline: "cihaz yanıt vermiyor",
  none: "henüz okunmadı",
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

/** An address whose answer comes in the language of the page. */
export function told(address: string): string {
  return `${address}${address.includes("?") ? "&" : "?"}lang=${now}`;
}

/** 1234.5 or 1234,5 */
export function number(value: number, digits: number): string {
  return value.toLocaleString(now, { minimumFractionDigits: digits, maximumFractionDigits: digits, useGrouping: false });
}

/** A moment in the time of this computer; the server knows UTC only. */
export function time(at: number): string {
  return new Date(at).toLocaleString(now, { dateStyle: "short", timeStyle: "medium" });
}
