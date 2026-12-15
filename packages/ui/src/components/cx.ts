/** Joins class names, skipping missing ones (CSS-module lookups are `string | undefined`). */
export function cx(...names: (string | undefined | false)[]): string {
  return names.filter(Boolean).join(" ");
}
