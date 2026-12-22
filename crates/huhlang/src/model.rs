//! huh?'s own language model, compiled into the binary: nothing is downloaded or read from disk at run time.
//!
//! The model is `data/huhlang.ftz`, trained only on text whose licence explicitly allows commercial use
//! (`data/ATTRIBUTION.md` credits the sources). It is read by
//! `huhlang-model` and answered the way huh? reads a message ([`Reader`]): code, links and markdown are left out, and
//! text written only in Han, kana or Hangul is decided by its writing system.

use std::sync::LazyLock;

use crate::DataKind;
use crate::Reader;
use crate::markers::LEAN_SURE;
use crate::spans::{self, CodeText, Part, SWITCH_COST, Span, SpanKind};
use crate::sure::{self, Answer, MAX_RIVALS, MIN_LETTERS, RIVAL_FLOOR, UNSURE_BELOW};

/// The answer when huh? cannot tell: no letter, too short, every language excluded, or a text the model reads as
/// an ignored language (see [`Model::ignore`]).
pub const UNDETERMINED: &str = "und";

/// The shipped model's bytes. Unlike this source code, `data/huhlang.ftz` is not under the Apache License 2.0: it is
/// under the huh? Model Licence (`LICENSE-MODEL`), and a build that compiles it in contains both, each under its own
/// licence.
static BYTES: &[u8] = include_bytes!("../data/huhlang.ftz");

/// The notice the model's training sources ask for (`data/ATTRIBUTION.md`). Whoever ships huh? ships this
/// with it; the `huh` command prints it with `--attribution`.
pub const ATTRIBUTION: &str = include_str!("../data/ATTRIBUTION.md");

/// The model, read once on first use (about 10 ms) and shared by every [`Model`]. The bytes are fixed when huh?
/// is built, so they read the same on every run, and a test reads them.
static SHIPPED: LazyLock<huhlang_model::Model> =
    LazyLock::new(|| huhlang_model::Model::from_bytes(BYTES).expect("the compiled-in model reads; a test checks it"));

/// Every language code the model knows, in the model's label order (most trained first).
static CODES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    LazyLock::force(&SHIPPED)
        .labels()
        .iter()
        .map(|label| label.strip_prefix("__label__").unwrap_or(label))
        .collect()
});

/// Language codes [`Model::only`] was given that the model does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownLanguages(
    /// The unknown codes, in the order given.
    pub Vec<String>,
);

impl std::fmt::Display for UnknownLanguages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "huh?'s model does not know {}", self.0.join(", "))
    }
}

impl std::error::Error for UnknownLanguages {}

/// Identifies the language of texts with huh?'s model. The first one built reads the model; it is `Sync`, so
/// one can serve every thread.
///
/// ```
/// use huhlang::Model;
///
/// let model = Model::new();
/// assert_eq!(model.detect("The quick brown fox jumps over the lazy dog"), "eng");
///
/// let among = Model::new().only(["eng", "rus", "ukr"])?;
/// assert_eq!(among.detect("Я думаю, что завтра будет дождь."), "rus");
/// assert!(Model::new().only(["english"]).is_err());
/// # Ok::<(), huhlang::UnknownLanguages>(())
/// ```
#[derive(Debug)]
pub struct Model {
    /// The languages the text is read against, in the model's order: every one, or those [`Model::only`] named.
    /// Probabilities are among them.
    among: Vec<&'static str>,
    /// Per language of the model (by label index), whether [`Model::ignore`] named it: never answered, but still
    /// read, so a text in it is not pushed onto another language.
    ignored: Vec<bool>,
    /// The model over `among`; `None` when `among` is empty, so every text is [`UNDETERMINED`].
    reader: Option<Reader<'static>>,
    min_length: usize,
    switch_cost: f32,
    /// The optional layers turned off ([`Model::code_lines`], [`Model::code_language`], [`Model::code_text`],
    /// [`Model::chat_markers`]); every one is on by default.
    off: u8,
}

/// When the model's first answer is an ignored language, the best other one answers only with at least this
/// probability; below it the text is in the ignored language as far as the model can tell, and the answer is
/// [`UNDETERMINED`] instead of a language the model gave next to nothing (fastText's floor is 0.00001).
/// The value comes from a measurement on the tuning sets.
pub const IGNORED_FIRST_FLOOR: f32 = 0.01;

impl Default for Model {
    fn default() -> Self {
        Model::new()
    }
}

impl Model {
    /// The model with every language it knows.
    #[must_use]
    pub fn new() -> Self {
        Model {
            among: CODES.clone(),
            ignored: vec![false; CODES.len()],
            // Every label is allowed, so there is no name to look up and nothing to refuse.
            reader: Reader::new::<&str>(shipped(), None).ok(),
            min_length: 0,
            switch_cost: SWITCH_COST,
            off: 0,
        }
    }

