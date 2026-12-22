//! A text in parts, each with its language: the pieces huh? reads one by one, and the best sequence of languages
//! over them when changing language between neighbours has a cost.
//!
//! A piece is a sentence or a line, or a fenced code block as a whole. Each piece's evidence is the model's
//! log-probability for each language; a switch between neighbours costs [`SWITCH_COST`]. The best sequence over
//! the whole text (Viterbi) keeps a text in its language unless a piece's evidence beats the cost, and a run of
//! pieces with weak evidence each moves together, since the run's evidence adds up while it pays the cost once.

use std::ops::Range;

use crate::code::{self, DataKind, LineKind};
use crate::{Answer, ScriptCount};

/// One part of a text, as [`crate::Model::spans`] returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    /// The part's bytes in the text given: from its first piece's start to its last piece's end, so the
    /// whitespace between two spans belongs to neither.
    pub range: Range<usize>,
    /// What the part is: prose in a language, prose huh? cannot tell, code or data.
    pub kind: SpanKind,
    /// The chance the span's language is right for its text as a whole, as [`crate::Answer::sure`] is for a
    /// text, and in hundredths as it is ([`crate::sure::hundredths`]). For an undetermined span, the chance its
    /// best guess (the first of `rivals`) would have been right, and 0 when there was no guess.
    pub sure: f32,
    /// As [`crate::Answer::rivals`]: the other languages that came close, or for an undetermined span the best
    /// guesses.
    pub rivals: Vec<&'static str>,
    /// For a code or data span, the human language of what it says: its comments and strings, and its names
    /// ([`crate::Model::code_text`]); `None` for prose and when that reading is off.
    pub code_text: Option<CodeText>,
}

/// What a code or data span says in a human language.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CodeText {
    /// The language of its comments and string literals, as [`crate::Model::identify`] answers; `None` when they
    /// hold no letter. Under [`COMMENT_CHARS`] characters huh? names no language unless the writing system
    /// decides (kana, Hangul, Han): the answer is [`crate::UNDETERMINED`] with the guess first among `rivals`,
    /// and its `sure` is the guess's, as for an undetermined span.
    pub comments: Option<Answer>,
    /// The language of the names its authors chose (`calculer_moyenne`), split into words: read per span only,
    /// with [`NAME_WORDS`] words or more, and provisional even then, since names are
    /// short and often English technical words in code commented in another language. `None` below that.
    pub names: Option<Answer>,
    /// The letters of its comments, strings and names per writing system: exact on any length, so Cyrillic
    /// comments in a reply asked in English are a fact.
    pub scripts: Vec<ScriptCount>,
}

/// The fewest characters of comments and strings whose language huh? names: on the test half of a labelled set of
/// chat messages with code they were
/// named right 74.3% of the time at 21-40 characters and 77.7% at 41-80 (93.6% among the six languages of the
/// set), 44.0% under 21.
pub const COMMENT_CHARS: usize = 40;

/// The fewest name words whose language huh? names: on the test half of that labelled set a block's names were
/// named right 51.3% of the time with 6-10 words and 85.7% with 11 or more.
pub const NAME_WORDS: usize = 11;

impl Span {
    /// The span's language as an ISO 639-3 code, or [`crate::UNDETERMINED`] for a span of no language: one
    /// huh? cannot tell, code and data.
    #[must_use]
    pub fn lang(&self) -> &'static str {
        match self.kind {
            SpanKind::Language(code) => code,
            _ => crate::UNDETERMINED,
        }
    }
}

/// What a [`Span`] is. More kinds may be added, so a `match` on it needs a `_` arm; [`Span::lang`] answers a
/// code for every kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpanKind {
    /// Text in this language (ISO 639-3).
    Language(&'static str),
    /// huh? cannot tell, as [`crate::Model::identify`] cannot: no letter (digits, emoji, punctuation), too little
    /// text, or a best guess under [`crate::UNSURE_BELOW`]. Its guesses are the span's rivals.
    Undetermined,
    /// Source code on lines of its own: a fenced block, or lines the line rule found
    /// ([`crate::Model::code_lines`]), with its programming language when huh? names it
    /// ([`crate::Model::code_language`]: a fence's tag, a shebang, or a block of 6 lines or more), as a lower-case
    /// name (`python`, `rust`, `shell`). Code inside a sentence stays in the sentence's span.
    Code(Option<&'static str>),
    /// Data on lines of its own: JSON, YAML, logs, a stack trace, paths, command lines.
    Data(DataKind),
}

/// What a switch of language between two neighbouring pieces costs, in natural-log units of the model's
/// probability: a piece must give the new language this much more log-probability than the current one, summed
/// over the run of pieces that switches. Tuned on a tuning set of texts that mix languages.
pub const SWITCH_COST: f32 = 2.0;

/// A probability a language gets on a piece when the model did not rank it: fastText's floor.
const FLOOR: f32 = 1e-5;

/// What a piece of a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// A sentence or a line of prose.
    Prose,
    /// Source code: a fenced block, or lines the line rule found.
    Code,
    /// Data the line rule found.
    Data(DataKind),
}

