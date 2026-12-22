//! huh?'s answers as JSON: the objects the `huh` command prints, written in one place so the command, the
//! JavaScript package and the Python package give byte for byte the same
//! answer for the same text.
//!
//! A [`Huh`] is a [`Model`] built from [`Settings`] with the unit its span offsets count in: UTF-8 bytes for the
//! command and Rust, UTF-16 units for JavaScript strings, characters (code points) for Python strings, so a span
//! slices its own language's string. Scores are written as the command writes them, with two decimals rounded
//! down, so 0.999 never reads as certain.
//!
//! ```
//! use huhlang_json::{Huh, Offsets, Settings};
//!
//! let huh = Huh::new(&Settings::default(), Offsets::Utf16)?;
//! assert_eq!(huh.identify("Das ist ein ganz normaler deutscher Satz."), r#"{"lang":"deu","sure":0.98}"#);
//! # Ok::<(), huhlang::UnknownLanguages>(())
//! ```

use std::fmt::Write as _;
use std::ops::Range;

pub use huhlang::{ATTRIBUTION, UNDETERMINED};
use huhlang::{Answer, Model, Span, SpanKind, UnknownLanguages};

/// Every language code huh?'s model can answer (ISO 639-3), most trained first.
#[must_use]
pub fn languages() -> &'static [&'static str] {
    Model::languages()
}

/// What a span's `start` and `end` count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offsets {
    /// UTF-8 bytes, as Rust's `&str` and the command count.
    Bytes,
    /// UTF-16 code units, as JavaScript's strings count.
    Utf16,
    /// Characters (Unicode scalar values), as Python's strings count.
    Chars,
}

/// How the model reads: the settings every package takes, with the defaults of `Model::new`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one of the model's layer switches, set by name from each package's options"
)]
pub struct Settings {
    /// Answer only among these languages (`Model::only`); empty keeps every language.
    pub only: Vec<String>,
    /// Never answer these languages (`Model::ignore`).
    pub ignore: Vec<String>,
    /// Answer `und` for texts shorter than this many UTF-16 units (`Model::min_length`).
    pub min_length: usize,
    /// Find code and data on lines of their own (`Model::code_lines`).
    pub code_lines: bool,
    /// Name a code span's programming language (`Model::code_language`).
    pub code_language: bool,
    /// Read the language of a code span's comments, strings and names (`Model::code_text`).
    pub code_text: bool,
    /// Lean a message of chat markers alone to their language (`Model::chat_markers`).
    pub chat_markers: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            only: Vec::new(),
            ignore: Vec::new(),
            min_length: 0,
            code_lines: true,
            code_language: true,
            code_text: true,
            chat_markers: true,
        }
    }
}

impl Settings {
    /// The model these settings describe.
    ///
    /// # Errors
    ///
    /// [`UnknownLanguages`] when `only` names a code the model does not know.
    pub fn model(&self) -> Result<Model, UnknownLanguages> {
        Ok(Model::new()
            .only(&self.only)?
            .ignore(&self.ignore)
            .min_length(self.min_length)
            .code_lines(self.code_lines)
            .code_language(self.code_language)
            .code_text(self.code_text)
            .chat_markers(self.chat_markers))
    }
}

/// huh?'s model with the unit its spans count in, answering in JSON.
#[derive(Debug)]
pub struct Huh {
    model: Model,
    offsets: Offsets,
}

impl Huh {
    /// The model `settings` describe, with spans counted in `offsets`.
    ///
    /// # Errors
    ///
    /// [`UnknownLanguages`] when `settings.only` names a code the model does not know.
    pub fn new(settings: &Settings, offsets: Offsets) -> Result<Self, UnknownLanguages> {
        Ok(Huh::from_model(settings.model()?, offsets))
    }

    /// A model already built, with spans counted in `offsets`.
    #[must_use]
    pub fn from_model(model: Model, offsets: Offsets) -> Self {
        Huh { model, offsets }
    }

