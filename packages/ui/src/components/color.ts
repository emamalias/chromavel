// Hex codes for color fields (SPEC-EDT-006 FR-23, FR-25): colors are sRGB with straight
// alpha, components in 0..=1, as the document stores them; a hex code is their 8-bit rounding.
// This is input handling, not property logic (TR-6).

/** An sRGB color with straight alpha, each component in 0..=1. */
export type Rgba = readonly [number, number, number, number];

const byte = (component: number) => Math.round(Math.min(1, Math.max(0, component)) * 255);

/** `#RRGGBB`, or `#RRGGBBAA` when the color is not opaque at 8 bits. */
export function formatHex(color: Rgba): string {
  const bytes = color.map(byte);
  const digits = (bytes[3] === 255 ? bytes.slice(0, 3) : bytes)
    .map((value) => value.toString(16).padStart(2, "0"))
    .join("");
  return `#${digits.toUpperCase()}`;
}

/**
 * The color of a hex code of 3, 4, 6 or 8 digits, with or without `#`, or `null` when `text`
 * is not one.
 */
export function parseHex(text: string): Rgba | null {
  let digits = text.trim().replace(/^#/, "");
  if (!/^[0-9a-f]+$/i.test(digits) || ![3, 4, 6, 8].includes(digits.length)) {
    return null;
  }
  if (digits.length <= 4) {
    digits = digits.replace(/./g, (digit) => digit + digit);
  }
  const bytes = (digits.match(/../g) ?? []).map((pair) => parseInt(pair, 16));
  const [r = 0, g = 0, b = 0, a = 255] = bytes;
  return [r / 255, g / 255, b / 255, a / 255];
}

/** Whether two colors have the same 8-bit components. */
export function sameColor(a: Rgba, b: Rgba): boolean {
  return a.every((component, index) => byte(component) === byte(b[index] ?? 0));
}
