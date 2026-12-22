//! Chat markers: the laughter and short forms people write in casual chat in one language more than in others
//! (`kkkk` in Brazilian Portuguese, `jajaja` in Spanish, `mdr` in French). A marker is a hint, never proof:
//! markers are borrowed (Spanish chats write `kkkk` too) and some are other words elsewhere (`vc`, venture
//! capital; Polish `jaja`, eggs). So only a message of markers alone gets a lean, never a language; in a
//! sentence the words decide (a weight on the model's answers in sentences was measured and dropped).

/// One marker: the language it leans to and how it is written.
struct Marker {
    lang: &'static str,
    form: Form,
}

/// How a marker is written, matched on a word in lowercase with its leading and trailing punctuation taken off.
enum Form {
    /// The word is this unit `n` or more times (`rsrs`, `rsrsrs`), maybe with the unit's first character once
    /// more at the end (`хахах`).
    Repeated(&'static str, usize),
    /// The word is this character `n` or more times (`kkkk`, `ㅋㅋ`).
    Run(char, usize),
    /// The word is this, with its last character repeated any number of times (`mdr`, `mdrrr`).
    Word(&'static str),
    /// Digits: this, with its last digit repeated any number of times (`555` in Thai chat; `233` in Chinese).
    Digits(&'static str, char),
}

/// The list, curated by hand. Each entry's comment names the English Wiktionary entry that describes the use,
/// checked on 12 Dec 2026, and what else the same spelling is. Arabic `هههه` is not in it: no entry documents it,
/// and Persian and Urdu chat write the same letters. Nor is Spanish `q`: Wiktionary has it as Portuguese chat
/// slang as much, and on a chat test set it fired on English `Q:` and `A:` lines.
const MARKERS: &[Marker] = &[
    // "kkk": Portuguese, originally Brazil, laughter (kk, kkkk, ...); also used in other languages' chats.
    m("por", Form::Run('k', 4)),
    // "rs": Portuguese, chiefly Brazil, short for risos (rsrs, rsrsrs).
    m("por", Form::Repeated("rs", 2)),
    // "vc": Portuguese texting, short for você. Also venture capital, and Visual C++.
    m("por", Form::Word("vc")),
    // "pq": Brazilian Portuguese, short for por que / porque; Catalan and Spanish too.
    m("por", Form::Word("pq")),
    // "tb": Portuguese texting, short for também; Spanish (también) and Catalan (també) too, and terabytes.
    m("por", Form::Word("tb")),
    // "jajaja": Spanish laughter. Three times at least: `jaja` alone is German, Dutch or Scandinavian "yes yes",
    // and Polish jaja is eggs.
    m("spa", Form::Repeated("ja", 3)),
    // "jsjs": Spanish, category Laughter.
    m("spa", Form::Repeated("js", 2)),
    // "xq": Spanish texting, short for por qué / porque.
    m("spa", Form::Word("xq")),
    // "tmb": Spanish texting, short for también; Portuguese also (também, sense under verification).
    m("spa", Form::Word("tmb")),
    // "mdr": French, initialism of mort de rire; Esperanto too (multe da ridoj).
    m("fra", Form::Word("mdr")),
    // "ptdr": French, initialism of pété de rire.
    m("fra", Form::Word("ptdr")),
    // "хаха": Russian laughter; Wiktionary also files Ukrainian laughter slang, and Serbian and Bulgarian write it.
    m("rus", Form::Repeated("ха", 2)),
    // "wkwkwk": Indonesian texting laughter.
    m("ind", Form::Repeated("wk", 2)),
    // "ㅋ": Korean internet slang, repeated for laughter.
    m("kor", Form::Run('ㅋ', 2)),
    // "w": Japanese internet slang, short for (笑), often repeated; Chinese internet slang too.
    m("jpn", Form::Run('w', 3)),
    m("jpn", Form::Run('ｗ', 3)),
    // "555": Thai internet slang, laughter (five is "ha"); in Chinese internet slang it is crying (嗚嗚嗚).
    m("tha", Form::Digits("555", '5')),
    m("tha", Form::Digits("๕๕๕", '๕')),
    // "233": Mainland Chinese internet slang, laughter.
    m("cmn", Form::Digits("233", '3')),
];

const fn m(lang: &'static str, form: Form) -> Marker {
    Marker { lang, form }
}

/// How sure a lean is: what [`crate::Answer::sure`] says for a message of markers alone. Under
/// [`crate::UNSURE_BELOW`] by rule, not measured: markers are borrowed, so they never make an answer on their own.
pub const LEAN_SURE: f32 = 0.3;

/// The word as markers are matched: lowercase, without leading and trailing characters that are neither letters
/// nor digits.
fn bare_word(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn is_form(form: &Form, word: &str) -> bool {
    match *form {
        Form::Run(c, n) => word.chars().count() >= n && word.chars().all(|x| x == c),
        Form::Repeated(unit, n) => {
            let first = unit.chars().next().unwrap_or_default();
            let body = word
                .strip_suffix(first)
                .filter(|b| b.len() >= n * unit.len())
                .unwrap_or(word);
            body.len() >= n * unit.len()
                && body.len().is_multiple_of(unit.len())
                && body.as_bytes().chunks(unit.len()).all(|c| c == unit.as_bytes())
        }
        Form::Word(w) => {
            let last = w.chars().last().unwrap_or_default();
            word.strip_prefix(w).is_some_and(|rest| rest.chars().all(|c| c == last))
        }
        Form::Digits(start, repeat) => word
            .strip_prefix(start)
            .is_some_and(|rest| rest.chars().all(|c| c == repeat)),
    }
}

/// Whether a word could be a marker: its first letter or digit is one a marker starts with. Most words are not,
/// and this spares them the lowercase copy.
fn may_be_marker(word: &str) -> bool {
    word.chars()
        .find(|c| c.is_alphanumeric())
        .is_some_and(|c| "kKrRvVpPtTjJxXmMхХwWｗㅋ52๕".contains(c))
}

/// The marker language of one word, if any.
fn word_lean(word: &str) -> Option<&'static str> {
    if !may_be_marker(word) {
        return None;
    }
    let word = bare_word(word);
    MARKERS.iter().find(|m| is_form(&m.form, &word)).map(|m| m.lang)
}

/// For a message of chat markers alone (with global chat words such as `lol` or `ok` beside them), the languages
/// its markers lean to, each once, in the order their first marker comes; empty for any other text. This is what
/// [`crate::Model::chat_markers`] reads, on a message's prose.
#[must_use]
pub fn marker_languages(text: &str) -> Vec<&'static str> {
    lean(text).unwrap_or_default()
}

/// For a message of markers alone (with global chat words such as `lol` or `ok` beside them), the languages its
/// markers lean to; `None` when a word is neither or no marker names a language.
pub(crate) fn lean(prose: &str) -> Option<Vec<&'static str>> {
    #[cfg(test)]
    crate::runs::count(&crate::runs::MARKERS);
    let mut out: Vec<&'static str> = Vec::new();
    for word in prose.split_whitespace() {
        if !word.chars().any(char::is_alphanumeric) {
            continue;
        }
        if let Some(lang) = word_lean(word) {
            if !out.contains(&lang) {
                out.push(lang);
            }
        } else if !crate::prose::interjections_only(word) {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::lean;

    #[test]
    fn markers_are_matched_as_written_in_chat() {
        for (text, lang) in [
            ("kkkkkk", "por"),
            ("KKKK", "por"),
            ("rsrsrs", "por"),
            ("vc?", "por"),
            ("JAJAJAJA", "spa"),
            ("¡Jajaja!", "spa"),
            ("jsjsjs", "spa"),
            ("MDRRR", "fra"),
            ("ptdr", "fra"),
            ("хахах", "rus"),
            ("wkwkwk", "ind"),
            ("ㅋㅋ", "kor"),
            ("wwwwww", "jpn"),
            ("ｗｗｗ", "jpn"),
            ("๕๕๕๕", "tha"),
            ("55555", "tha"),
            ("2333333", "cmn"),
        ] {
            assert_eq!(lean(text), Some(vec![lang]), "{text}");
        }
        assert_eq!(lean("lol kkkk jajaja"), Some(vec!["por", "spa"]));
        // Not markers: too short, a word that only starts like one, a URL.
        for text in [
            "kkk",
            "mdrx",
            "vcs",
            "pqr",
            "55",
            "23",
            "www.example.com",
            "Jaja",
            "jaja!",
        ] {
            assert_eq!(lean(text), None, "{text}");
        }
    }

    #[test]
    fn only_a_message_of_markers_alone_leans() {
        // Global chat words alone lean nowhere; a word of a sentence makes it no lean.
        assert_eq!(lean("lol xD hahaha"), None);
        assert_eq!(lean("kkkk vdd"), None);
        assert_eq!(lean("room 555"), None);
        assert_eq!(lean(""), None);
    }
}
