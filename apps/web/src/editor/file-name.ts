// The suggested name of a project file (SPEC-EDT-009 FR-49): the design's name with the
// characters file systems refuse replaced by `-`, at most 100 characters, "Untitled
// design" when nothing is left, and the extension `.chromavel`.

/** The longest name before the extension. */
export const FILE_NAME_LIMIT = 100;

// `/ \ : * ? " < > |` and the C0 and C1 control characters.
// eslint-disable-next-line no-control-regex
const REFUSED = /[/\\:*?"<>|\u0000-\u001f\u007f-\u009f]/g;

export function projectFileName(name: string, fallback: string): string {
  const graphemes = Array.from(
    new Intl.Segmenter().segment(name.replace(REFUSED, "-").trim()),
    ({ segment }) => segment,
  );
  const cleaned = graphemes.slice(0, FILE_NAME_LIMIT).join("").trim();
  return `${cleaned === "" ? fallback : cleaned}.chromavel`;
}
