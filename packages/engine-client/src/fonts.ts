// Bundled fonts in the browser (SPEC-TYP-001 section 5): the engine asks for a file at
// its first use with a `LoadFont` host request; the bytes come from the application's
// build, where each file below is emitted as an asset, and are fetched on demand.

import type { HostReply } from "./generated/protocol";

/** URLs of the bundled font files, by file name (`assets/fonts/`). */
export const BUNDLED_FONT_URLS: Readonly<Record<string, string>> = {
  "Inter-Variable.ttf": new URL("../../../assets/fonts/Inter-Variable.ttf", import.meta.url).href,
  "Inter-Italic-Variable.ttf": new URL(
    "../../../assets/fonts/Inter-Italic-Variable.ttf",
    import.meta.url,
  ).href,
  "SourceSerif4-Variable.ttf": new URL(
    "../../../assets/fonts/SourceSerif4-Variable.ttf",
    import.meta.url,
  ).href,
  "JetBrainsMono-Variable.ttf": new URL(
    "../../../assets/fonts/JetBrainsMono-Variable.ttf",
    import.meta.url,
  ).href,
  "NotoSansArabic-Variable.ttf": new URL(
    "../../../assets/fonts/NotoSansArabic-Variable.ttf",
    import.meta.url,
  ).href,
  "NotoSansHebrew-Variable.ttf": new URL(
    "../../../assets/fonts/NotoSansHebrew-Variable.ttf",
    import.meta.url,
  ).href,
  "NotoSansDevanagari-Variable.ttf": new URL(
    "../../../assets/fonts/NotoSansDevanagari-Variable.ttf",
    import.meta.url,
  ).href,
  "NotoSansSC-Regular.otf": new URL("../../../assets/fonts/NotoSansSC-Regular.otf", import.meta.url)
    .href,
  "NotoEmoji-Variable.ttf": new URL("../../../assets/fonts/NotoEmoji-Variable.ttf", import.meta.url)
    .href,
};

function unavailable(file: string, debug: string): HostReply {
  return {
    type: "Failed",
    error: { code: "font.unavailable", severity: "warning", params: { file }, debug },
  };
}

/**
 * Answers a `LoadFont` request: the file's bytes, or `font.unavailable` for a name
 * outside the bundled set or a failed fetch. Never rejects.
 */
export async function loadFont(
  file: string,
  fetchFont: (url: string) => Promise<Response> = (url) => fetch(url),
): Promise<HostReply> {
  const url = Object.hasOwn(BUNDLED_FONT_URLS, file) ? BUNDLED_FONT_URLS[file] : undefined;
  if (url === undefined) return unavailable(file, "not a bundled font");
  try {
    const response = await fetchFont(url);
    if (!response.ok) return unavailable(file, `HTTP ${String(response.status)}`);
    return { type: "Font", bytes: new Uint8Array(await response.arrayBuffer()) };
  } catch (reason) {
    return unavailable(file, String(reason));
  }
}