    /// Every language code the model can answer (ISO 639-3), most trained first.
    #[must_use]
    pub fn languages() -> &'static [&'static str] {
        &CODES
    }

    /// Answers only among these language codes, with probabilities among them; an empty list keeps every
    /// language. Text the writing-system rule would decide (only Han, kana or Hangul letters) goes to the model
    /// among these languages when none of them is written that way.
    ///
    /// # Errors
    ///
    /// [`UnknownLanguages`] when a code is not one of [`Model::languages`], so a typo does not silently narrow
    /// the answer.
    pub fn only<S: AsRef<str>>(self, codes: impl IntoIterator<Item = S>) -> Result<Self, UnknownLanguages> {
        let codes: Vec<String> = codes.into_iter().map(|c| c.as_ref().to_owned()).collect();
        if codes.is_empty() {
            return Ok(self);
        }
        let unknown: Vec<String> = codes.iter().filter(|c| !CODES.contains(&c.as_str())).cloned().collect();
        if !unknown.is_empty() {
            return Err(UnknownLanguages(unknown));
        }
        let among: Vec<&'static str> = self
            .among
            .into_iter()
            .filter(|code| codes.iter().any(|c| c == code))
            .collect();
        let labels: Vec<String> = among.iter().map(|code| format!("__label__{code}")).collect();
        // The labels come from the model itself, so the only refusal is an empty list (two `only` lists with no
        // code in common): no reader, and every text undetermined.
        let reader = Reader::new(shipped(), Some(&labels)).ok();
        Ok(Model { among, reader, ..self })
    }

    /// Never answers these language codes. The text is still read against them: when one of them is the model's
    /// first answer, the best other language answers only if the model gives it at least
    /// [`IGNORED_FIRST_FLOOR`], else the answer is [`UNDETERMINED`]. A code the model does not know is never
    /// answered anyway, so it is accepted.
    #[must_use]
    pub fn ignore<S: AsRef<str>>(mut self, codes: impl IntoIterator<Item = S>) -> Self {
        for code in codes {
            if let Some(index) = CODES.iter().position(|c| *c == code.as_ref()) {
                self.ignored[index] = true;
            }
        }
        self
    }

    /// Answers [`UNDETERMINED`] for texts shorter than this many UTF-16 units (default 0: the model answers any
    /// text with a word in it).
    #[must_use]
    pub fn min_length(mut self, units: usize) -> Self {
        self.min_length = units;
        self
    }

    /// Whether code and data on lines of their own, and code-shaped words inside sentences, are found by the line
    /// rule (default on). Off, only fenced blocks and inline code between backticks are code, either fence marker
    /// (three backticks or three tildes) closes a fence, and the rule costs nothing; [`Model::spans`] still gives
    /// a fenced block a span of its own. Chat interjections (`lol`, `hmm`) are `und` either way, in
    /// [`Model::identify`] and spans; `detect`, `top` and `rank` still give the model's guess for them.
    #[must_use]
    pub fn code_lines(mut self, on: bool) -> Self {
        self.set(Layer::CodeLines, on);
        self
    }

    /// Whether [`Model::spans`] names the programming language of a code span (default on): from a fence's tag, a
    /// shebang, or for a span of 6 lines or more a table of each language's signals; a shorter span is [`SpanKind::Code`] with no language, since one line is valid in several. A
    /// span its tag or the table names as JSON or YAML becomes [`SpanKind::Data`]. Off, nothing of it runs and every
    /// code span is `Code(None)`, a JSON or YAML block too, unless [`Model::code_text`] is on: that reading runs the
    /// table to pick a lexer's syntax, without reporting its answer. It changes nothing [`Model::identify`]
    /// answers.
    #[must_use]
    pub fn code_language(mut self, on: bool) -> Self {
        self.set(Layer::CodeLanguage, on);
        self
    }

    /// Whether [`Model::spans`] reads what a code or data span says in a human language (default on): the language
    /// of its comments and strings, named from [`crate::COMMENT_CHARS`] characters, of its names, named per span
    /// from [`crate::NAME_WORDS`] words and provisional, and their writing systems ([`crate::CodeText`]). A lexer
    /// tells comments, strings and names apart by the span's syntax, which the programming-language table guesses
    /// at any length, so this runs the table even with [`Model::code_language`] off (its answer is then not
    /// reported). Off, nothing of it runs and every span's `code_text` is `None`. It changes nothing
    /// [`Model::identify`] answers.
    #[must_use]
    pub fn code_text(mut self, on: bool) -> Self {
        self.set(Layer::CodeText, on);
        self
    }

    /// Whether a message of chat markers alone leans to their language (default on): laughter and short forms
    /// that casual chat writes in one language more than in others, such as `kkkk` and `vc` (Portuguese),
    /// `jajaja` (Spanish), `mdr` (French), `wkwk` (Indonesian) or `www` (Japanese), from a list curated by hand.
    /// Such a message (`kkkkkk`, `vc?`, `555`) is [`UNDETERMINED`] with the markers' languages as its guesses, at
    /// [`LEAN_SURE`]: "probably Portuguese", never an answer, since markers are borrowed. In [`Model::identify`]
    /// and [`Model::spans`]; a text with any other word, one the writing-system rule decides (`ㅋㅋㅋ`), and a code
    /// span's comments are read as without it. Off, nothing of it runs, and such a message is read like any other
    /// text.
    #[must_use]
    pub fn chat_markers(mut self, on: bool) -> Self {
        self.set(Layer::ChatMarkers, on);
        self
    }

    /// The prose of `text` this model reads: [`crate::prose`], or with [`Model::code_lines`] off only fences and
    /// backticks taken out.
    #[must_use]
    pub fn prose<'t>(&self, text: &'t str) -> std::borrow::Cow<'t, str> {
        crate::prose::read(text, self.on(Layer::CodeLines))
    }

    /// The most likely language of `text`, as an ISO 639-3 code (`eng`, `rus`), or [`UNDETERMINED`] when the
    /// text has no letter (digits, emoji and punctuation name no language), is shorter than
    /// [`Model::min_length`], every language is excluded, or the model reads it as an ignored language.
    #[must_use]
    pub fn detect(&self, text: &str) -> &'static str {
        self.top(text, 1).first().map_or(UNDETERMINED, |&(code, _)| code)
    }

    /// The languages that may answer for `text` with the model's probability, most probable first; empty when
    /// [`Model::detect`] answers [`UNDETERMINED`]. Probabilities are among the languages of [`Model::only`];
    /// ignored languages are left out without raising the others'. For text the writing-system rule decides
    /// (only Han, kana or Hangul letters), only the languages of that writing are ranked.
    #[must_use]
    pub fn rank(&self, text: &str) -> Vec<(&'static str, f32)> {
        self.top(text, self.among.len())
    }

    /// The `k` most probable languages for `text`, as [`Model::rank`] orders them.
    #[must_use]
    pub fn top(&self, text: &str, k: usize) -> Vec<(&'static str, f32)> {
        if self.too_short(text) {
            return Vec::new();
        }
        self.read(&self.prose(text), k)
            .map_or_else(Vec::new, |read| read.ranking)
    }

    /// The language of `text` with how sure huh? is of it ([`Answer::sure`], calibrated on the tuning sets), and
    /// the languages that came close. huh? names a language only when it is more likely right than wrong
    /// ([`UNSURE_BELOW`]) and the text has at least [`MIN_LETTERS`] letters (or one Han, kana or Hangul
    /// character); otherwise the answer is [`UNDETERMINED`] with its best guesses as rivals, and that
    /// "cannot tell" is a real answer: on the tuning sets a guess under 0.5 was wrong more often than right.
    ///
    /// ```
    /// use huhlang::Model;
    ///
    /// let model = Model::new();
    /// let answer = model.identify("Das ist ein ganz normaler deutscher Satz.");
    /// assert_eq!(answer.lang, "deu");
    /// assert!(answer.sure > 0.9);
    /// assert!(!model.identify("ok").is_known());
    /// ```
    #[must_use]
    pub fn identify(&self, text: &str) -> Answer {
        if self.too_short(text) {
            return Answer::NONE;
        }
        // A message that is only fenced code has no prose; without the line rule `prose` would hand back the code
        // itself (with it, the prose is empty).
        if !self.on(Layer::CodeLines)
            && (text.contains("```") || text.contains("~~~"))
            && spans::pieces(text, false).iter().all(|p| p.part != Part::Prose)
        {
            return Answer::NONE;
        }
        let prose = self.prose(text);
        // A message's markers, not a code comment's (`answer` reads those too).
        self.lean(&prose).unwrap_or_else(|| self.answer(&prose))
    }

    /// The answer for a text that is already prose.
    fn answer(&self, prose: &str) -> Answer {
        // `lol`, `hmm`, `ok`: no language to name, whatever the model says.
        if crate::prose::interjections_only(prose) {
            return Answer::NONE;
        }
        // One read ranks enough languages for every rival: ranking four costs about 0.2 µs more than ranking one,
        // where reading the text a second time for its rivals cost a whole answer's time.
        self.read(prose, MAX_RIVALS + 1)
            .map_or(Answer::NONE, |read| read.answer(prose))
    }

    /// For prose of chat markers alone, with [`Model::chat_markers`] on and no writing system deciding it: no
    /// language, and the markers' languages this model may answer as its guesses ([`Answer::NONE`] when it may
    /// answer none of them). `None` for any other prose.
    fn lean(&self, prose: &str) -> Option<Answer> {
        if !self.on(Layer::ChatMarkers) || crate::writing(prose) != crate::Writing::Other {
            return None;
        }
        let rivals: Vec<&'static str> = crate::markers::lean(prose)?
            .into_iter()
            .filter(|lang| self.among.contains(lang) && !self.is_ignored(lang))
            .take(MAX_RIVALS)
            .collect();
        if rivals.is_empty() {
            return Some(Answer::NONE);
        }
        Some(Answer {
            lang: UNDETERMINED,
            sure: LEAN_SURE,
            rivals,
        })
    }

    /// What a piece of code says in a human language, as [`Model::spans`] reads a code span (a fenced block's tag
    /// or the programming-language table picks the syntax): the language of its comments and strings, of its
    /// names, and their writing systems.
    #[must_use]
    pub fn read_code(&self, code: &str) -> CodeText {
        self.code_text_of(code, SpanKind::Code(None))
    }

    /// What a code or data span says: its comments and strings, and its names, each read by the model.
    fn code_text_of(&self, piece: &str, kind: SpanKind) -> CodeText {
        #[cfg(test)]
        crate::runs::count(&crate::runs::CODE_TEXT);
        let (tag, body) = crate::proglang::fenced(piece);
        let tagged = tag.and_then(crate::proglang::from_tag);
        // Asked before the table's guess, which scores no markup. A fence tag huh? does not know (`vue`, `erb`)
        // says no more than no tag.
        let markup = match kind {
            SpanKind::Code(_) if tagged.is_none() => crate::inner::markup_language(body),
            _ => None,
        };
        let prog = match kind {
            SpanKind::Data(DataKind::Json) => Some("json"),
            SpanKind::Data(DataKind::Yaml) => Some("yaml"),
            SpanKind::Data(DataKind::Command) => Some("shell"),
            SpanKind::Data(_) => None,
            _ if markup.is_some() => markup,
            SpanKind::Code(Some(language)) => Some(language),
            _ => tagged.or_else(|| crate::proglang::guess(body)),
        };
        let lexed = crate::inner::lex(body, prog);
        // Comments are read as they are: only markdown and links come out, so a comment is not taken for code.
        let comments = crate::prose::read(&lexed.text, false);
        let comments = comments.chars().any(char::is_alphabetic).then(|| {
            let answer = self.answer(&comments);
            let decided = crate::writing(&comments) != crate::Writing::Other;
            if answer.is_known() && !decided && comments.trim().chars().count() < crate::COMMENT_CHARS {
                Answer {
                    lang: UNDETERMINED,
                    rivals: std::iter::once(answer.lang)
                        .chain(answer.rivals)
                        .take(MAX_RIVALS)
                        .collect(),
                    ..answer
                }
            } else {
                answer
            }
        });
        let names = (lexed.name_words >= crate::NAME_WORDS).then(|| self.answer(&lexed.names));
        let scripts = crate::script_counts(&format!("{}\n{}", lexed.text, lexed.names));
        CodeText {
            comments,
            names,
            scripts,
        }
    }

    /// `text` in parts, each with its language and how sure huh? is of it: sentences, lines and code blocks
    /// are read one by one, and a part changes language from its neighbour only when its evidence beats
    /// [`SWITCH_COST`]. A text in one language is one span; a code block or a lone
    /// foreign word does not make a span of its own. A span huh? cannot tell, as [`Model::identify`] cannot (a
    /// best guess under [`UNSURE_BELOW`], too little text), is [`SpanKind::Undetermined`] with its guesses as
    /// rivals. Empty when the text is only whitespace; one undetermined span when it is shorter than
    /// [`Model::min_length`].
    ///
    /// ```
    /// use huhlang::Model;
    ///
    /// let text = "Ich habe das Paket gestern abgeschickt. It should arrive by Friday at the latest.";
    /// let spans = Model::new().spans(text);
    /// let langs: Vec<&str> = spans.iter().map(|s| s.lang()).collect();
    /// assert_eq!(langs, ["deu", "eng"]);
    /// assert_eq!(&text[spans[1].range.clone()], "It should arrive by Friday at the latest.");
    /// ```
    #[must_use]
    pub fn spans(&self, text: &str) -> Vec<Span> {
        self.decode(text, None)
    }

    /// [`Model::spans`] for a text expected in one language (a reply to a user who wrote in it): the text starts
    /// in `expected` at no cost, so leaving it needs evidence beyond [`SWITCH_COST`] from the first piece on. A
    /// code the model cannot answer is no expectation.
    #[must_use]
    pub fn spans_expecting(&self, text: &str, expected: &str) -> Vec<Span> {
        let expected = self.among.iter().copied().find(|&code| code == expected);
        self.decode(text, expected.filter(|&code| !self.is_ignored(code)))
    }

    /// The cost [`Model::spans`] charges for a change of language between neighbouring pieces (default
    /// [`SWITCH_COST`]); 0 reads every piece on its own.
    #[must_use]
    pub fn switch_cost(mut self, cost: f32) -> Self {
        self.switch_cost = cost.max(0.0);
        self
    }

    fn decode(&self, text: &str, expected: Option<&'static str>) -> Vec<Span> {
        let pieces = spans::pieces(text, self.on(Layer::CodeLines));
        if pieces.is_empty() {
            return Vec::new();
        }
        let evidence: Vec<Vec<(&'static str, f32)>> = pieces
            .iter()
            .map(|piece| {
                if piece.part != Part::Prose {
                    return Vec::new();
                }
                let prose = self.prose(&text[piece.range.clone()]);
                if crate::prose::interjections_only(&prose) {
                    return Vec::new();
                }
                self.read(&prose, PIECE_RANKING)
                    .map_or_else(Vec::new, |read| read.ranking)
            })
            .collect();
        let path = if self.too_short(text) {
            None
        } else {
            spans::decode(&evidence, expected, self.switch_cost)
        };
        let mut out: Vec<Span> = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            let kind = match piece.part {
                Part::Code if self.on(Layer::CodeLanguage) => {
                    match crate::proglang::of_piece(&text[piece.range.clone()]) {
                        Some("json") => SpanKind::Data(DataKind::Json),
                        Some("yaml") => SpanKind::Data(DataKind::Yaml),
                        language => SpanKind::Code(language),
                    }
                }
                Part::Code => SpanKind::Code(None),
                Part::Data(data) => SpanKind::Data(data),
                Part::Prose => path
                    .as_ref()
                    .map_or(SpanKind::Undetermined, |p| SpanKind::Language(p[i])),
            };
            // Neighbouring prose pieces in one language make one span; code and data are a span each.
            let prose = piece.part == Part::Prose;
            match out.last_mut() {
                Some(last) if prose && last.kind == kind && i > 0 && pieces[i - 1].part == Part::Prose => {
                    last.range.end = piece.range.end;
                }
                _ => out.push(Span {
                    range: piece.range.clone(),
                    kind,
                    sure: 0.0,
                    rivals: Vec::new(),
                    code_text: None,
                }),
            }
        }
        for span in &mut out {
            // Logs, traces and paths have no comments or strings of their own syntax: a URL's `//` is no comment.
            let read = matches!(
                span.kind,
                SpanKind::Code(_) | SpanKind::Data(DataKind::Json | DataKind::Yaml | DataKind::Command)
            );
            if self.on(Layer::CodeText) && read {
                span.code_text = Some(self.code_text_of(&text[span.range.clone()], span.kind));
                continue;
            }
            // Too little text is undetermined whatever it holds, as in `identify`.
            let leaning = self.on(Layer::ChatMarkers) && span.kind == SpanKind::Undetermined && !self.too_short(text);
            if !matches!(span.kind, SpanKind::Language(_)) && !leaning {
                continue;
            }
            let prose = self.prose(&text[span.range.clone()]);
            // A span of chat markers alone leans, as `identify` does.
            if let Some(lean) = self.lean(&prose) {
                span.kind = SpanKind::Undetermined;
                span.sure = lean.sure;
                span.rivals = lean.rivals;
                continue;
            }
            let SpanKind::Language(lang) = span.kind else {
                continue;
            };
            // The span as a whole: the language's probability on all of its text, against the best other one,
            // and named under the same rule as an answer.
            let Some(read) = self.read(&prose, PIECE_RANKING) else {
                continue;
            };
            let p = |keep: &dyn Fn(&str) -> bool| read.ranking.iter().find(|(c, _)| keep(c)).map_or(0.0, |&(_, p)| p);
            let (letters, dense) = sure::letters(&prose);
            span.sure = sure::hundredths(sure::score(
                read.share(p(&|c| c == lang)),
                read.share(p(&|c| c != lang)),
                letters,
                dense,
            ));
            let rivals = read.rivals(lang);
            if span.sure < UNSURE_BELOW || letters < MIN_LETTERS && dense == 0 {
                span.kind = SpanKind::Undetermined;
                span.rivals = std::iter::once(lang).chain(rivals).take(MAX_RIVALS).collect();
            } else {
                span.rivals = rivals.collect();
            }
        }
        out
    }

    /// Whether `layer` is on.
    fn on(&self, layer: Layer) -> bool {
        self.off & layer as u8 == 0
    }

    fn set(&mut self, layer: Layer, on: bool) {
        if on {
            self.off &= !(layer as u8);
        } else {
            self.off |= layer as u8;
        }
    }

    fn too_short(&self, text: &str) -> bool {
        self.min_length > 0 && text.encode_utf16().take(self.min_length).count() < self.min_length
    }

    fn is_ignored(&self, code: &str) -> bool {
        CODES.iter().position(|c| *c == code).is_some_and(|i| self.ignored[i])
    }

    /// The model on a text that is already prose: up to `k` languages that may answer, and the
    /// probability ignored languages took. `None` when there is no answer: no letter, no language left, or the
    /// text read as an ignored language ([`IGNORED_FIRST_FLOOR`]).
    fn read(&self, prose: &str, k: usize) -> Option<Read> {
        let reader = self.reader.as_ref()?;
        // The model answers any token, "12:30" and "👍" too; with no letter there is no language to name.
        if !prose.chars().any(char::is_alphabetic) {
            return None;
        }
        let is_ignored = |label: usize| self.ignored[label];
        // Enough answers that `k` are left once the ignored ones are taken out.
        let extra = self.ignored.iter().filter(|&&ignored| ignored).count();
        let ranked = reader.predict_prose(prose, k.saturating_add(extra));
        let first_ignored = ranked.first().is_some_and(|p| is_ignored(p.label));
        let ignored_mass: f32 = ranked
            .iter()
            .filter(|p| is_ignored(p.label))
            .map(|p| p.probability)
            .sum();
        let ranking: Vec<(&'static str, f32)> = ranked
            .into_iter()
            .filter(|p| !is_ignored(p.label))
            .take(k)
            .map(|p| (CODES[p.label], p.probability))
            .collect();
        if ranking.is_empty() || first_ignored && ranking[0].1 < IGNORED_FIRST_FLOOR {
            return None;
        }
        Some(Read { ranking, ignored_mass })
    }
}

