//! Text boundaries for editing (SPEC-TYP-002 FR-13, FR-14, FR-16, TR-3):
//! grapheme clusters, Unicode words (UAX #29) and paragraphs, as UTF-8 byte
//! offsets into the content.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// `offset` clamped to the content and moved back to the start of the
/// grapheme cluster it falls in (TR-3).
#[must_use]
pub fn snap(content: &str, offset: usize) -> usize {
    if offset >= content.len() {
        return content.len();
    }
    content
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .take_while(|&start| start <= offset)
        .last()
        .unwrap_or(0)
}

/// The grapheme boundary before `offset`; 0 at the start.
#[must_use]
pub fn prev_grapheme(content: &str, offset: usize) -> usize {
    content
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .take_while(|&start| start < offset)
        .last()
        .unwrap_or(0)
}

/// The grapheme boundary after `offset`; the content's length at the end.
#[must_use]
pub fn next_grapheme(content: &str, offset: usize) -> usize {
    content
        .grapheme_indices(true)
        .map(|(start, grapheme)| start + grapheme.len())
        .find(|&end| end > offset)
        .unwrap_or(content.len())
}

/// Whether a word-boundary segment is a word rather than whitespace or
/// punctuation.
fn is_word(segment: &str) -> bool {
    segment.chars().any(char::is_alphanumeric)
}

/// The start of the word before `offset`, skipping whitespace and
/// punctuation (FR-16); 0 when there is none.
#[must_use]
pub fn prev_word_start(content: &str, offset: usize) -> usize {
    content
        .split_word_bound_indices()
        .rfind(|&(start, segment)| start < offset && is_word(segment))
        .map_or(0, |(start, _)| start)
}

/// The end of the word after `offset`, skipping whitespace and punctuation
/// (FR-16); the content's length when there is none.
#[must_use]
pub fn next_word_end(content: &str, offset: usize) -> usize {
    content
        .split_word_bound_indices()
        .map(|(start, segment)| (start + segment.len(), segment))
        .find(|&(end, segment)| end > offset && is_word(segment))
        .map_or(content.len(), |(end, _)| end)
}

/// The word, or run of whitespace or punctuation, holding `offset` (FR-14):
/// the segment starting there, or ending there at the end of the content.
#[must_use]
pub fn word_at(content: &str, offset: usize) -> Range<usize> {
    let mut last = 0..0;
    for (start, segment) in content.split_word_bound_indices() {
        let range = start..start + segment.len();
        if range.contains(&offset) {
            return range;
        }
        last = range;
    }
    last
}

/// The paragraph holding `offset`: the text between line breaks, without
/// them (FR-14).
#[must_use]
pub fn paragraph_at(content: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(content.len());
    let start = content
        .get(..offset)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |index| index + 1);
    let end = content
        .get(offset..)
        .and_then(|after| after.find('\n'))
        .map_or(content.len(), |index| offset + index);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphemes_keep_clusters_whole() {
        // T-2: a family emoji (ZWJ sequence), a flag, and e with a combining acute.
        let text = "a👨‍👩‍👧🇫🇷e\u{301}b";
        let family = 1;
        let flag = family + "👨‍👩‍👧".len();
        let e = flag + "🇫🇷".len();
        let b = e + "e\u{301}".len();
        assert_eq!(next_grapheme(text, 0), family);
        assert_eq!(next_grapheme(text, family), flag);
        assert_eq!(next_grapheme(text, flag), e);
        assert_eq!(next_grapheme(text, e), b);
        assert_eq!(next_grapheme(text, text.len()), text.len());
        assert_eq!(prev_grapheme(text, b), e);
        assert_eq!(prev_grapheme(text, e), flag);
        assert_eq!(prev_grapheme(text, flag), family);
        assert_eq!(prev_grapheme(text, 0), 0);
        // TR-3: inside a cluster snaps to its start.
        assert_eq!(snap(text, family + 3), family);
        assert_eq!(snap(text, e + 1), e);
        assert_eq!(snap(text, 999), text.len());
    }

    #[test]
    fn words_skip_spaces_and_punctuation() {
        // FR-16.
        let text = "Hello, brave  world!";
        assert_eq!(next_word_end(text, 0), 5);
        assert_eq!(next_word_end(text, 5), 12);
        assert_eq!(next_word_end(text, 12), 19);
        assert_eq!(next_word_end(text, 19), text.len());
        assert_eq!(prev_word_start(text, text.len()), 14);
        assert_eq!(prev_word_start(text, 14), 7);
        assert_eq!(prev_word_start(text, 9), 7);
        assert_eq!(prev_word_start(text, 7), 0);
        assert_eq!(prev_word_start(text, 0), 0);
        assert_eq!(word_at(text, 8), 7..12);
        assert_eq!(word_at(text, 12), 12..14);
        assert_eq!(word_at(text, text.len()), 19..20);
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn paragraphs_end_at_line_breaks() {
        let text = "one\ntwo three\n\nfour";
        assert_eq!(paragraph_at(text, 0), 0..3);
        assert_eq!(paragraph_at(text, 3), 0..3);
        assert_eq!(paragraph_at(text, 6), 4..13);
        assert_eq!(paragraph_at(text, 14), 14..14);
        assert_eq!(paragraph_at(text, text.len()), 15..19);
    }
}