    /// The model, for what is not JSON.
    #[must_use]
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// `Model::detect`: the most likely language, with no threshold.
    #[must_use]
    pub fn detect(&self, text: &str) -> &'static str {
        self.model.detect(text)
    }

    /// `Model::identify` as `{"lang":"deu","sure":0.98}`, with `"rivals":[...]` when some came close.
    #[must_use]
    pub fn identify(&self, text: &str) -> String {
        answer(&self.model.identify(text), false)
    }

    /// `Model::spans` as a JSON array of the command's span objects, offsets in this huh?'s unit.
    #[must_use]
    pub fn spans(&self, text: &str) -> String {
        let mut out = String::from("[");
        self.write_spans(&mut out, text, false);
        out.push(']');
        out
    }

    /// The command's line for `text` with `--spans`: the answer with `"spans":[...]` added, offsets in this huh?'s
    /// unit (for [`Offsets::Bytes`], what `huh --whole --spans` prints for it).
    #[must_use]
    pub fn line(&self, text: &str) -> String {
        let mut out = String::from("{");
        answer_fields(&mut out, &self.model.identify(text));
        out.push_str(",\"spans\":[");
        self.write_spans(&mut out, text, false);
        out.push_str("]}");
        out
    }

    /// Each text's [`Huh::line`], one line each ending in a newline (JSON Lines), read as [`Huh::many`] reads.
    #[must_use]
    pub fn json_lines<S: AsRef<str> + Sync>(&self, texts: &[S]) -> String {
        let lines = self.many(texts, Huh::line);
        let mut out = String::with_capacity(lines.iter().map(|l| l.len() + 1).sum());
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    /// The spans of `text` as the command writes them, comma-separated, with each code span's letters per
    /// writing system when `scripts` is set.
    pub fn write_spans(&self, out: &mut String, text: &str, scripts: bool) {
        for (i, (s, at)) in self.counted_spans(text).iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            span(out, s, at.start, at.end, scripts);
        }
    }

    /// `Model::spans` with each span's start and end counted in this huh?'s unit, for a package that hands the
    /// spans over as its own objects rather than as JSON.
    #[must_use]
    pub fn counted_spans(&self, text: &str) -> Vec<(Span, Range<usize>)> {
        let mut offsets = Counter::new(text, self.offsets);
        self.model
            .spans(text)
            .into_iter()
            .map(|s| {
                let at = offsets.at(s.range.start)..offsets.at(s.range.end);
                (s, at)
            })
            .collect()
    }

    /// `each` for every text, in order, spread over the machine's cores when there are enough texts to pay for
    /// the threads (one thread where there are no threads, as in WebAssembly).
    pub fn many<S, T>(&self, texts: &[S], each: impl Fn(&Self, &str) -> T + Sync) -> Vec<T>
    where
        S: AsRef<str> + Sync,
        T: Send,
    {
        // shortcut: a thread costs about as much as reading a few texts, so a batch under this many is read on
        // the caller's thread; measured on a Mac with Apple silicon, change it with a measurement.
        const PER_THREAD: usize = 32;
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(texts.len() / PER_THREAD);
        if threads <= 1 {
            return texts.iter().map(|t| each(self, t.as_ref())).collect();
        }
        let each = &each;
        std::thread::scope(|scope| {
            let handles: Vec<_> = texts
                .chunks(texts.len().div_ceil(threads))
                .map(|part| scope.spawn(move || part.iter().map(|t| each(self, t.as_ref())).collect::<Vec<T>>()))
                .collect();
            // A thread that panicked passes its panic on to the caller, as if the work had run here.
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                .collect()
        })
    }
}

/// JSON values written one after another as a JSON array.
#[must_use]
pub fn array(values: &[String]) -> String {
    let mut out = String::with_capacity(values.iter().map(|v| v.len() + 1).sum::<usize>() + 2);
    out.push('[');
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(value);
    }
    out.push(']');
    out
}

/// Counts a text's byte offsets, which come in order, in another unit, reading the text once.
struct Counter<'t> {
    text: &'t str,
    unit: Offsets,
    byte: usize,
    count: usize,
}

impl<'t> Counter<'t> {
    fn new(text: &'t str, unit: Offsets) -> Self {
        Counter {
            text,
            unit,
            byte: 0,
            count: 0,
        }
    }

    /// The offset of byte `byte` in this counter's unit. `byte` is on a character boundary at or after the last
    /// one asked for, as span ranges are: they come in text order, sliced from the text.
    fn at(&mut self, byte: usize) -> usize {
        if self.unit == Offsets::Bytes {
            return byte;
        }
        debug_assert!(
            byte >= self.byte && self.text.is_char_boundary(byte),
            "span offsets in text order"
        );
        let between = self.text.get(self.byte..byte).unwrap_or_default();
        self.count += match self.unit {
            Offsets::Bytes => between.len(),
            Offsets::Utf16 => between.encode_utf16().count(),
            Offsets::Chars => between.chars().count(),
        };
        self.byte = byte;
        self.count
    }
}

