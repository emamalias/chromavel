// SPEC-EDT-010 TR-3: the color tokens meet the WCAG 2.2 contrast targets in both themes,
// with and without increased contrast: text 4.5:1, focus ring and control boundaries 3:1.
// The rendered pages are also checked by axe in the browser tests (T-11).
// @vitest-environment node
/// <reference types="node" />
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

const css = readFileSync(new URL("tokens.css", import.meta.url), "utf8");

type Theme = "light" | "dark";
type Tokens = Map<string, Record<Theme, string>>;

function colorTokens(block: string): Tokens {
  const tokens: Tokens = new Map();
  const declaration = /--color-([\w-]+): light-dark\((#[0-9a-f]{6}), (#[0-9a-f]{6})\)/g;
  for (const [, name, light, dark] of block.matchAll(declaration)) {
    if (name !== undefined && light !== undefined && dark !== undefined) {
      tokens.set(name, { light, dark });
    }
  }
  return tokens;
}

const [base = "", afterContrast = ""] = css.split("@media (prefers-contrast: more)");
const [more = ""] = afterContrast.split("@media (forced-colors");
const variants: [string, Tokens][] = [
  ["default", colorTokens(base)],
  ["increased contrast", new Map([...colorTokens(base), ...colorTokens(more)])],
];

function luminance(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((start) => {
    const channel = parseInt(hex.slice(start, start + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return ((high ?? 0) + 0.05) / ((low ?? 0) + 0.05);
}

const surfaces = ["bg", "surface", "surface-raised", "surface-sunken"];
const pairs: (readonly [foreground: string, background: string, minimum: number])[] = [
  ...["text", "text-muted"].flatMap((fg) => surfaces.map((bg) => [fg, bg, 4.5] as const)),
  ...["accent", "danger"].flatMap((fg) =>
    ["bg", "surface", "surface-raised"].map((bg) => [fg, bg, 4.5] as const),
  ),
  ...["accent", "accent-hover", "accent-pressed"].map((bg) => ["text-on-accent", bg, 4.5] as const),
  ["text", "selected", 4.5] as const,
  ...["focus", "border-strong"].flatMap((fg) => surfaces.map((bg) => [fg, bg, 3] as const)),
];

test("tr3 the token file defines every color the contrast pairs use", () => {
  const defined = variants[0]?.[1] ?? new Map();
  for (const [fg, bg] of pairs) {
    expect(defined.has(fg), fg).toBe(true);
    expect(defined.has(bg), bg).toBe(true);
  }
});

test.each(
  variants.flatMap(([variant, tokens]) =>
    (["light", "dark"] as const).map((theme) => [variant, theme, tokens] as const),
  ),
)("tr3 contrast targets hold (%s, %s theme)", (_variant, theme, tokens) => {
  for (const [fg, bg, minimum] of pairs) {
    const ratio = contrast(tokens.get(fg)?.[theme] ?? "", tokens.get(bg)?.[theme] ?? "");
    expect(ratio, `${fg} on ${bg}`).toBeGreaterThanOrEqual(minimum);
  }
});
