import { useSyncExternalStore } from "react";

export type Lang = "ru" | "en";

export const LANGUAGES: { id: Lang; country: string; native: string; flag: string }[] = [
  { id: "ru", country: "Россия", native: "Русский", flag: "RU" },
  { id: "en", country: "США", native: "English", flag: "US" },
];

const STORAGE_KEY = "wincleaner.lang";

function detect(): Lang {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "ru" || saved === "en") return saved;
    return navigator.language.toLowerCase().startsWith("ru") ? "ru" : "en";
  } catch {
    return "ru";
  }
}

let current: Lang = detect();
const listeners = new Set<() => void>();

export function getLang(): Lang {
  return current;
}

function pushToBackend(lang: Lang) {
  import("@tauri-apps/api/core")
    .then(({ invoke }) => invoke("set_language", { lang }))
    .catch(() => {});
}

export function setLang(lang: Lang) {
  current = lang;
  try {
    localStorage.setItem(STORAGE_KEY, lang);
  } catch {
    /* storage may be unavailable */
  }
  pushToBackend(lang);
  listeners.forEach((l) => l());
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** React hook: current language plus a setter. */
export function useLang(): [Lang, (l: Lang) => void] {
  const lang = useSyncExternalStore(subscribe, getLang, getLang);
  return [lang, setLang];
}

/** Reads the language outside React. */
export function tr(ru: string, en: string): string {
  return current === "en" ? en : ru;
}

/**
 * Translation hook. Components call `const t = useT()` once and then use
 * `t("Чистка", "Cleaning")` right where the text is needed — no key files to
 * keep in sync, and the component re-renders when the language changes.
 */
export function useT() {
  // subscribing to the store is what makes the switch instant
  useSyncExternalStore(subscribe, getLang, getLang);
  return tr;
}

/** Pushes the saved language to Rust once at startup. */
export function syncLangWithBackend() {
  pushToBackend(current);
}