/// An answer as a JSON object: `{"lang","sure"}`, with `"rivals"` when there are any and `"provisional":true`
/// when asked.
#[must_use]
pub fn answer(answer: &Answer, provisional: bool) -> String {
    let mut out = String::from("{");
    answer_fields(&mut out, answer);
    if provisional {
        out.push_str(",\"provisional\":true");
    }
    out.push('}');
    out
}

/// An answer's `"lang"`, `"sure"` and, when there are any, `"rivals"`, with no braces, for an object that adds more.
pub fn answer_fields(out: &mut String, answer: &Answer) {
    // Writing to a String cannot fail, so the results of `write!` are ignored.
    let _ = write!(out, "\"lang\":\"{}\",\"sure\":{}", answer.lang, sure(answer.sure));
    rivals(out, &answer.rivals);
}

fn rivals(out: &mut String, rivals: &[&str]) {
    if !rivals.is_empty() {
        let _ = write!(out, ",\"rivals\":[\"{}\"]", rivals.join("\",\""));
    }
}

/// A span as the command writes it, `{"start","end","lang","sure"}` with `start` and `end` as given, its rivals,
/// and for code and data its `"kind"`, `"code"` (the programming language), `"comments"` and `"names"`; with
/// `scripts`, a code span's letters per writing system.
pub fn span(out: &mut String, span: &Span, start: usize, end: usize, scripts: bool) {
    let _ = write!(
        out,
        "{{\"start\":{start},\"end\":{end},\"lang\":\"{}\",\"sure\":{}",
        span.lang(),
        sure(span.sure)
    );
    rivals(out, &span.rivals);
    if let Some(kind) = kind_name(span.kind) {
        let _ = write!(out, ",\"kind\":\"{kind}\"");
    }
    if let SpanKind::Code(Some(language)) = span.kind {
        let _ = write!(out, ",\"code\":\"{language}\"");
    }
    if let Some(text) = &span.code_text {
        if let Some(comments) = &text.comments {
            let _ = write!(out, ",\"comments\":{}", answer(comments, false));
        }
        if let Some(names) = &text.names {
            let _ = write!(out, ",\"names\":{}", answer(names, true));
        }
        if scripts {
            let counts: Vec<String> = text
                .scripts
                .iter()
                .map(|c| format!("\"{}\":{}", c.script, c.characters))
                .collect();
            let _ = write!(out, ",\"scripts\":{{{}}}", counts.join(","));
        }
    }
    out.push('}');
}

/// The name of a span's kind when it is not prose: `code`, or the data's kind (`json`, `log` ...).
#[must_use]
pub fn kind_name(kind: SpanKind) -> Option<&'static str> {
    match kind {
        SpanKind::Code(_) => Some("code"),
        SpanKind::Data(data) => Some(data.name()),
        _ => None,
    }
}

