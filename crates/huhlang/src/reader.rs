//! How huh? reads a message with a model: only its prose ([`crate::prose`]), and by writing system before the
//! model. A text whose letters are all Han characters can only be one of the languages written in Han, kana means
//! Japanese and Hangul means Korean. The writing system is a fact of the text, exact on any length, while the
//! model's guess on two or three characters is not: on short Chinese chat messages it answered Portuguese or
//! Turkish when every letter piece of the text had been dropped from the quantized model.

use huhlang_model::{Among, LabelError, Model, Prediction};

/// The languages written in Han characters, by ISO 639-3 code: the Chinese languages, Classical Chinese, and
/// Japanese, which an all-kanji text can be.
pub const HAN_LANGUAGES: [&str; 11] = [
    "cmn", "zho", "yue", "wuu", "lzh", "hak", "nan", "gan", "hsn", "cdo", "jpn",
];
/// The language kana means.
pub const KANA_LANGUAGE: &str = "jpn";
/// The language Hangul means.
pub const HANGUL_LANGUAGE: &str = "kor";

/// What the letters of a text are written in, as far as the decision needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writing {
    /// Some kana: Japanese.
    Kana,
    /// Some Hangul (and no kana): Korean.
    Hangul,
    /// Letters, and every one of them a Han character.
    Han,
    /// Anything else: other letters, a mix, or no letters at all.
    Other,
}

fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9D}')
}

fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}' | '\u{AC00}'..='\u{D7AF}')
}

fn is_han(c: char) -> bool {
    matches!(
        c,
        '\u{3005}' | '\u{3007}' | '\u{3021}'..='\u{3029}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3134F}'
    )
}

/// The writing of `text`, from its letters (digits, punctuation, symbols and spaces do not count).
#[must_use]
pub fn writing(text: &str) -> Writing {
    // The rule decides only text written entirely in East Asian scripts, so the first other letter (in most texts
    // the first letter) ends the scan and the model answers: a Japanese name in an English reply is English.
    let (mut han, mut kana, mut hangul) = (false, false, false);
    for c in text.chars() {
        if c.is_ascii() {
            if c.is_ascii_alphabetic() {
                return Writing::Other;
            }
        } else if is_kana(c) && c.is_alphabetic() {
            // The katakana block also holds punctuation (the middle dot `・`), which Korean and Chinese use too.
            kana = true;
        } else if is_hangul(c) {
            hangul = true;
        } else if is_han(c) {
            han = true;
        } else if c.is_alphabetic() {
            return Writing::Other;
        }
    }
    match (kana, hangul, han) {
        (true, _, _) => Writing::Kana,
        (false, true, _) => Writing::Hangul,
        (false, false, true) => Writing::Han,
        _ => Writing::Other,
    }
}

/// The ISO 639-3 code of a label (`__label__cmn_Hans` and `__label__cmn` are `cmn`).
fn code(label: &str) -> &str {
    let label = label.strip_prefix("__label__").unwrap_or(label);
    label.split('_').next().unwrap_or(label)
}

/// huh?'s answer for a message: the model limited to some labels, reading only the message's prose
/// ([`crate::prose`]: no code, links, addresses or markdown), and deciding by writing system first: Han-only text
/// among the Han-script labels (by the model's scores among them), kana as Japanese and Hangul as Korean with
/// certainty, every other text by the model alone.
///
/// [`crate::Model`] answers through one over huh?'s compiled-in model. A `Reader` takes any model, so a model
/// trained elsewhere is answered exactly as huh? answers with its own.
///
/// ```
/// # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/huhlang.ftz");
/// let model = huhlang_model::Model::from_bytes(&std::fs::read(path)?)?;
/// let reader = huhlang::Reader::new::<&str>(&model, None)?;
/// let best = reader.predict("ありがとう", 3);
/// assert_eq!((model.labels()[best[0].label].as_str(), best[0].probability), ("__label__jpn", 1.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Reader<'m> {
    model: &'m Model,
    /// `None`: every label of the model is allowed, so other text gets the model's full answer.
    all: Option<Among<'m>>,
    han: Option<Among<'m>>,
    /// The label kana and Hangul mean: a fact of the text, answered without the model.
    kana: Option<usize>,
    hangul: Option<usize>,
}

