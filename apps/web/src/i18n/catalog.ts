// The message catalog mechanism (SPEC-EDT-010 FR-24 – FR-26, TR-10): catalogs of ICU
// messages keyed by dotted IDs, English as the source with fallback, locale negotiation,
// and a pseudo-locale that makes untranslated text visible in tests.

import {
  isLiteralElement,
  isPluralElement,
  isSelectElement,
  isTagElement,
  type MessageFormatElement,
  parse,
  TYPE,
} from "@formatjs/icu-messageformat-parser";
import { IntlMessageFormat } from "intl-messageformat";

/** The source language: every message exists in it, and it is the fallback. */
export const SOURCE_LOCALE = "en";

/**
 * The pseudo-locale (SPEC-EDT-010 section 5): English with accented letters, each message
 * wrapped in brackets, parameter values untouched. Development and test-hooks builds only.
 */
export const PSEUDO_LOCALE = "en-XA";

/** Values a message's parameters take. */
export type MessageParams = Readonly<Record<string, boolean | number | string>>;

/** A catalog: the English source messages and translations, which may lack messages. */
export interface Catalog<Id extends string> {
  readonly source: Readonly<Record<Id, string>>;
  readonly translations?: Readonly<Record<string, Readonly<Partial<Record<Id, string>>>>>;
}

/** Formats message `id` of a catalog in the active locale. */
export type Translator<Id extends string> = (id: Id, params?: MessageParams) => string;

let active = SOURCE_LOCALE;

/** Sets the locale every translator formats in; set once at start-up (changing it reloads). */
export function setActiveLocale(locale: string): void {
  active = locale;
}

/** The locale set by `setActiveLocale`, `en` before. */
export function activeLocale(): string {
  return active;
}

/** The locales a catalog has messages for, the source first. */
export function catalogLocales(catalog: Catalog<string>): string[] {
  return [SOURCE_LOCALE, ...Object.keys(catalog.translations ?? {})];
}

/**
 * Returns a translator for `catalog`. Each message is parsed once per locale, on first
 * use, and cached (TR-10). A message missing from a translation falls back to English.
 * Throws when the message is not valid ICU or a parameter it uses is missing.
 */
export function createTranslator<Id extends string>(catalog: Catalog<Id>): Translator<Id> {
  const compiled = new Map<string, Map<Id, IntlMessageFormat>>();
  return (id, params) => {
    const locale = active;
    let messages = compiled.get(locale);
    if (messages === undefined) {
      messages = new Map();
      compiled.set(locale, messages);
    }
    let format = messages.get(id);
    if (format === undefined) {
      format = compile(catalog, locale, id);
      messages.set(id, format);
    }
    // Messages hold no rich-text tags, so formatting yields strings only.
    const result = format.format<string>(params);
    return Array.isArray(result) ? result.join("") : result;
  };
}

function compile<Id extends string>(
  catalog: Catalog<Id>,
  locale: string,
  id: Id,
): IntlMessageFormat {
  if (locale === PSEUDO_LOCALE) {
    return new IntlMessageFormat(pseudoLocalize(parse(catalog.source[id])), SOURCE_LOCALE);
  }
  const message = catalog.translations?.[locale]?.[id] ?? catalog.source[id];
  return new IntlMessageFormat(message, locale);
}

/**
 * The best of `available` for the user's `requested` locales (in preference order): an
 * exact match, else one with the same language, else the next requested locale, else
 * English. Invalid tags are skipped.
 */
export function negotiateLocale(
  requested: readonly string[],
  available: readonly string[],
): string {
  const offered = available.map((tag) => ({ tag, locale: new Intl.Locale(tag) }));
  for (const tag of requested) {
    let wanted: Intl.Locale;
    try {
      wanted = new Intl.Locale(tag);
    } catch {
      continue;
    }
    const exact = offered.find(({ locale }) => locale.baseName === wanted.baseName);
    if (exact !== undefined) return exact.tag;
    const language = offered.find(({ locale }) => locale.language === wanted.language);
    if (language !== undefined) return language.tag;
  }
  return SOURCE_LOCALE;
}

/** Scripts written right to left, as maximized by `Intl.Locale`. */
const RTL_SCRIPTS = new Set([
  "Adlm",
  "Arab",
  "Hebr",
  "Mand",
  "Nkoo",
  "Rohg",
  "Samr",
  "Syrc",
  "Thaa",
]);

/** The text direction of `locale`, from its likely script. */
export function textDirection(locale: string): "ltr" | "rtl" {
  const script = new Intl.Locale(locale).maximize().script;
  return script !== undefined && RTL_SCRIPTS.has(script) ? "rtl" : "ltr";
}

const PLAIN = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ACCENTED = Array.from("àƀçđéƒĝĥîĵķļɱñöþǫŕšţûṽŵẋýžÀƁÇĐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ");

/** `elements` with every literal letter accented and the whole wrapped in brackets. */
export function pseudoLocalize(elements: MessageFormatElement[]): MessageFormatElement[] {
  return [
    { type: TYPE.literal, value: "[" },
    ...accentElements(elements),
    { type: TYPE.literal, value: "]" },
  ];
}

function accentElements(elements: MessageFormatElement[]): MessageFormatElement[] {
  return elements.map((element) => {
    if (isLiteralElement(element)) return { ...element, value: accent(element.value) };
    if (isPluralElement(element) || isSelectElement(element)) {
      const options = Object.fromEntries(
        Object.entries(element.options).map(([key, option]) => [
          key,
          { ...option, value: accentElements(option.value) },
        ]),
      );
      return { ...element, options };
    }
    if (isTagElement(element)) return { ...element, children: accentElements(element.children) };
    return element;
  });
}

function accent(text: string): string {
  return Array.from(text, (char) => {
    const index = PLAIN.indexOf(char);
    return index === -1 ? char : (ACCENTED[index] ?? char);
  }).join("");
}