/// An answer's or a span's `sure` with its two decimals. huhlang already gives it in hundredths, rounded down
/// ([`huhlang::sure::hundredths`]), so this writes the number Rust's [`Answer::sure`] holds and rounds nothing
/// itself: rounding down again would turn some (0.53) into the hundredth below, and the JSON would no longer
/// match [`Answer::sure`].
#[must_use]
pub fn sure(score: f32) -> String {
    format!("{score:.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "Kannst du das bitte prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```";

    fn huh(offsets: Offsets) -> Huh {
        Huh::new(&Settings::default(), offsets).expect("the default settings")
    }

    #[test]
    fn a_line_is_the_answer_with_its_spans() {
        assert_eq!(
            huh(Offsets::Bytes).line(CODE),
            "{\"lang\":\"deu\",\"sure\":0.94,\"spans\":[{\"start\":0,\"end\":28,\"lang\":\"deu\",\"sure\":0.94},\
             {\"start\":29,\"end\":156,\"lang\":\"und\",\"sure\":0.00,\"kind\":\"code\",\"code\":\"python\",\
             \"comments\":{\"lang\":\"fra\",\"sure\":0.93}}]}"
        );
        assert_eq!(huh(Offsets::Bytes).identify(""), "{\"lang\":\"und\",\"sure\":0.00}");
        assert_eq!(huh(Offsets::Bytes).spans(" \n "), "[]");
    }

    #[test]
    fn the_library_and_the_json_give_the_same_sure() {
        // The README's texts, with the answers every package prints for them.
        let huh = huh(Offsets::Bytes);
        for (text, json, lang, sure) in [
            (
                "Wie spät ist es gerade in Tokio?",
                r#"{"lang":"deu","sure":0.92}"#,
                "deu",
                "0.92",
            ),
            (
                "The weather is lovely today, isn't it?",
                r#"{"lang":"eng","sure":0.99}"#,
                "eng",
                "0.99",
            ),
            (
                "Dobar dan, kako ste?",
                r#"{"lang":"und","sure":0.28,"rivals":["bos","hrv","srp"]}"#,
                "und",
                "0.28",
            ),
            (
                "Ich hab das Meeting auf Friday moved, okay?",
                r#"{"lang":"deu","sure":0.77}"#,
                "deu",
                "0.77",
            ),
            ("12:30", r#"{"lang":"und","sure":0.00}"#, "und", "0"),
        ] {
            assert_eq!(huh.identify(text), json);
            let answer = huh.model().identify(text);
            // As a Rust program prints it, with `{}` and with two decimals.
            assert_eq!(
                (answer.lang, answer.sure.to_string()),
                (lang, sure.to_owned()),
                "{text}"
            );
            let written = json.split("\"sure\":").nth(1).map(|rest| &rest[..4]);
            assert_eq!(Some(format!("{:.2}", answer.sure).as_str()), written, "{text}");
        }
    }

    #[test]
    fn offsets_count_in_the_unit_asked_for() {
        // The emoji is 4 bytes, 2 UTF-16 units and 1 character; "é" and "î" are 2 bytes and 1 unit each.
        let text = "🙂 Café au lait, s'il vous plaît.\nDas ist ein ganz normaler deutscher Satz.";
        let ranges = |offsets| -> Vec<(u64, u64)> {
            let spans: serde_json::Value = serde_json::from_str(&huh(offsets).spans(text)).expect("JSON");
            spans
                .as_array()
                .expect("an array")
                .iter()
                .map(|s| (s["start"].as_u64().unwrap_or(0), s["end"].as_u64().unwrap_or(0)))
                .collect()
        };
        assert_eq!(ranges(Offsets::Bytes), [(0, 37), (38, 79)]);
        assert_eq!(ranges(Offsets::Utf16), [(0, 33), (34, 75)]);
        assert_eq!(ranges(Offsets::Chars), [(0, 32), (33, 74)]);
    }

    #[test]
    fn many_keeps_the_order_of_its_texts_across_threads() {
        let texts: Vec<String> = (0..1000)
            .map(|i| match i % 3 {
                0 => format!("Das ist ein ganz normaler deutscher Satz Nummer {i}."),
                1 => format!("This is a perfectly ordinary English sentence number {i}."),
                _ => format!("{i}"),
            })
            .collect();
        let huh = huh(Offsets::Utf16);
        let one_by_one: Vec<String> = texts.iter().map(|t| huh.line(t)).collect();
        assert_eq!(huh.many(&texts, Huh::line), one_by_one);
        assert_eq!(huh.many(&texts[..3], Huh::line), one_by_one[..3]);
        assert_eq!(
            array(&one_by_one[..2]),
            format!("[{},{}]", one_by_one[0], one_by_one[1])
        );
    }

    #[test]
    fn settings_build_the_model_they_describe() {
        let among = Settings {
            only: vec!["eng".to_owned(), "rus".to_owned()],
            ..Settings::default()
        };
        assert_eq!(
            Huh::new(&among, Offsets::Bytes)
                .expect("known codes")
                .detect("Дякую, все працює добре."),
            "rus"
        );
        let unknown = Settings {
            only: vec!["xx".to_owned()],
            ..Settings::default()
        };
        assert!(Huh::new(&unknown, Offsets::Bytes).is_err());
        let off = Settings {
            code_text: false,
            chat_markers: false,
            ..Settings::default()
        };
        let off = Huh::new(&off, Offsets::Bytes).expect("the settings");
        assert!(!off.spans(CODE).contains("comments"));
        assert!(!off.identify("kkkkkk").contains("por"));
    }
}
