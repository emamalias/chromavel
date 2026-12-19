// The fragment's carrier on the system clipboard (SPEC-EDT-008 FR-21): one `span` in
// `text/html` whose `data-chromavel-fragment` attribute holds the fragment's bytes in
// base64url without padding, and whose content is the fragment's plain text, escaped.
// Pasted HTML is untrusted: it is scanned as a string for that attribute and never parsed,
// inserted into the page or otherwise interpreted (TR-3, TR-4). The bytes are opaque here;
// only the engine reads them.

/** The attribute that marks the carrier. */
export const ATTRIBUTE = "data-chromavel-fragment";

/** The engine's fragment limit, 16 MiB (SPEC-EDT-008 TR-3). */
export const MAX_FRAGMENT_BYTES = 16 * 1024 * 1024;

/** The base64url length of `MAX_FRAGMENT_BYTES`, without padding: longer values are not
 * decoded. */
export const MAX_ATTRIBUTE_LENGTH = Math.ceil((MAX_FRAGMENT_BYTES * 4) / 3);

const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const VALUES = new Map<string, number>(
  Array.from({ length: ALPHABET.length }, (_, index) => [ALPHABET.charAt(index), index]),
);

/** `bytes` in base64url without padding. */
export function encodeBase64Url(bytes: Uint8Array): string {
  const chunks: string[] = [];
  let chunk = "";
  for (let index = 0; index < bytes.length; index += 3) {
    const a = bytes[index] ?? 0;
    const b = bytes[index + 1] ?? 0;
    const c = bytes[index + 2] ?? 0;
    const triple = (a << 16) | (b << 8) | c;
    const left = bytes.length - index;
    chunk += ALPHABET[(triple >> 18) & 63] ?? "";
    chunk += ALPHABET[(triple >> 12) & 63] ?? "";
    if (left > 1) chunk += ALPHABET[(triple >> 6) & 63] ?? "";
    if (left > 2) chunk += ALPHABET[triple & 63] ?? "";
    // Joining many short strings keeps large fragments from building one long rope.
    if (chunk.length >= 8192) {
      chunks.push(chunk);
      chunk = "";
    }
  }
  chunks.push(chunk);
  return chunks.join("");
}

/** The bytes of base64url `text` without padding; null when it is not that. */
export function decodeBase64Url(text: string): Uint8Array | null {
  if (text.length % 4 === 1) return null;
  const bytes = new Uint8Array(Math.floor((text.length * 3) / 4));
  let byte = 0;
  let bits = 0;
  let buffer = 0;
  for (const char of text) {
    const value = VALUES.get(char);
    if (value === undefined) return null;
    buffer = ((buffer << 6) | value) & 0xffffff;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      bytes[byte++] = (buffer >> bits) & 0xff;
    }
  }
  // The bits left over must be zero, as an encoder writes them.
  if ((buffer & ((1 << bits) - 1)) !== 0) return null;
  return bytes;
}

/** `text` safe as the content of an HTML element. */
export function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

/** The `text/html` that carries `fragment`, showing `text` to other applications. */
export function toCarrier(fragment: Uint8Array, text: string): string {
  return `<meta charset="utf-8"><span ${ATTRIBUTE}="${encodeBase64Url(fragment)}">${escapeHtml(text)}</span>`;
}

/** The fragment in pasted HTML; null when there is none, it is malformed or it is over the
 * limit (FR-21). */
export function fromCarrier(html: string): Uint8Array | null {
  let from = 0;
  for (;;) {
    const at = html.indexOf(ATTRIBUTE, from);
    if (at < 0) return null;
    from = at + ATTRIBUTE.length;
    // The attribute's name must end here, and its value follow: `="…"` or `='…'`.
    let index = from;
    while (html[index] === " ") index++;
    if (html[index] !== "=") continue;
    index++;
    while (html[index] === " ") index++;
    const quote = html[index];
    if (quote !== '"' && quote !== "'") continue;
    const end = html.indexOf(quote, index + 1);
    if (end < 0) return null;
    if (end - index - 1 > MAX_ATTRIBUTE_LENGTH) return null;
    return decodeBase64Url(html.slice(index + 1, end));
  }
}
