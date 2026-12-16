// Bundled fonts in the browser (SPEC-TYP-001 section 5): `LoadFont` is answered with
// the file's bytes from the build, and with `font.unavailable` for anything else.
import { expect, test } from "vitest";

import { BUNDLED_FONT_URLS, loadFont } from "./fonts";

const MANIFEST = [
  "Inter-Variable.ttf",
  "Inter-Italic-Variable.ttf",
  "SourceSerif4-Variable.ttf",
  "JetBrainsMono-Variable.ttf",
  "NotoSansArabic-Variable.ttf",
  "NotoSansHebrew-Variable.ttf",
  "NotoSansDevanagari-Variable.ttf",
  "NotoSansSC-Regular.otf",
  "NotoEmoji-Variable.ttf",
];

test("every bundled font has a URL in assets/fonts", () => {
  expect(Object.keys(BUNDLED_FONT_URLS).sort()).toEqual([...MANIFEST].sort());
  for (const [file, url] of Object.entries(BUNDLED_FONT_URLS)) {
    expect(url.endsWith(`/assets/fonts/${file}`)).toBe(true);
  }
});

test("a bundled font is fetched from its URL", async () => {
  const fetched: string[] = [];
  const reply = await loadFont("Inter-Variable.ttf", (url) => {
    fetched.push(url);
    return Promise.resolve(new Response(new Uint8Array([1, 2, 3])));
  });
  expect(fetched).toEqual([BUNDLED_FONT_URLS["Inter-Variable.ttf"]]);
  expect(reply).toEqual({ type: "Font", bytes: new Uint8Array([1, 2, 3]) });
});

test("other names and failed fetches are font.unavailable", async () => {
  const never = () => Promise.reject(new Error("must not fetch"));
  for (const file of ["../secret", "toString", "Inter.ttf"]) {
    const reply = await loadFont(file, never);
    expect(reply).toMatchObject({ type: "Failed", error: { code: "font.unavailable" } });
  }
  const missing = await loadFont("Inter-Variable.ttf", () =>
    Promise.resolve(new Response(null, { status: 404 })),
  );
  expect(missing).toMatchObject({ type: "Failed", error: { code: "font.unavailable" } });
  const offline = await loadFont("Inter-Variable.ttf", () =>
    Promise.reject(new TypeError("offline")),
  );
  expect(offline).toMatchObject({ type: "Failed", error: { code: "font.unavailable" } });
});
