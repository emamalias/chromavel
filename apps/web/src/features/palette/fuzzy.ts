// The command palette's search (SPEC-EDT-011 FR-46): a command matches its title in the
// first of six classes that holds, and within a class the shorter the stretch of text that
// holds the match, the better. Texts are compared lowercased, decomposed (NFKD) and without
// combining marks, so "Ä" matches "a"; runs of white space in the query count as one.

/** A match: its class, 1 (best) to 6, and the length of the stretch that holds it. */
export interface Match {
  rank: number;
  span: number;
}

const MARKS = /\p{M}/gu;
const SPACES = /\s+/gu;
const WORD_CHARACTER = /[\p{L}\p{N}]/u;

/** The text as the search compares it. */
export function normalize(text: string): string {
  return text.normalize("NFKD").replace(MARKS, "").toLowerCase().replace(SPACES, " ").trim();
}

/** The indices where a word of `text` begins. */
function wordStarts(text: string): number[] {
  const starts: number[] = [];
  for (let index = 0; index < text.length; index += 1) {
    const here = WORD_CHARACTER.test(text.charAt(index));
    const before = index > 0 && WORD_CHARACTER.test(text.charAt(index - 1));
    if (here && !before) starts.push(index);
  }
  return starts;
}

/** The shortest stretch of `text` holding the characters of `query` in order, or null. */
function subsequence(query: string, text: string): number | null {
  let best: number | null = null;
  for (let start = text.indexOf(query.charAt(0)); start !== -1;) {
    let at = start;
    let found = true;
    for (let index = 1; index < query.length; index += 1) {
      at = text.indexOf(query.charAt(index), at + 1);
      if (at === -1) {
        found = false;
        break;
      }
    }
    if (!found) break;
    const span = at - start + 1;
    if (best === null || span < best) best = span;
    start = text.indexOf(query.charAt(0), start + 1);
  }
  return best;
}

/** Class 4: the query's characters are the first letters of consecutive words. */
function initials(query: string, text: string): number | null {
  const starts = wordStarts(text);
  for (let first = 0; first + query.length <= starts.length; first += 1) {
    let holds = true;
    for (let index = 0; index < query.length; index += 1) {
      if (text.charAt(starts[first + index] ?? -1) !== query.charAt(index)) {
        holds = false;
        break;
      }
    }
    if (holds) {
      const start = starts[first] ?? 0;
      const end = starts[first + query.length - 1] ?? start;
      return end - start + 1;
    }
  }
  return null;
}

/** FR-46 on texts already normalized; `query` is not empty. */
export function matchNormalized(query: string, title: string, group: string): Match | null {
  if (title.startsWith(query)) return { rank: 1, span: query.length };
  if (wordStarts(title).some((start) => title.startsWith(query, start))) {
    return { rank: 2, span: query.length };
  }
  if (title.includes(query)) return { rank: 3, span: query.length };
  const letters = query.replaceAll(" ", "");
  if (letters.length === 0) return null;
  const acronym = initials(letters, title);
  if (acronym !== null) return { rank: 4, span: acronym };
  const inTitle = subsequence(letters, title);
  if (inTitle !== null) return { rank: 5, span: inTitle };
  const inGroup = subsequence(letters, `${group} ${title}`);
  if (inGroup !== null) return { rank: 6, span: inGroup };
  return null;
}

/** FR-46: the class (1 – 6) and the stretch of the match, or null; an empty query matches
 * everything in class 0. */
export function match(query: string, title: string, group: string): Match | null {
  const normalized = normalize(query);
  if (normalized.length === 0) return { rank: 0, span: 0 };
  return matchNormalized(normalized, normalize(title), normalize(group));
}

/** An entry's title and group, already normalized. */
export interface Searchable {
  title: string;
  group: string;
}

/**
 * The entries that match `query`, best first; `entries` are in the order of FR-45, which
 * breaks ties and is the whole order for an empty query.
 */
export function search<T>(
  entries: readonly T[],
  query: string,
  text: (entry: T) => Searchable,
): T[] {
  const normalized = normalize(query);
  if (normalized.length === 0) return [...entries];
  const found: { entry: T; match: Match; index: number }[] = [];
  entries.forEach((entry, index) => {
    const { title, group } = text(entry);
    const result = matchNormalized(normalized, title, group);
    if (result !== null) found.push({ entry, match: result, index });
  });
  found.sort(
    (a, b) => a.match.rank - b.match.rank || a.match.span - b.match.span || a.index - b.index,
  );
  return found.map(({ entry }) => entry);
}