/// One piece of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    pub range: Range<usize>,
    /// Code and data give no evidence for any language.
    pub part: Part,
}

/// The pieces of `text`: each fenced code block whole, each run of code or data lines the line rule finds (with
/// `rule`) whole, and the rest cut into lines and the lines after each sentence end (`.`, `!`, `?`, `…` before a
/// space, and `。`, `！`, `？` anywhere), trimmed of whitespace. Empty pieces are left out.
pub(crate) fn pieces(text: &str, rule: bool) -> Vec<Piece> {
    let lines = code::lines(text, rule);
    let mut out = Vec::new();
    let blank = |i: usize| text[lines[i].range.clone()].trim().is_empty();
    let mut i = 0;
    while i < lines.len() {
        let start = lines[i].range.start;
        match lines[i].kind {
            LineKind::Prose => {
                sentences(&mut out, text, lines[i].range.clone());
                i += 1;
            }
            LineKind::Fenced => {
                let line = &text[lines[i].range.clone()];
                let marker = code::fence_marker(line).unwrap_or("```");
                // A fence opened and closed on one line is code on that line only; a fence never closed runs to
                // the end, as markdown renders it. The block is its fenced lines up to the closer: the same marker,
                // or without the line rule any marker.
                let mut end = i + 1;
                if !line.trim_start()[3..].contains(marker) {
                    while end < lines.len() && lines[end].kind == LineKind::Fenced {
                        end += 1;
                        let closer = code::fence_marker(&text[lines[end - 1].range.clone()]);
                        if closer == Some(marker) || !rule && closer.is_some() {
                            break;
                        }
                    }
                }
                push(&mut out, text, start..lines[end - 1].range.end, Part::Code);
                i = end;
            }
            kind @ (LineKind::Code | LineKind::Data(_)) => {
                // The run goes on over blank lines while code of the same kind follows them.
                let mut end = i;
                let mut j = i + 1;
                while j < lines.len() {
                    if lines[j].kind == kind {
                        end = j;
                    } else if !(lines[j].kind == LineKind::Prose && blank(j)) {
                        break;
                    }
                    j += 1;
                }
                let part = match kind {
                    LineKind::Data(data) => Part::Data(data),
                    _ => Part::Code,
                };
                push(&mut out, text, start..lines[end].range.end, part);
                i = end + 1;
            }
        }
    }
    out
}

/// Characters that end a sentence when whitespace or the end of the line follows them.
const SENTENCE_END: [char; 4] = ['.', '!', '?', '…'];
/// Full-width marks that end a sentence on their own: Chinese and Japanese put no space after them.
const FULL_WIDTH_END: [char; 4] = ['。', '！', '？', '｡'];
/// Closing quotes and brackets that stay with the sentence they close.
const CLOSERS: [char; 17] = [
    '"', '\'', '”', '’', '»', ')', ']', '」', '』', '）', '】', '〕', '》', '〉', '＂', '］', '｣',
];

/// The sentences of one line of `text`. A sentence ends at one of [`SENTENCE_END`] followed by whitespace, or
/// at one of [`FULL_WIDTH_END`]; closing quotes and further marks after it ("Really?!", 「はい。」) belong to it.
fn sentences(out: &mut Vec<Piece>, text: &str, line: Range<usize>) {
    let is_end = |c: char| SENTENCE_END.contains(&c) || FULL_WIDTH_END.contains(&c);
    let mut start = line.start;
    let mut chars = text[line.clone()].char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if !is_end(c) {
            continue;
        }
        let mut cut = line.start + i + c.len_utf8();
        let mut full_width = FULL_WIDTH_END.contains(&c);
        let mut closed = false;
        while let Some(&(j, n)) = chars.peek() {
            if !CLOSERS.contains(&n) && !is_end(n) {
                break;
            }
            full_width |= FULL_WIDTH_END.contains(&n);
            closed = CLOSERS.contains(&n);
            cut = line.start + j + n.len_utf8();
            chars.next();
        }
        // A full-width mark ends the sentence with no space after it, unless a closing quote follows it inside a
        // sentence that goes on (「はい。」と彼は言った。).
        if (full_width && !closed) || chars.peek().is_none_or(|&(_, n)| n.is_whitespace()) {
            push(out, text, start..cut, Part::Prose);
            start = cut;
        }
    }
    push(out, text, start..line.end, Part::Prose);
}

