// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// Every text of the playground in every language.

const en = {
  example: "Example",
  card: "The language on one page",
  local: "Everything runs in this browser; the text is sent nowhere.",
  theme: "Colours",
  auto: "like the system",
  light: "light",
  dark: "dark",
  language: "Language",
  plantText: "Text of the plant",
  reading: "Reading …",
  noMistakes: "No mistakes.",
  screen: "Screen",
  run: "Run",
  pause: "Pause",
  speed: "Speed",
  restart: "Start again",
  equipment: "Equipment",
  start: "Start",
  stop: "Stop",
  trip: "Fault",
  reset: "Reset the fault",
  open: "Open",
  close: "Close",
  automatic: "Automatic",
  simulated: "Simulated, not a real plant",
  time: "Time",
  alarms: "Alarms",
  noAlarm: "No alarm.",
  events: "What happened",
  before: "The text has a mistake; this is the plant before it.",
  gaveUp: "That was too much for the playground. The plant started again.",
  failed: "The playground could not be loaded.",
};

export type Key = keyof typeof en;

const tr: Record<Key, string> = {
  example: "Örnek",
  card: "Dilin tamamı bir sayfada",
  local: "Her şey bu tarayıcıda çalışır; metin hiçbir yere gönderilmez.",
  theme: "Renkler",
  auto: "sistem gibi",
  light: "açık",
  dark: "koyu",
  language: "Dil",
  plantText: "Tesisin metni",
  reading: "Okunuyor …",
  noMistakes: "Hata yok.",
  screen: "Ekran",
  run: "Çalıştır",
  pause: "Duraklat",
  speed: "Hız",
  restart: "Baştan başlat",
  equipment: "Ekipman",
  start: "Başlat",
  stop: "Durdur",
  trip: "Arıza",
  reset: "Arızayı sıfırla",
  open: "Aç",
  close: "Kapat",
  automatic: "Otomatik",
  simulated: "Benzetim, gerçek tesis değil",
  time: "Zaman",
  alarms: "Alarmlar",
  noAlarm: "Alarm yok.",
  events: "Neler oldu",
  before: "Metinde hata var; bu, hatadan önceki tesis.",
  gaveUp: "Bu, deneme sayfası için fazlaydı. Tesis baştan başladı.",
  failed: "Deneme sayfası yüklenemedi.",
};

const TABLES = { en, tr };
let table: Record<Key, string> = en;

export function speak(language: keyof typeof TABLES): void {
  table = TABLES[language];
  document.documentElement.lang = language;
}

export function t(key: Key): string {
  return table[key];
}
