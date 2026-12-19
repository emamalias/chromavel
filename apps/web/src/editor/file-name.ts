// The suggested name of a project file (SPEC-EDT-009 FR-49): the design's name with the
// characters file systems refuse replaced by `-`, at most 100 characters, "Untitled
// design" when nothing is left, and the extension `.chromavel`; and of an export
// (SPEC-EXP-001 FR-11), which adds the scale.

/** The longest name before the extension. */
export const FILE_NAME_LIMIT = 100;

// `/ \ : * ? " < > |` and the C0 and C1 control characters.
// eslint-disable-next-line no-control-regex
const REFUSED = /[/\\:*?"<>|\u0000-\u001f\u007f-\u009f]/g;

/** The design's name as a file name without extension: the rule of FR-49 before the dot. */
export function baseFileName(name: string, fallback: string): string {
  const graphemes = Array.from(
    new Intl.Segmenter().segment(name.replace(REFUSED, "-").trim()),
    ({ segment }) => segment,
  );
  const cleaned = graphemes.slice(0, FILE_NAME_LIMIT).join("").trim();
  return cleaned === "" ? fallback : cleaned;
}

export function projectFileName(name: string, fallback: string): string {
  return `${baseFileName(name, fallback)}.chromavel`;
}

/**
 * The suggested name of an export (SPEC-EXP-001 FR-11): the same rule, then `@{scale}x`
 * when the scale is not 1, in its shortest decimal form, and the exporter's extension.
 * The suffix and the extension come after the 100-character cut.
 */
export function exportFileName(
  name: string,
  scale: number,
  extension: string,
  fallback: string,
): string {
  const suffix = scale === 1 ? "" : `@${String(scale)}x`;
  return `${baseFileName(name, fallback)}${suffix}.${extension}`;
}
