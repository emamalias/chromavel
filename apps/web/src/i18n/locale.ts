// Chooses the locale at start-up (SPEC-EDT-010 FR-25) and applies it to the document.

import { negotiateLocale, PSEUDO_LOCALE, setActiveLocale, textDirection } from "./catalog";

/**
 * Negotiates the locale from the browser's `requested` locales against `available`, or
 * takes the pseudo-locale when `allowPseudo` and the query string has `locale=en-XA`;
 * makes it the active locale and sets `lang` and `dir` on the document. Returns it.
 */
export function applyLocale(options: {
  requested: readonly string[];
  available: readonly string[];
  search: string;
  allowPseudo: boolean;
}): string {
  const pseudo =
    options.allowPseudo && new URLSearchParams(options.search).get("locale") === PSEUDO_LOCALE;
  const locale = pseudo ? PSEUDO_LOCALE : negotiateLocale(options.requested, options.available);
  setActiveLocale(locale);
  document.documentElement.lang = locale;
  document.documentElement.dir = textDirection(locale);
  return locale;
}