/// An optional layer of how huh? reads a message, as a bit of [`Model`]'s switched-off set.
#[derive(Clone, Copy)]
enum Layer {
    CodeLines = 1,
    CodeLanguage = 2,
    CodeText = 4,
    ChatMarkers = 8,
}

/// Languages ranked per piece of a text for [`Model::spans`]: the languages a piece can pull towards.
const PIECE_RANKING: usize = 8;

/// What the model said about one text.
struct Read {
    ranking: Vec<(&'static str, f32)>,
    /// The probability the model gave ignored languages: the text is not in them, so the others' share of the
    /// rest is what the score reads.
    ignored_mass: f32,
}

impl Read {
    /// A probability as a share of what the languages that may answer were given.
    fn share(&self, p: f32) -> f32 {
        if self.ignored_mass > 0.0 {
            p / (1.0 - self.ignored_mass).max(f32::EPSILON)
        } else {
            p
        }
    }

    /// The languages but `lang` whose share is at least [`RIVAL_FLOOR`], most probable first, at most
    /// [`MAX_RIVALS`].
    fn rivals(&self, lang: &'static str) -> impl Iterator<Item = &'static str> {
        self.ranking
            .iter()
            .filter(move |&&(code, p)| code != lang && self.share(p) >= RIVAL_FLOOR)
            .map(|&(code, _)| code)
            .take(MAX_RIVALS)
    }

    /// The answer for the prose this was read from.
    fn answer(self, prose: &str) -> Answer {
        let (best, p) = self.ranking[0];
        let runner_up = self.ranking.get(1).map_or(0.0, |&(_, p)| p);
        let (letters, dense) = sure::letters(prose);
        let sure = sure::hundredths(sure::score(self.share(p), self.share(runner_up), letters, dense));
        let rivals = self.rivals(best);
        if sure < UNSURE_BELOW || letters < MIN_LETTERS && dense == 0 {
            let guesses = std::iter::once(best).chain(rivals).take(MAX_RIVALS).collect();
            return Answer {
                lang: UNDETERMINED,
                sure,
                rivals: guesses,
            };
        }
        Answer {
            lang: best,
            sure,
            rivals: rivals.collect(),
        }
    }
}

/// The compiled-in model as `huhlang-model` reads it.
pub(crate) fn shipped() -> &'static huhlang_model::Model {
    LazyLock::force(&SHIPPED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Span, SpanKind};

