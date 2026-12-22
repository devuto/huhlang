//! How sure huh? is of an answer: the chance it is right, calibrated on the tuning sets so that an answer given
//! with 0.9 is right about nine times in ten there.
//!
//! The model's own probability is not that chance. On the tuning sets its answers at 0.8 to 0.9 were right 67
//! times in 100, and a short text's answer is wrong more often than a long one's at the same probability. The
//! score is a logistic regression on what the model says and how much text it read ([`features`]): the
//! answer's probability, the runner-up's, and the letters of the prose, with Han, kana and Hangul characters
//! counted again on their own, since the model reads them differently from letters (one of them counts for
//! less than a letter). It is fitted on the tuning sets and the first words of their texts, and a check
//! fails when [`WEIGHTS`] differ from the fitted ones.

/// An answer of [`crate::Model::identify`]: the language, how sure huh? is of it, and the languages that came
/// close.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The language as an ISO 639-3 code, or [`crate::UNDETERMINED`] when huh? cannot tell: no letter, too
    /// little text ([`MIN_LETTERS`]), or a best guess that is more likely wrong than right ([`UNSURE_BELOW`]).
    pub lang: &'static str,
    /// The chance that `lang` is right, from 0 to 0.99 in steps of 0.01 ([`hundredths`]): the number every
    /// package of huh? gives, so `{:.2}` prints what the command prints (`{}` prints it too, without trailing
    /// zeros: 0.3 for 0.30). For [`crate::UNDETERMINED`],
    /// the chance its best guess (the first of `rivals`) would have been right, and 0 when there was no guess at
    /// all.
    pub sure: f32,
    /// The other languages the model gave at least [`RIVAL_FLOOR`], most probable first, at most
    /// [`MAX_RIVALS`]: the close calls. For [`crate::UNDETERMINED`], the best guesses.
    pub rivals: Vec<&'static str>,
}

impl Answer {
    /// The answer when there is nothing to guess from.
    pub(crate) const NONE: Answer = Answer {
        lang: crate::UNDETERMINED,
        sure: 0.0,
        rivals: Vec::new(),
    };

    /// Whether huh? named a language.
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.lang != crate::UNDETERMINED
    }
}

/// Below this score huh? answers [`crate::UNDETERMINED`]: its best guess is more likely wrong than right.
pub const UNSURE_BELOW: f32 = 0.5;

/// A text with fewer letters than this, none of them Han, kana or Hangul, is too little text: huh? answers
/// [`crate::UNDETERMINED`] whatever the score. On the tuning sets' texts of one or two letters, half of the
/// model's answers were wrong, and they are too few for the score to have learnt them.
pub const MIN_LETTERS: usize = 3;

/// A language is a rival when the model gives it at least this probability. On the tuning sets and their first
/// words a right answer had 0.19 rivals on average, and a wrong one had the right language among its rivals one
/// time in four.
pub const RIVAL_FLOOR: f32 = 0.1;

/// At most this many rivals are named.
pub const MAX_RIVALS: usize = 3;

/// The score's weights, one per [`features`] value. Fitted on the three tuning sets and the
/// first words of their texts, each of the four weighing the same, texts in languages the model knows only.
pub const WEIGHTS: [f32; 6] = [
    -1.529_022_9,
    0.616_171_6,
    0.233_035_45,
    0.531_332_85,
    0.082_098_44,
    -0.317_414_97,
];

/// A probability as log-odds, within 1e-4 of 0 and 1: fastText's floor can put a probability a little above 1,
/// and beyond 0.9999 the model's confidence says nothing more on the tuning sets.
fn log_odds(p: f32) -> f32 {
    let p = p.clamp(1e-4, 1.0 - 1e-4);
    (p / (1.0 - p)).ln()
}

/// The letters of a text that is already prose, and how many of them are Han, kana, Bopomofo or Hangul
/// (half-width kana are not counted as dense).
#[must_use]
pub fn letters(prose: &str) -> (usize, usize) {
    // Counted on the bytes, without decoding characters, which took a sixth of an answer's time on FLORES: an
    // ASCII letter, or the first byte of a character outside ASCII that is not in a block of punctuation or
    // symbols. A character's first two bytes name its block of 64 code points, enough to tell the blocks apart.
    // shortcut: a few symbols outside those blocks (×, ÷, fullwidth punctuation) and combining marks count as
    // letters; the score is fitted on this count, so it only has to be the same everywhere.
    let bytes = prose.as_bytes();
    let (mut all, mut dense) = (0, 0);
    for (i, &b) in bytes.iter().enumerate() {
        if b < 0x80 {
            all += usize::from(b.is_ascii_alphabetic());
            continue;
        }
        if b < 0xC0 {
            continue;
        }
        let next = bytes.get(i + 1).copied().unwrap_or(0);
        let block = match b {
            0xE0..=0xEF => (u32::from(b & 0x0F) << 12) | (u32::from(next & 0x3F) << 6),
            0xF0..=0xF7 => (u32::from(b & 0x07) << 18) | (u32::from(next & 0x3F) << 12),
            _ => u32::from(b & 0x1F) << 6,
        };
        // Latin-1 punctuation, general punctuation and symbols, CJK punctuation, variation selectors and
        // vertical forms (U+FE00-FE3F, which follow most emoji), and the emoji planes.
        if matches!(
            block,
            0x80..=0xBF | 0x2000..=0x2BFF | 0x3000..=0x303F | 0xFE00..=0xFE3F | 0x1_F000..=0x1_FFFF
        ) {
            continue;
        }
        all += 1;
        dense += usize::from(matches!(
            block,
            // Hangul Jamo; kana, Bopomofo and the Hangul and kana extensions (U+3040-31FF, whole blocks);
            // Han; Hangul syllables; Han compatibility; the Han planes.
            0x1100..=0x11FF
                | 0x3040..=0x31FF
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xAC00..=0xD7BF
                | 0xF900..=0xFAFF
                | 0x2_0000..=0x3_FFFF
        ));
    }
    (all, dense)
}