/// `range` of `text` trimmed of whitespace, unless nothing is left.
fn push(out: &mut Vec<Piece>, text: &str, range: Range<usize>, part: Part) {
    let piece = &text[range.clone()];
    let lead = piece.len() - piece.trim_start().len();
    let trail = piece.len() - piece.trim_end().len();
    if lead < piece.len() {
        out.push(Piece {
            range: range.start + lead..range.end - trail,
            part,
        });
    }
}

/// The best language per piece: `evidence[i]` is piece i's ranking (empty for a piece with no evidence), each
/// language's probability; `expected` is the language the text starts in at no cost. Returns one index into
/// `states` per piece, or `None` when no piece has evidence.
pub(crate) fn decode(
    evidence: &[Vec<(&'static str, f32)>],
    expected: Option<&'static str>,
    cost: f32,
) -> Option<Vec<&'static str>> {
    let mut states: Vec<&'static str> = Vec::new();
    for code in expected
        .into_iter()
        .chain(evidence.iter().flatten().map(|&(code, _)| code))
    {
        if !states.contains(&code) {
            states.push(code);
        }
    }
    if evidence.iter().all(Vec::is_empty) || states.is_empty() {
        return None;
    }
    let n = states.len();
    let cost = f64::from(cost);
    let floor = f64::from(FLOOR).ln();
    // Best total so far ending in each state; starting anywhere but the expected language costs a switch.
    let mut best: Vec<f64> = states
        .iter()
        .map(|&s| {
            if expected.is_none() || expected == Some(s) {
                0.0
            } else {
                -cost
            }
        })
        .collect();
    // Per piece and state: whether its best path came from the best state of the piece before, not its own.
    let mut switched = vec![false; evidence.len() * n];
    let mut leader = vec![0usize; evidence.len()];
    for (i, ranking) in evidence.iter().enumerate() {
        let (top, top_score) = argmax(&best);
        leader[i] = top;
        for (s, total) in best.iter_mut().enumerate() {
            // A switch must beat staying, so a text keeps its language unless the evidence beats the cost. Two
            // paths with one switch each tie; the later switch wins, so a piece with no evidence (an emoji, a
            // code block) stays with the language before it.
            let switch = top_score - cost;
            if i > 0 && (switch > *total || top != s && switch >= *total) {
                *total = switch;
                switched[i * n + s] = true;
            }
            if !ranking.is_empty() {
                let p = ranking
                    .iter()
                    .find(|&&(c, _)| c == states[s])
                    .map_or(floor, |&(_, p)| f64::from(p.max(FLOOR)).ln());
                *total += p;
            }
        }
    }
    let mut state = argmax(&best).0;
    let mut path = vec![states[0]; evidence.len()];
    for i in (0..evidence.len()).rev() {
        path[i] = states[state];
        if switched[i * n + state] {
            state = leader[i];
        }
    }
    Some(path)
}

/// The index of the largest value, the first among equals.
fn argmax(values: &[f64]) -> (usize, f64) {
    values.iter().copied().enumerate().fold(
        (0, f64::NEG_INFINITY),
        |best, (i, v)| if v > best.1 { (i, v) } else { best },
    )
}

#[cfg(test)]
mod tests {
    use super::{Part, Piece, decode, pieces};

    fn cut(text: &str) -> Vec<(&str, bool)> {
        pieces(text, true)
            .into_iter()
            .map(|Piece { range, part }| (&text[range], part != Part::Prose))
            .collect()
    }

    #[test]
    fn pieces_are_sentences_lines_and_whole_code_blocks() {
        assert_eq!(
            cut("Hello there. How are you?  Fine!\nNext line"),
            [
                ("Hello there.", false),
                ("How are you?", false),
                ("Fine!", false),
                ("Next line", false)
            ]
        );
        assert_eq!(cut("Version 1.2 is out."), [("Version 1.2 is out.", false)]);
        assert_eq!(cut("我很好。你呢？"), [("我很好。", false), ("你呢？", false)]);
        assert_eq!(
            cut("Version 3.5 is out. See huh.dev now"),
            [("Version 3.5 is out.", false), ("See huh.dev now", false)]
        );
        // Closing quotes and repeated marks stay with their sentence.
        assert_eq!(
            cut("She said \"Really?!\" Then left."),
            [("She said \"Really?!\"", false), ("Then left.", false)]
        );
        assert_eq!(
            cut("「はい。」と彼は言った。次です。"),
            [("「はい。」と彼は言った。", false), ("次です。", false)]
        );
        assert_eq!(
            cut("本当ですか？！ はい。"),
            [("本当ですか？！", false), ("はい。", false)]
        );
        assert_eq!(cut("他说：（好。）我们走吧！"), [("他说：（好。）我们走吧！", false)]);
        assert_eq!(
            cut("Run this:\n```sh\nls -la.\necho hi\n```\nDone."),
            [
                ("Run this:", false),
                ("```sh\nls -la.\necho hi\n```", true),
                ("Done.", false)
            ]
        );
        assert_eq!(
            cut("Open:\n```\nnever closed"),
            [("Open:", false), ("```\nnever closed", true)]
        );
        assert_eq!(cut("   \n\n  "), Vec::<(&str, bool)>::new());
        assert_eq!(cut(""), Vec::<(&str, bool)>::new());
    }

    #[test]
    fn pieces_point_into_the_text() {
        let text = "  Erste Zeile.\r\n Second one! ";
        for piece in pieces(text, true) {
            assert!(text.is_char_boundary(piece.range.start) && text.is_char_boundary(piece.range.end));
        }
        assert_eq!(cut(text), [("Erste Zeile.", false), ("Second one!", false)]);
    }

    #[test]
    fn a_switch_needs_evidence_beyond_its_cost() {
        let strong = |code| vec![(code, 0.99_f32), ("xxx", 0.01)];
        let weak = |code| vec![(code, 0.6_f32), ("dan", 0.4)];
        // One weak piece of another language does not switch.
        let path = decode(&[strong("dan"), weak("nob"), strong("dan")], None, 4.0).unwrap();
        assert_eq!(path, ["dan", "dan", "dan"]);
        // A strong piece does.
        let path = decode(&[strong("dan"), strong("eng"), strong("dan")], None, 4.0).unwrap();
        assert_eq!(path, ["dan", "eng", "dan"]);
        // With no cost every piece is on its own.
        let path = decode(&[strong("dan"), weak("nob"), strong("dan")], None, 0.0).unwrap();
        assert_eq!(path, ["dan", "nob", "dan"]);
        // A piece with no evidence takes its neighbours' language.
        let path = decode(&[strong("eng"), vec![], strong("eng")], None, 4.0).unwrap();
        assert_eq!(path, ["eng", "eng", "eng"]);
        // Between two languages, it stays with the one before it.
        let path = decode(&[strong("deu"), vec![], strong("eng")], None, 4.0).unwrap();
        assert_eq!(path, ["deu", "deu", "eng"]);
        assert_eq!(decode(&[vec![], vec![]], None, 4.0), None);
    }

    #[test]
    fn a_run_of_weak_evidence_moves_together() {
        let weak = |code, other| vec![(code, 0.9_f32), (other, 0.1)];
        // Each piece alone (ln 0.9 - ln 0.1 = 2.2) is under the cost, but three together are over it.
        let mut pieces = vec![weak("eng", "deu"); 3];
        pieces.extend(vec![weak("deu", "eng"); 3]);
        let path = decode(&pieces, None, 4.0).unwrap();
        assert_eq!(path, ["eng", "eng", "eng", "deu", "deu", "deu"]);
        let path = decode(&pieces[..4], None, 4.0).unwrap();
        assert_eq!(path, ["eng"; 4]);
    }

    #[test]
    fn the_expected_language_holds_until_the_evidence_beats_the_cost() {
        let weak = vec![("deu", 0.9_f32), ("eng", 0.1)];
        assert_eq!(decode(std::slice::from_ref(&weak), Some("eng"), 4.0).unwrap(), ["eng"]);
        assert_eq!(decode(std::slice::from_ref(&weak), None, 4.0).unwrap(), ["deu"]);
        let strong = vec![("deu", 0.999_f32), ("eng", 0.000_1)];
        assert_eq!(decode(&[strong], Some("eng"), 4.0).unwrap(), ["deu"]);
    }
}