    #[test]
    fn the_compiled_in_model_is_the_measured_one() {
        // The size and label count of the file whose accuracy was measured.
        assert_eq!(BYTES.len(), 9_691_611);
        assert_eq!(Model::languages().len(), 212);
    }

    #[test]
    fn it_answers_short_chat_text() {
        let model = Model::new();
        assert_eq!(model.detect("ok thanks, see you tomorrow!"), "eng");
        assert_eq!(model.detect("Danke, passt so."), "deu");
        assert_eq!(model.detect("我明天去北京。"), "cmn");
        assert_eq!(model.detect(""), UNDETERMINED);
        assert_eq!(model.detect("   "), UNDETERMINED);
        assert_eq!(model.detect("12:30 👍 !!"), UNDETERMINED);
        assert_eq!(model.rank("2026"), []);
    }

    #[test]
    fn only_limits_the_answer_and_refuses_unknown_codes() {
        let text = "Дякую, все працює добре.";
        let among = Model::new().only(["eng", "rus"]).unwrap();
        assert_eq!(among.detect(text), "rus");
        assert!(among.rank(text).iter().all(|(code, _)| ["eng", "rus"].contains(code)));
        assert_eq!(
            Model::new().only(["eng", "xyz", "sco"]).unwrap_err(),
            UnknownLanguages(vec!["xyz".into(), "sco".into()])
        );
        assert_eq!(
            Model::new()
                .only(Vec::<String>::new())
                .unwrap()
                .rank("hello there")
                .len(),
            212
        );
    }