/// What the score reads: 1, the answer's and the runner-up's probability as log-odds, the log of one more than
/// the letters, the answer's log-odds times that, and the log of one more than the Han, kana and Hangul letters.
#[must_use]
pub fn features(answer: f32, runner_up: f32, letters: usize, dense: usize) -> [f32; 6] {
    // shortcut: counts are capped at 65,535 so they convert to f32 exactly; a text of more letters reads as that
    // many, which changes its length term by less than its next letter would.
    let log_count = |n: usize| (f32::from(u16::try_from(n).unwrap_or(u16::MAX)) + 1.0).ln();
    let length = log_count(letters);
    [
        1.0,
        log_odds(answer),
        log_odds(runner_up),
        length,
        log_odds(answer) * length,
        log_count(dense),
    ]
}

/// The chance an answer is right, from the model's probability for it, its runner-up's (0 when there is none)
/// and the letters of the prose it was read from ([`letters`]).
#[must_use]
pub fn score(answer: f32, runner_up: f32, letters: usize, dense: usize) -> f32 {
    let z: f32 = features(answer, runner_up, letters, dense)
        .iter()
        .zip(WEIGHTS)
        .map(|(x, w)| x * w)
        .sum();
    // In f32 the curve reaches 1 on long text; the tuning sets hold too few wrong answers that sure to tell 0.999
    // from 1, so the score never claims more (or less, at the other end).
    (1.0 / (1.0 + (-z).exp())).clamp(MIN_SCORE, MAX_SCORE)
}

/// The score's least and most: it never says huh? is certain either way.
const MIN_SCORE: f32 = 0.001;
const MAX_SCORE: f32 = 0.999;

/// A [`score`] as huh? gives it, in [`Answer::sure`] and [`crate::Span::sure`] and so in every package: two
/// decimals, rounded down, so a score under 1 never reads as certain (0.999 is 0.99, where rounding to the
/// nearest would print 1.00). It gives the `f32` nearest that hundredth, which `{}` and `{:.2}` print as the
/// hundredth itself. Round a score once: the `f32` nearest a hundredth can lie just under it (0.53's does), so
/// rounding a given score again can take a hundredth off.
#[must_use]
pub fn hundredths(score: f32) -> f32 {
    // In f32: the same arithmetic in f64 floors some scores to the hundredth below (the f32 nearest 0.01 gives 0.00).
    (score * 100.0).floor() / 100.0
}

#[cfg(test)]
mod tests {
    use super::{hundredths, letters, score};

    #[test]
    fn the_score_rises_with_the_probability_and_the_length() {
        assert!(score(0.99, 0.005, 30, 0) > score(0.8, 0.005, 30, 0));
        assert!(score(0.99, 0.005, 60, 0) > score(0.99, 0.005, 6, 0));
        // Longer Han text says more, too, by its letters: on its own a Han character's weight is a little under 0
        // (the model reads short Latin text better), so this checks length, not script.
        assert!(score(1.0, 0.0, 8, 8) > score(1.0, 0.0, 2, 2));
        assert!((0.0..1.0).contains(&score(1.000_01, 0.0, 0, 0)));
        // Never certain: not on a very long text the model is sure of, nor against it.
        assert_eq!(score(1.0, 0.0, 100_000, 0), 0.999);
        assert_eq!(score(0.0, 1.0, 100_000, 0), 0.001);
    }

    #[test]
    fn a_score_is_given_in_hundredths_rounded_down() {
        assert_eq!(hundredths(0.927_319_05), 0.92);
        assert_eq!(hundredths(0.289_9), 0.28);
        assert_eq!(hundredths(0.999), 0.99);
        assert_eq!(hundredths(0.0), 0.0);
        // Every hundredth it gives prints as that hundredth, with `{}` and with two decimals.
        for k in 0_u8..=100 {
            let given = f32::from(k) / 100.0;
            assert_eq!(format!("{given:.2}"), format!("{}.{:02}", k / 100, k % 100));
            assert_eq!(given.to_string(), (f64::from(k) / 100.0).to_string());
        }
        // Not twice: the f32 nearest 0.53 is a little under it, so a second rounding would give 0.52.
        assert_eq!(hundredths(hundredths(0.535)), 0.52);
    }

    #[test]
    fn letters_count_dense_scripts_apart() {
        assert_eq!(letters("Hi, 東京 とうきょう 서울 123"), (11, 9));
        assert_eq!(letters(""), (0, 0));
        // Emoji, dashes, curly quotes, a no-break space and guillemets are not letters.
        assert_eq!(letters("ok 👍 — “yes” «non»\u{a0}."), (8, 0));
        // The variation selector after an emoji is no letter.
        assert_eq!(letters("ok ❤\u{fe0f} ✔\u{fe0f}"), (2, 0));
        assert_eq!(letters("ㄱㄴ ㆍ"), (3, 3));
        assert_eq!(letters("Привет, мир! Ελλάδα"), (15, 0));
        assert_eq!(letters("𠀋𠀋 ﾃｽﾄ"), (5, 2));
    }
}