impl<'m> Reader<'m> {
    /// `model` limited to `labels` (`None`: all of them), on the message's prose, with the writing-system rule on
    /// top. The Han, kana and Hangul labels are those of `labels` whose code is in [`HAN_LANGUAGES`],
    /// [`KANA_LANGUAGE`] or [`HANGUL_LANGUAGE`]; a rule whose labels the model lacks is left out, and that text
    /// goes to the model.
    ///
    /// # Errors
    ///
    /// As [`Model::among`], for `Some` list that is empty or names a label the model does not have.
    pub fn new<S: AsRef<str>>(model: &'m Model, labels: Option<&[S]>) -> Result<Self, LabelError> {
        let allowed: Vec<&str> = match labels {
            Some(labels) => labels.iter().map(AsRef::as_ref).collect(),
            None => model.labels().iter().map(String::as_str).collect(),
        };
        let chosen =
            |codes: &[&str]| -> Vec<&str> { allowed.iter().copied().filter(|l| codes.contains(&code(l))).collect() };
        let han = chosen(&HAN_LANGUAGES);
        // fastText orders labels by how often training saw them, so the lowest index is the most seen.
        let first = |codes: &[&str]| {
            chosen(codes)
                .iter()
                .filter_map(|l| model.labels().iter().position(|m| m == l))
                .min()
        };
        Ok(Reader {
            model,
            all: labels.map(|l| model.among(l)).transpose()?,
            han: if han.is_empty() { None } else { Some(model.among(&han)?) },
            kana: first(&[KANA_LANGUAGE]),
            hangul: first(&[HANGUL_LANGUAGE]),
        })
    }

    /// The `k` most probable allowed labels for `text`, most probable first. For text the rule decides, only
    /// labels of that writing are ranked, with probabilities among them; for other text, the model's answer.
    #[must_use]
    pub fn predict(&self, text: &str, k: usize) -> Vec<Prediction> {
        self.predict_prose(&crate::prose(text), k)
    }

    /// [`Reader::predict`] on a text that is already its prose, so a caller that needs the prose too (to count
    /// its letters) strips it once.
    pub(crate) fn predict_prose(&self, text: &str, k: usize) -> Vec<Prediction> {
        if k == 0 {
            return Vec::new();
        }
        let certain = |label| {
            vec![Prediction {
                label,
                probability: 1.0,
            }]
        };
        match (writing(text), &self.han, self.kana, self.hangul) {
            (Writing::Kana, _, Some(label), _) | (Writing::Hangul, _, _, Some(label)) => certain(label),
            (Writing::Han, Some(han), _, _) => {
                let ranked = han.predict(text, k);
                if !ranked.is_empty() {
                    return ranked;
                }
                // Every piece of the text was dropped from the model: the Han language training saw most,
                // with the probability of a guess among them.
                vec![Prediction {
                    label: han.labels()[0],
                    probability: guess(han.labels().len()),
                }]
            }
            _ => match &self.all {
                Some(among) => among.predict(text, k),
                None => self.model.predict(text, k),
            },
        }
    }
}

impl std::fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("limited", &self.all.is_some())
            .field("han", &self.han.as_ref().map(Among::labels))
            .field("kana", &self.kana)
            .field("hangul", &self.hangul)
            .finish_non_exhaustive()
    }
}

/// The probability of a guess among `n` labels, `1 / n` in `f32`. Every count up to 2^16 converts to `f32`
/// exactly, so this is the bits `1.0 / n as f32` gives without a lossy cast.
///
/// shortcut: a model with more than 65,535 Han-script labels gets 1 / 65,535 instead of 1 / n; huh?'s model has a
/// handful. Widen the conversion if a model with that many ever appears.
fn guess(n: usize) -> f32 {
    1.0 / u16::try_from(n).map_or(f32::from(u16::MAX), f32::from)
}

#[cfg(test)]
mod tests {
    use huhlang_model::Prediction;

    use super::{Reader, Writing, code, guess, writing};
    use crate::prose;