    #[test]
    fn ignore_answers_the_next_language_the_model_considered() {
        // The model spreads this sentence over Bosnian, Slovenian and Serbian (Croatian next); ignoring the first
        // leaves the second, at the model's own probability.
        let text = "Hvala, vidimo se sutra.";
        let full = Model::new().top(text, 3);
        assert_eq!(
            full.iter().map(|(code, _)| *code).collect::<Vec<_>>(),
            ["bos", "slv", "srp"]
        );
        let model = Model::new().ignore(["bos", "sco"]);
        assert_eq!(model.detect(text), "slv");
        assert_eq!(model.top(text, 2), full[1..]);
        assert!(model.rank(text).iter().all(|(code, _)| *code != "bos"));
    }

    #[test]
    fn ignoring_the_language_a_text_is_in_answers_undetermined() {
        // The model gives every language but Ukrainian next to nothing here: the best other one is noise.
        let text = "Дякую, все працює добре.";
        let model = Model::new().ignore(["ukr"]);
        assert!(Model::new().top(text, 2)[1].1 < IGNORED_FIRST_FLOOR);
        assert_eq!(model.detect(text), UNDETERMINED);
        assert_eq!(model.rank(text), []);
        // A language that is not the first answer leaves the answer as it was.
        assert_eq!(Model::new().ignore(["rus"]).detect(text), "ukr");
    }

