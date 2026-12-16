// SPEC-EDT-010 T-1 and T-2: the message catalog mechanism and locale negotiation.
import { HISTORY_LABELS } from "@chromavel/engine-client";
import { parse } from "@formatjs/icu-messageformat-parser";
import { afterEach, expect, test, vi } from "vitest";

import { devCatalog } from "../dev/messages";
import {
  type Catalog,
  catalogLocales,
  createTranslator,
  negotiateLocale,
  PSEUDO_LOCALE,
  setActiveLocale,
  SOURCE_LOCALE,
  textDirection,
} from "./catalog";
import { applyLocale } from "./locale";
import { catalog, errorMessage, labelMessage } from "./messages";

const constructed = vi.hoisted(() => ({ count: 0 }));
vi.mock("intl-messageformat", async (importOriginal) => {
  const original = await importOriginal<typeof import("intl-messageformat")>();
  class Counting extends original.IntlMessageFormat {
    constructor(...args: ConstructorParameters<typeof original.IntlMessageFormat>) {
      super(...args);
      constructed.count += 1;
    }
  }
  return { ...original, IntlMessageFormat: Counting };
});

afterEach(() => {
  setActiveLocale(SOURCE_LOCALE);
});

const fixture = {
  source: {
    "a.plain": "Hello",
    "a.param": "Hello, {name}",
    "a.plural": "{count, plural, one {# layer} other {# layers}}",
    "a.select": "{kind, select, image {Image} other {Shape}}",
  },
  translations: { fr: { "a.plain": "Bonjour" } },
} as const satisfies Catalog<string>;

test.each([
  ["application", catalog],
  ["development", devCatalog],
] as const)("t1 every %s message is valid ICU", (_name, { source }) => {
  for (const message of Object.values<string>(source)) expect(() => parse(message)).not.toThrow();
});

test("t1 plural, select and parameters format", () => {
  const t = createTranslator<keyof typeof fixture.source>(fixture);
  expect(t("a.param", { name: "Ada" })).toBe("Hello, Ada");
  expect(t("a.plural", { count: 1 })).toBe("1 layer");
  expect(t("a.plural", { count: 3 })).toBe("3 layers");
  expect(t("a.select", { kind: "image" })).toBe("Image");
  expect(t("a.select", { kind: "text" })).toBe("Shape");
});

test("t1 a translation is used, and a missing message falls back to English", () => {
  const t = createTranslator<keyof typeof fixture.source>(fixture);
  setActiveLocale("fr");
  expect(t("a.plain")).toBe("Bonjour");
  expect(t("a.param", { name: "Ada" })).toBe("Hello, Ada");
  expect(catalogLocales(fixture)).toEqual(["en", "fr"]);
});

test("t1 a missing parameter throws; errorMessage falls back to the generic message", () => {
  const t = createTranslator<keyof typeof fixture.source>(fixture);
  expect(() => t("a.param")).toThrow();
  expect(errorMessage({ code: "bridge.protocol_mismatch", severity: "fatal" })).toBe(
    "Something went wrong (bridge.protocol_mismatch).",
  );
  expect(
    errorMessage({
      code: "bridge.protocol_mismatch",
      severity: "fatal",
      params: { engine: 2, client: 1 },
    }),
  ).toBe(
    "This page and its engine are from different versions (engine 2, page 1). Reload the page.",
  );
  expect(errorMessage({ code: "nope.unknown", severity: "error" })).toBe(
    "Something went wrong (nope.unknown).",
  );
});

test("t1 each message is compiled once per locale (TR-10)", () => {
  const t = createTranslator<keyof typeof fixture.source>(fixture);
  const before = constructed.count;
  t("a.param", { name: "A" });
  t("a.param", { name: "B" });
  t("a.plain");
  expect(constructed.count - before).toBe(2);
  setActiveLocale("fr");
  t("a.plain");
  t("a.plain");
  expect(constructed.count - before).toBe(3);
});

test("t1 the pseudo-locale accents literal text and leaves parameters untouched", () => {
  const t = createTranslator<keyof typeof fixture.source>(fixture);
  setActiveLocale(PSEUDO_LOCALE);
  expect(t("a.param", { name: "Ada" })).toBe("[Ĥéļļö, Ada]");
  expect(t("a.plural", { count: 2 })).toBe("[2 ļàýéŕš]");
  expect(t("a.select", { kind: "image" })).toBe("[Îɱàĝé]");
});

test("history labels format with their count; an unknown code shows the code", () => {
  expect(labelMessage({ code: "command.insert_node" })).toBe("Insert layer");
  expect(labelMessage({ code: "command.delete_nodes", params: { count: 3 } })).toBe(
    "Delete 3 layers",
  );
  expect(labelMessage({ code: "command.delete_nodes" })).toBe("command.delete_nodes");
  expect(labelMessage({ code: "command.not_known" })).toBe("command.not_known");
});

test("t2 negotiateLocale prefers exact, then language, then English", () => {
  const available = ["en", "fr", "pt-BR"];
  expect(negotiateLocale(["pt-BR"], available)).toBe("pt-BR");
  expect(negotiateLocale(["fr-CA", "en"], available)).toBe("fr");
  expect(negotiateLocale(["pt-PT"], available)).toBe("pt-BR");
  expect(negotiateLocale(["de-CH", "fr"], available)).toBe("fr");
  expect(negotiateLocale(["de-CH"], available)).toBe("en");
  expect(negotiateLocale(["not a tag", "fr"], available)).toBe("fr");
  expect(negotiateLocale([], available)).toBe("en");
});

test("t2 text direction follows the locale's script", () => {
  expect(textDirection("en")).toBe("ltr");
  expect(textDirection("ar")).toBe("rtl");
  expect(textDirection("he-IL")).toBe("rtl");
  expect(textDirection("fa")).toBe("rtl");
  expect(textDirection(PSEUDO_LOCALE)).toBe("ltr");
});

test("t2 applyLocale sets the active locale, lang and dir; the pseudo-locale only when allowed", () => {
  const documentElement = { lang: "", dir: "" };
  vi.stubGlobal("document", { documentElement });
  try {
    const options = { requested: ["en-GB"], available: ["en"], search: "?locale=en-XA" };
    expect(applyLocale({ ...options, allowPseudo: false })).toBe("en");
    expect(documentElement).toEqual({ lang: "en", dir: "ltr" });
    expect(applyLocale({ ...options, allowPseudo: true })).toBe(PSEUDO_LOCALE);
    expect(documentElement).toEqual({ lang: PSEUDO_LOCALE, dir: "ltr" });
  } finally {
    vi.unstubAllGlobals();
  }
});

test("SPEC-ENG-003 every engine history label is a message that takes its parameters", () => {
  const t = createTranslator(catalog);
  for (const label of HISTORY_LABELS) {
    expect(Object.hasOwn(catalog.source, label), label).toBe(true);
    expect(t(label, { count: 2 })).not.toBe("");
  }
  expect(t("command.delete_nodes", { count: 1 })).toBe("Delete layer");
  expect(t("command.delete_nodes", { count: 3 })).toBe("Delete 3 layers");
});
