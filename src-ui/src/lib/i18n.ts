import type { Language } from "../types";
import ar from "../locales/ar.json";
import en from "../locales/en.json";

export type MessageKey = keyof typeof en;

const messages: Record<Language, Record<MessageKey, string>> = { en, ar };

export function translate(language: Language, key: MessageKey): string {
  return messages[language][key] ?? messages.en[key] ?? key;
}

export function translateFormat(
  language: Language,
  key: MessageKey,
  values: Record<string, string | number>,
): string {
  return Object.entries(values).reduce(
    (text, [name, value]) => text.replace(`{${name}}`, String(value)),
    translate(language, key),
  );
}