    #[test]
    fn writing_counts_letters_only() {
        assert_eq!(writing("谢谢"), Writing::Han);
        assert_eq!(writing("100。是的"), Writing::Han);
        assert_eq!(writing("萬里長城！"), Writing::Han);
        assert_eq!(writing("東京都"), Writing::Han);
        assert_eq!(writing("ありがとう"), Writing::Kana);
        assert_eq!(writing("日本語を話します"), Writing::Kana);
        assert_eq!(writing("안녕하세요"), Writing::Hangul);
        assert_eq!(writing("남・북 정상회담"), Writing::Hangul);
        assert_eq!(writing("中国・北京"), Writing::Han);
        assert_eq!(writing("請問你是Open Assistant嗎"), Writing::Other);
        assert_eq!(writing("hello"), Writing::Other);
        assert_eq!(writing("123 !?"), Writing::Other);
        assert_eq!(writing("Tokyo is 東京 or とうきょう"), Writing::Other);
        // A letter outside ASCII and the East Asian scripts ends the scan too.
        assert_eq!(writing("über 日本"), Writing::Other);
        // Hangul with Han is Korean, as kana with Han is Japanese.
        assert_eq!(writing("안녕 日本"), Writing::Hangul);
        assert_eq!(writing(""), Writing::Other);
    }

    #[test]
    fn codes_drop_the_prefix_and_the_script() {
        assert_eq!(code("__label__cmn_Hans"), "cmn");
        assert_eq!(code("__label__yue"), "yue");
        assert_eq!(code("jpn"), "jpn");
    }

    #[test]
    fn a_guess_is_one_over_the_count_in_f32() {
        // Whole numbers up to 2^24 are exact in f32, so counting up by 1.0 gives `n as f32`.
        let mut count = 0.0_f32;
        for n in 1..=1000 {
            count += 1.0;
            assert_eq!(guess(n).to_bits(), (1.0 / count).to_bits(), "{n}");
        }
    }

    #[test]
    fn reader_decides_han_kana_and_hangul_and_leaves_other_text_to_the_model() {
        let model = crate::model::shipped();
        let label = |code: &str| {
            model
                .labels()
                .iter()
                .position(|l| l == &format!("__label__{code}"))
                .unwrap()
        };
        let rule = Reader::new::<&str>(model, None).unwrap();
        let han_labels: Vec<&str> = model
            .labels()
            .iter()
            .map(String::as_str)
            .filter(|l| super::HAN_LANGUAGES.contains(&code(l)))
            .collect();
        let han = model.among(&han_labels).unwrap();
        for text in ["我明天去北京。", "東京都", "100。是的"] {
            assert_eq!(rule.predict(text, 2), han.predict(text, 2), "{text:?}");
        }
        for (text, code) in [
            ("ありがとう", "jpn"),
            ("日本語を話します", "jpn"),
            ("안녕하세요", "kor"),
        ] {
            let got = rule.predict(text, 3);
            assert_eq!(got.len(), 1, "{text:?}");
            assert_eq!((got[0].label, got[0].probability), (label(code), 1.0), "{text:?}");
        }
        for text in ["the cat sat on the mat", "Tokyo is 東京 or とうきょう", ""] {
            assert_eq!(rule.predict(text, 3), model.predict(text, 3), "{text:?}");
        }
        // Only the prose is read.
        let text = "Voici le code :\n\n```python\nprint(\"hello world\")\n```\n\nEnsuite lance `python main.py`.";
        assert_eq!(rule.predict(text, 3), model.predict(&prose(text), 3));
        // Limited to labels without a Han one, Han text goes to the limited model.
        let limited = Reader::new(model, Some(&["__label__eng", "__label__fra"])).unwrap();
        let ef = model.among(&["__label__eng", "__label__fra"]).unwrap();
        assert_eq!(limited.predict("我明天去北京。", 2), ef.predict("我明天去北京。", 2));
        assert_eq!(rule.predict("我明天去北京。", 0), []);
        assert!(Reader::new(model, Some(&["__label__xyz"])).is_err());
        assert!(Reader::new::<&str>(model, Some(&[])).is_err());
        // The quantized model kept no piece of this character: the most-seen Han label, as a guess among them.
        // Both facts are of data/huhlang.ftz as it is; after a retrain, pick another character the model lacks.
        // (Japanese has more training texts than Chinese, so Japanese is the most-seen Han label.)
        assert_eq!(model.predict("匲", 1), []);
        let most_seen = han.labels()[0];
        assert_eq!(model.labels()[most_seen], "__label__jpn");
        assert_eq!(
            rule.predict("匲", 3),
            [Prediction {
                label: most_seen,
                probability: guess(han.labels().len()),
            }]
        );
    }
}
