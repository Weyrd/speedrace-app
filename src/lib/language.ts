export const Language = { En: "en", Fr: "fr" } as const;
export type Language = (typeof Language)[keyof typeof Language];

const LANGUAGE_KEY = "language";

export function getStoredLanguage(): Language {
  const raw = localStorage.getItem(LANGUAGE_KEY);
  return Object.values(Language).find((l) => l === raw) ?? Language.En;
}

export function setStoredLanguage(language: Language): void {
  localStorage.setItem(LANGUAGE_KEY, language);
}