    #[test]
    fn ignoring_the_language_a_writing_means_answers_undetermined() {
        // Kana is Japanese with certainty, so nothing else is left to answer.
        assert_eq!(Model::new().detect("ありがとう"), "jpn");
        assert_eq!(Model::new().ignore(["jpn"]).detect("ありがとう"), UNDETERMINED);
        // Han-only text is ranked among the Han-script languages; here Mandarin takes nearly all of it.
        let han = "我明天去北京。";
        assert!(Model::new().top(han, 2)[1].1 < IGNORED_FIRST_FLOOR);
        assert_eq!(Model::new().ignore(["cmn"]).detect(han), UNDETERMINED);
    }

    #[test]
    fn ignore_composes_with_only_in_either_order() {
        let text = "Hvala, vidimo se sutra.";
        let one = Model::new().only(["hrv", "srp", "eng"]).unwrap().ignore(["hrv"]);
        let other = Model::new().ignore(["hrv"]).only(["hrv", "srp", "eng"]).unwrap();
        assert_eq!(one.detect(text), "srp");
        assert_eq!(one.rank(text), other.rank(text));
        assert!(one.rank(text).iter().all(|(code, _)| ["srp", "eng"].contains(code)));
        let nothing = Model::new().ignore(Model::languages());
        assert_eq!(nothing.detect(text), UNDETERMINED);
        assert_eq!(nothing.rank(text), []);
    }

    #[test]
    fn min_length_counts_utf16_units() {
        let model = Model::new().min_length(5);
        assert_eq!(model.detect("Hey!"), UNDETERMINED);
        assert_ne!(model.detect("Hello"), UNDETERMINED);
    }

    #[test]
    fn rank_is_most_probable_first_and_top_is_its_start() {
        let text = "Das ist ein ganz normaler deutscher Satz.";
        let model = Model::new();
        let ranked = model.rank(text);
        assert_eq!(ranked[0].0, "deu");
        assert!(ranked.windows(2).all(|w| w[0].1 >= w[1].1));
        assert_eq!(model.top(text, 3), ranked[..3]);
    }

    #[test]
    fn identify_names_a_language_only_when_it_is_more_likely_right_than_wrong() {
        let model = Model::new();
        let sure = model.identify("Das ist ein ganz normaler deutscher Satz.");
        assert_eq!((sure.lang, sure.rivals.len()), ("deu", 0));
        assert!(sure.sure > 0.95, "{sure:?}");
        // Three close relatives on one short sentence: the guesses, most probable first.
        let close = model.identify("Hvala, vidimo se sutra.");
        assert_eq!(
            (close.lang, close.rivals.as_slice()),
            (UNDETERMINED, &["bos", "slv", "srp"][..])
        );
        assert!(close.sure < UNSURE_BELOW);
        // Too little text, whatever the model says.
        assert_eq!(model.top("ok", 1)[0].0, "lug");
        assert_eq!(model.identify("ok").lang, UNDETERMINED);
        // Chat interjections name no language; a chat marker (`kkkk`) only leans.
        for text in ["lol", "hmm", "ok", "hahaha", "lol 😂", "Wow!"] {
            assert_eq!(model.identify(text), Answer::NONE, "{text}");
        }
        assert_eq!(model.identify("kkkk").lang, UNDETERMINED);
        assert_eq!(model.identify("ok thanks, see you tomorrow!").lang, "eng");
        let spans = model.spans("Das Paket ist gestern angekommen, danke dir! lol");
        assert_eq!(spans.iter().map(Span::lang).collect::<Vec<_>>(), ["deu"]);
        // Two Han characters are enough.
        assert_eq!(model.identify("谢谢").lang, "cmn");
        assert_eq!(model.identify("12:30 👍"), Answer::NONE);
        // A message that is only code has no language, though the model would read the code.
        assert_eq!(model.identify("```\nprint('hello world')\n```"), Answer::NONE);
        // An emoji's variation selector is no letter: "ok ❤️" is still too little text.
        assert_eq!(model.identify("ok ❤\u{fe0f}").lang, UNDETERMINED);
        assert_eq!(model.identify(""), Answer::NONE);
        assert_eq!(Model::new().min_length(50).identify("Danke schön"), Answer::NONE);
    }

    #[test]
    fn identify_after_ignoring_scores_the_rest_among_themselves() {
        // Ukrainian ignored: the model gave every other language next to nothing, so no answer at all.
        assert_eq!(
            Model::new().ignore(["ukr"]).identify("Дякую, все працює добре."),
            Answer::NONE
        );
        // A long Croatian text the model reads as Bosnian first: Croatian answers, scored among the languages left.
        let text = "Hrvatska je država u srednjoj i jugoistočnoj Europi, na razmeđi srednje Europe i Sredozemlja.";
        let without = Model::new().ignore(["bos", "srp"]).identify(text);
        assert_eq!(without.lang, "hrv", "{without:?}");
    }

    #[test]
    fn spans_give_code_its_own_span_and_keep_lone_foreign_words_inside_their_language() {
        let model = Model::new();
        let reply = "Hier ist das Skript, das du brauchst.\n```python\nprint(\"hello world\")\nfor item in items:\n    \
                     process(item)\n```\nDanach startest du es einfach mit Python, und alles läuft.";
        let spans = model.spans(reply);
        let kinds: Vec<SpanKind> = spans.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SpanKind::Language("deu"),
                SpanKind::Code(Some("python")),
                SpanKind::Language("deu")
            ],
            "{spans:?}"
        );
        assert!(
            reply[spans[1].range.clone()].starts_with("```python") && reply[spans[1].range.clone()].ends_with("```")
        );
        assert_eq!(spans[1].lang(), UNDETERMINED);
        // Unfenced code is found by the line rule, and not without it.
        let pasted = "Warum stürzt das ab?\n\ndef f(x):\n    return x / 0\n\nIch verstehe es nicht.";
        let kinds: Vec<SpanKind> = model.spans(pasted).iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SpanKind::Language("deu"),
                SpanKind::Code(None),
                SpanKind::Language("deu")
            ]
        );
        assert!(
            !Model::new()
                .code_lines(false)
                .spans(pasted)
                .iter()
                .any(|s| matches!(s.kind, SpanKind::Code(_)))
        );
        // A message that is only code: no prose, and the code reported on its own.
        let only = "def f(x):\n    return x + 1";
        assert_eq!(model.identify(only), Answer::NONE);
        assert_eq!(
            model.spans(only).iter().map(|s| s.kind).collect::<Vec<_>>(),
            [SpanKind::Code(None)]
        );
        assert_ne!(Model::new().code_lines(false).top(only, 1), []);
        let word = model.spans("Wir haben uns sehr gefreut, thanks, und kommen nächstes Jahr wieder.");
        assert_eq!(word.iter().map(Span::lang).collect::<Vec<_>>(), ["deu"]);
        assert_eq!(model.spans("   "), []);
        let none = model.spans("12:30 👍");
        assert_eq!((none[0].kind, none[0].sure), (SpanKind::Undetermined, 0.0));
        assert_eq!(none[0].lang(), UNDETERMINED);
    }

    #[test]
    fn spans_expecting_a_language_need_evidence_to_leave_it() {
        let model = Model::new();
        // One short message the model leans French on, on its own: huh? cannot tell, and with English expected its
        // first guess stays in English.
        let alone = &model.spans("Okay, merci.")[0];
        assert_eq!((alone.lang(), alone.rivals[0]), (UNDETERMINED, "fra"));
        assert_eq!(model.spans_expecting("Okay, merci.", "eng")[0].rivals[0], "eng");
        // A whole reply in another language leaves it.
        let german = model.spans_expecting("Das Paket wurde gestern verschickt und kommt morgen an.", "eng");
        assert_eq!(german[0].lang(), "deu");
        // An unknown code is no expectation.
        assert_eq!(model.spans_expecting("Okay, merci.", "xyz")[0].rivals[0], "fra");
        // Too short for min_length: one undetermined span.
        let short = Model::new().min_length(80).spans("Das Paket wurde gestern verschickt.");
        assert_eq!((short.len(), short[0].kind), (1, SpanKind::Undetermined));
        // With no cost every sentence is on its own.
        let text = "Jeg kommer i morgen. Vi ses på fredag, hvis vejret er godt.";
        assert!(Model::new().switch_cost(0.0).spans(text).len() >= Model::new().spans(text).len());
    }

    /// An example: a German request to review Python a French speaker wrote, and a reply whose comments
    /// are German while its names stay French.
    const REQUEST: &str = "Kannst du bitte diesen Code reviewen? Ein Kollege aus Lyon hat ihn geschrieben, mir kommt die Schleife komisch vor:\n\ndef calculer_moyenne(notes):\n    # On ignore les notes vides, elles ne comptent pas dans la moyenne\n    total = 0\n    nombre = 0\n    for note in notes:\n        if note is None:\n            continue\n        total += note\n        nombre += 1\n    return total / nombre  # attention si la liste est vide\n\nWas passiert, wenn die Liste leer ist?";

    #[test]
    fn code_spans_read_their_comments_and_names() {
        let model = Model::new();
        let spans = model.spans(REQUEST);
        let kinds: Vec<SpanKind> = spans.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            [
                SpanKind::Language("deu"),
                SpanKind::Code(Some("python")),
                SpanKind::Language("deu")
            ],
            "{spans:?}"
        );
        let text = spans[1].code_text.as_ref().expect("a code span's text");
        assert_eq!(text.comments.as_ref().map(|a| a.lang), Some("fra"), "{text:?}");
        // Too few name words to name their language.
        assert_eq!(text.names, None);
        assert!(spans[0].code_text.is_none());
        // Comments under 40 characters name no language unless the writing decides.
        let short = model.spans("Hier:\n```python\nx = 1  # Wert setzen\n```");
        let comments = short[1]
            .code_text
            .as_ref()
            .and_then(|t| t.comments.clone())
            .expect("comments");
        assert_eq!(comments.lang, UNDETERMINED);
        let japanese = model.spans("Hier:\n```python\nx = 1  # 値を設定する\n```");
        let comments = japanese[1]
            .code_text
            .as_ref()
            .and_then(|t| t.comments.clone())
            .expect("comments");
        assert_eq!(comments.lang, "jpn");
        // A block with many French names: their language, provisional.
        let names = "```js\nfunction calculerMoyenne(listeDesNotes) {\n  let sommeTotale = 0;\n  let nombreDeNotes = 0;\n  for (const noteCourante of listeDesNotes) {\n    sommeTotale += noteCourante;\n    nombreDeNotes += 1;\n  }\n  const moyenneGenerale = sommeTotale / nombreDeNotes;\n  return arrondirResultat(moyenneGenerale);\n}\n```";
        let read = model.spans(names);
        let names = read[0].code_text.as_ref().and_then(|t| t.names.clone()).expect("names");
        assert_eq!(names.lang, "fra", "{names:?}");
        // HTML's comments are read as comments, fenced or not.
        let html = "<!-- La barre de navigation reste en haut de la page pendant le défilement -->\n<nav class=\"menu\">\n  <a href=\"https://example.com/\">Accueil</a>\n</nav>";
        for piece in [format!("```html\n{html}\n```"), html.to_owned()] {
            let comments = model.read_code(&piece).comments.expect("comments");
            assert_eq!(comments.lang, "fra", "{piece}: {comments:?}");
        }
        // In a message the table names the unfenced piece some C-like language; it is still read as markup.
        let comments = model
            .code_text_of(html, SpanKind::Code(Some("javascript")))
            .comments
            .expect("comments");
        assert_eq!(comments.lang, "fra", "{comments:?}");
    }

    #[test]
    fn a_layer_turned_off_is_not_run() {
        use crate::runs::{CODE_LANGUAGE, CODE_TEXT, LINE_RULE, of};
        let text = "Hier ist der Code:\n```python\nprint(1)\n```\nUnd so:\nx = f(1);\ny = g(x);";
        let off = Model::new().code_lines(false).code_language(false).code_text(false);
        let (rule, language, read) = (of(&LINE_RULE), of(&CODE_LANGUAGE), of(&CODE_TEXT));
        let _ = off.identify(text);
        let spans = off.spans(text);
        assert_eq!(
            (of(&LINE_RULE), of(&CODE_LANGUAGE), of(&CODE_TEXT)),
            (rule, language, read)
        );
        assert!(spans.iter().all(|s| s.code_text.is_none()));
        assert!(spans.iter().all(|s| !matches!(s.kind, SpanKind::Code(Some(_)))));
        let on = Model::new();
        let spans = on.spans(text);
        assert!(of(&LINE_RULE) > rule && of(&CODE_LANGUAGE) > language && of(&CODE_TEXT) > read);
        assert!(spans.iter().any(|s| s.kind == SpanKind::Code(Some("python"))));
        // Reading comments runs the language table for its syntax, but reports no language.
        let reading = Model::new().code_language(false);
        let (language, read) = (of(&CODE_LANGUAGE), of(&CODE_TEXT));
        let spans = reading.spans(text);
        assert_eq!(of(&CODE_LANGUAGE), language);
        assert!(of(&CODE_TEXT) > read);
        assert!(spans.iter().all(|s| !matches!(s.kind, SpanKind::Code(Some(_)))));
        // A log's URL opens no comment: logs, traces and paths are not read.
        let log = "Was heißt das?\n2024-05-01 12:00:01 ERROR GET https://api.example.com/v1/benutzer/liste failed\n2024-05-01 12:00:02 ERROR GET https://api.example.com/v1/benutzer/liste failed";
        let spans = on.spans(log);
        assert_eq!(spans[1].kind, SpanKind::Data(DataKind::Log));
        assert_eq!(spans[1].code_text, None);
        // Naming a language and reading comments are for spans: identify runs neither.
        let (language, read) = (of(&CODE_LANGUAGE), of(&CODE_TEXT));
        let _ = on.identify(text);
        assert_eq!((of(&CODE_LANGUAGE), of(&CODE_TEXT)), (language, read));
    }

    #[test]
    fn chat_markers_lean_and_never_decide_alone() {
        let (on, off) = (Model::new(), Model::new().chat_markers(false));
        let lean = on.identify("kkkkkk");
        assert_eq!(
            (lean.lang, lean.sure, lean.rivals),
            (UNDETERMINED, LEAN_SURE, vec!["por"])
        );
        assert_eq!(on.identify("vc?").rivals, ["por"]);
        let spans = on.spans("kkkkkk");
        assert_eq!(
            (spans[0].kind, spans[0].rivals.as_slice()),
            (SpanKind::Undetermined, &["por"][..])
        );
        assert_eq!(off.spans("kkkkkk")[0].rivals, Vec::<&str>::new());
        // Too little text leans in neither; a code comment of markers is read as without them.
        let short = Model::new().min_length(20);
        assert_eq!(short.identify("kkkkkk"), Answer::NONE);
        assert_eq!(short.spans("kkkkkk")[0].rivals, Vec::<&str>::new());
        assert_eq!(on.read_code("# kkkkkk\nx = 1"), off.read_code("# kkkkkk\nx = 1"));
        assert_eq!(on.identify("555").rivals, ["tha"]);
        assert_eq!(off.identify("kkkkkk"), Answer::NONE);
        assert_eq!(off.identify("555"), Answer::NONE);
        // Global chat words lean nowhere; a marker's language the model may not answer is no guess.
        assert_eq!(on.identify("lol xD"), Answer::NONE);
        assert_eq!(
            Model::new().only(["eng", "deu"]).unwrap().identify("kkkk"),
            Answer::NONE
        );
        assert_eq!(Model::new().ignore(["por"]).identify("kkkk"), Answer::NONE);
        // Hangul decides by itself.
        assert_eq!(on.identify("ㅋㅋㅋ"), off.identify("ㅋㅋㅋ"));
        // A marker in a sentence changes nothing: the words decide.
        for text in [
            "kkkk que isso mano",
            "jajaja no mames",
            "mdr t'es sérieux",
            "nem sei pq",
        ] {
            assert_eq!(on.identify(text), off.identify(text), "{text}");
            assert_eq!(on.spans(text), off.spans(text), "{text}");
        }
    }

    #[test]
    fn chat_markers_change_nothing_without_a_marker_and_cost_nothing_off() {
        use crate::runs::{MARKERS, of};
        let (on, off) = (Model::new(), Model::new().chat_markers(false));
        let texts = [
            "Ich habe das Paket gestern abgeschickt. It should arrive by Friday at the latest.",
            "Você pode me ajudar com isso?",
            "¿Por qué no viniste ayer?",
            "Hvala, vidimo se sutra.",
            "ok",
        ];
        for text in texts {
            assert_eq!(on.identify(text), off.identify(text), "{text}");
            assert_eq!(on.spans(text), off.spans(text), "{text}");
        }
        let before = of(&MARKERS);
        for text in texts.iter().chain(&["kkkk que isso mano", "kkkkkk"]) {
            let _ = off.identify(text);
            let _ = off.spans(text);
        }
        assert_eq!(of(&MARKERS), before);
        let _ = on.identify("kkkk que isso mano");
        assert!(of(&MARKERS) > before);
    }

    #[test]
    fn one_model_serves_every_thread() {
        fn shared<T: Send + Sync>() {}
        shared::<Model>();
    }
}
