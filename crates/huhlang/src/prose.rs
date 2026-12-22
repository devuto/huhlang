//! The prose of a chat message: what is left once code, links, addresses and markdown syntax are taken out.
//! None of those are in the language a reader would name: a Python block in a French answer is not French, and
//! `**`, `#` or a URL only add letter pieces that pull the answer towards English.

use std::borrow::Cow;

use crate::code::{LineKind, Shape, word_shape};

/// Bytes that can start something [`prose`] removes; a text with none of them is returned as it is, unread.
fn may_hold_markup(text: &str) -> bool {
    text.bytes().any(|b| {
        matches!(
            b,
            b'`' | b'*' | b'_' | b'~' | b'#' | b'>' | b'|' | b'[' | b'@' | b'/' | b'-' | b'+'
        )
    }) || text.contains("www.")
        || text.lines().any(numbered_item)
}

/// `1. ` or `12) ` at the start of a line, after spaces.
fn numbered_item(line: &str) -> bool {
    let line = line.trim_start();
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && matches!(line.as_bytes().get(digits..digits + 2), Some(b". " | b") "))
}

/// Whether a word is a link or an e-mail address.
pub(crate) fn is_address(word: &str) -> bool {
    let word = word.trim_matches(|c: char| matches!(c, '(' | ')' | '<' | '>' | '"' | '\'' | ',' | '.' | ';' | ':'));
    word.contains("://")
        || word.starts_with("www.")
        || word
            .split_once('@')
            .is_some_and(|(user, host)| !user.is_empty() && host.contains('.') && !host.starts_with('.'))
}

/// The line without its block markers: headings, quotes, list bullets and numbers, table pipes.
fn without_line_markers(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        let before = rest;
        rest = rest.trim_start_matches(['#', '>']).trim_start();
        if let Some(r) = rest
            .strip_prefix("- ")
            .or_else(|| rest.strip_prefix("* "))
            .or_else(|| rest.strip_prefix("+ "))
        {
            rest = r.trim_start();
        }
        if numbered_item(rest) {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            rest = rest[digits + 2..].trim_start();
        }
        if rest == before {
            return rest;
        }
    }
}

/// The line with every backtick between two letters turned into an apostrophe.
fn apostrophes(line: &str) -> Cow<'_, str> {
    let chars: Vec<char> = line.chars().collect();
    let between =
        |i: usize| i > 0 && chars[i - 1].is_alphabetic() && chars.get(i + 1).is_some_and(|c| c.is_alphabetic());
    if !(0..chars.len()).any(|i| chars[i] == '`' && between(i)) {
        return Cow::Borrowed(line);
    }
    let out: String = (0..chars.len())
        .map(|i| if chars[i] == '`' && between(i) { '\'' } else { chars[i] })
        .collect();
    Cow::Owned(out)
}

/// `text` without code and data, inline code, links, e-mail addresses and markdown syntax (headings, quotes,
/// list markers, emphasis, table pipes and rules; a link `[words](url)` keeps its words). Line breaks become
/// spaces. Code is what is fenced or between backticks, and what the line rule finds ([`crate::DataKind`]): code and data on lines of their own, and words inside a sentence
/// shaped like code (`fetchData()`, `a->b`, `/usr/bin`; `snake_case` and `camelCase` only in a message with code
/// lines). When nothing is left of a message that held code, the prose is empty: the message has none.
#[must_use]
pub fn prose(text: &str) -> Cow<'_, str> {
    read(text, true)
}

/// [`prose`], with the line rule on or off. Off, only fences and backticks mark code, and a message that is all
/// code is returned as it is.
pub(crate) fn read(text: &str, rule: bool) -> Cow<'_, str> {
    if !rule && !may_hold_markup(text) {
        return Cow::Borrowed(text);
    }
    // Without markup or a byte code needs, the text is its own prose, unread.
    if rule && !may_hold_markup(text) && !crate::code::may_hold_code(text) {
        return Cow::Borrowed(text);
    }
    let lines = crate::code::lines(text, rule);
    let code_lines = rule
        && lines
            .iter()
            .any(|l| matches!(l.kind, LineKind::Code | LineKind::Data(_)));
    // Without markup, code lines or a code word, the text is its own prose.
    let strong_word = || may_hold_strong_word(text) && text.split_whitespace().any(|w| word_shape(w) == Shape::Strong);
    if !(code_lines || may_hold_markup(text) || rule && strong_word()) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut removed = code_lines || lines.iter().any(|l| l.kind == LineKind::Fenced);
    for line in &lines {
        if line.kind != LineKind::Prose {
            continue;
        }
        let line = &text[line.range.clone()];
        let line = line.strip_suffix('\n').unwrap_or(line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let line = without_line_markers(line);
        // A table rule (`|---|:--:|`) or a horizontal rule (`---`, `***`) holds no words.
        if !line.is_empty()
            && line
                .chars()
                .all(|c| matches!(c, '-' | '|' | ':' | '*' | '_' | '=' | ' '))
        {
            continue;
        }
        // Every other piece between backticks is inline code; after an unclosed backtick the rest of the line is
        // taken as code too.
        // A backtick between two letters is an apostrophe (Uzbek writes `o`zbek`), not code.
        let line = apostrophes(line);
        let mut kept = String::with_capacity(line.len());
        for piece in line.split('`').step_by(2) {
            kept.push_str(piece);
            kept.push(' ');
        }
        // `[words](url)` keeps its words; the url goes with the addresses below.
        let kept = kept.replace("](", "] (");
        for word in kept.split_whitespace() {
            if is_address(word) {
                continue;
            }
            // Without code lines only a strong code word goes, and it holds one of these bytes.
            if rule && (code_lines || may_hold_strong_word(word)) {
                let shape = word_shape(word);
                if shape == Shape::Strong || shape == Shape::Weak && code_lines {
                    removed = true;
                    continue;
                }
                // What a code fragment leaves behind: `{`, `},`, `)`.
                if removed
                    && word
                        .chars()
                        .all(|c| matches!(c, '{' | '}' | '(' | ')' | '[' | ']' | ',' | ';'))
                {
                    continue;
                }
            }
            let word = word.trim_matches(|c: char| matches!(c, '*' | '_' | '~' | '[' | ']' | '|' | '#'));
            if word.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
    }
    if out.chars().any(char::is_alphabetic) {
        Cow::Owned(out)
    } else if rule && removed {
        Cow::Borrowed("")
    } else {
        Cow::Borrowed(text)
    }
}

/// Chat interjections people write in every language, with letters repeated once at most (`hmmm` is `hm`): they
/// name no language, but the model, trained on sentences, reads `lol` as Uzbek and `hmm` as Vietnamese at about
/// 0.67.
const INTERJECTIONS: [&str; 32] = [
    "ok", "okay", "oky", "k", "lol", "lmao", "lmfao", "rofl", "xd", "omg", "wow", "wtf", "hm", "mhm", "uh", "uhm",
    "um", "eh", "ehm", "äh", "ähm", "öh", "ah", "aha", "oh", "oho", "ugh", "meh", "huh", "yay", "gg", "ha",
];

/// Whether every word of `prose` with a letter is a chat interjection (`lol`, `hmm`, `ok`, `hahaha`, `xD`), so
/// the text names no language. A text with no letter is not.
#[must_use]
pub(crate) fn interjections_only(prose: &str) -> bool {
    let mut any = false;
    for word in prose.split_whitespace() {
        if !word.chars().any(char::is_alphabetic) {
            continue;
        }
        let mut collapsed = String::with_capacity(word.len());
        for c in word.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase) {
            if !collapsed.ends_with(c) {
                collapsed.push(c);
            }
        }
        // Laughter: `haha`, `hehe`, `hihi`, `jaja`, `kkkk` (collapsed to `k`).
        let laughter = collapsed.len() >= 4
            && collapsed.len().is_multiple_of(2)
            && ["ha", "he", "hi", "ja", "je", "ji"]
                .iter()
                .any(|unit| collapsed.as_bytes().chunks(2).all(|c| c == unit.as_bytes()));
        if !laughter && !INTERJECTIONS.contains(&collapsed.as_str()) {
            return false;
        }
        any = true;
    }
    any
}

/// Bytes a word must hold to be a [`Shape::Strong`] code word; a text with none of them holds no such word.
fn may_hold_strong_word(text: &str) -> bool {
    text.bytes().any(|b| {
        matches!(
            b,
            b'(' | b'{' | b'}' | b'[' | b'=' | b'$' | b'<' | b';' | b':' | b'\\' | b'/' | b'&' | b'|'
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{prose, read};

    #[test]
    fn plain_text_is_not_copied() {
        let text = "Je pense que c'est une bonne idée.";
        assert!(matches!(prose(text), std::borrow::Cow::Borrowed(t) if t == text));
    }

    #[test]
    fn code_blocks_and_inline_code_go() {
        let text = "Voici le code :\n\n```python\nprint(\"hello world\")\n```\n\nEnsuite lance `python main.py` dans le terminal.";
        assert_eq!(prose(text), "Voici le code : Ensuite lance dans le terminal.");
    }

    #[test]
    fn links_and_addresses_go_but_link_words_stay() {
        assert_eq!(
            prose("Veja [a documentação oficial](https://example.org/docs) ou escreva para ajuda@example.com."),
            "Veja a documentação oficial ou escreva para"
        );
        assert_eq!(prose("Mira www.example.org, és útil."), "Mira és útil.");
    }

    #[test]
    fn markdown_syntax_goes() {
        let text =
            "## Passos\n\n1. **Obre** el fitxer\n2. Desa'l\n- un _punt_\n> una cita\n\n| a | b |\n|---|---|\n| c | d |";
        assert_eq!(prose(text), "Passos Obre el fitxer Desa'l un punt una cita a b c d");
    }

    #[test]
    fn a_message_that_is_all_code_has_no_prose() {
        let text = "```\nfn main() {}\n```";
        assert_eq!(prose(text), "");
        assert_eq!(prose("def f(x):\n    return x + 1"), "");
        // Without the line rule it is kept whole.
        assert_eq!(read(text, false), text);
        // A message with no code is never emptied.
        assert_eq!(prose("https://example.org"), "https://example.org");
    }

    #[test]
    fn a_list_next_to_a_command_stays_prose() {
        let text = "Mach das so:\nnpm install --save lodash\n* Danach den Server neu starten, bitte\n* Dann die Seite im Browser neu laden";
        assert_eq!(
            prose(text),
            "Mach das so: Danach den Server neu starten, bitte Dann die Seite im Browser neu laden"
        );
    }

    #[test]
    fn without_the_line_rule_fences_read_as_in_0_3_0() {
        // Any marker closes a fence, and a fence on one line inside a block closes nothing.
        assert_eq!(
            read("Hier:\n```\ncode\n~~~\nDas ist Prosa danach, wirklich.", false),
            "Hier: Das ist Prosa danach, wirklich."
        );
        assert_eq!(
            read("Hier:\n```\nx\n```y```\nDas ist Prosa danach, wirklich.", false),
            "Hier:"
        );
    }

    #[test]
    fn code_lines_and_code_words_go() {
        let text = "Warum stürzt das ab?\n\ndef f(x):\n    return x / 0\n\nIch verstehe es nicht.";
        assert_eq!(prose(text), "Warum stürzt das ab? Ich verstehe es nicht.");
        assert_eq!(
            prose("should useEffect(() => { fetchData() }, []) run twice in dev mode?"),
            "should run twice in dev mode?"
        );
        // `snake_case` goes only in a message with code lines; on its own it may be a name in prose.
        assert_eq!(prose("Was macht nombre_total hier?"), "Was macht nombre_total hier?");
    }

    #[test]
    fn a_text_with_no_code_reads_as_before() {
        for text in [
            "Je pense que c'est une bonne idée.",
            "Formula:\n```F = dQ/dt```\nLa carica scorre.",
            "Check (see the docs): it works, and/or not.",
            "## Passos\n\n1. **Obre** el fitxer",
            // Shapes of sentence lines the rule once took for code (written for this test): a time with a colon or
            // a semicolon, a romanised name in brackets, a bracket inside a word, an HTML entity, slashes between
            // words, a bracket glued to a word, year ranges, song-part labels.
            "Just after 10:00,",
            "Um 11:20,",
            "Saa 11;29, tulifika sokoni kwa basi.",
            "마리오 주니어(Mario Jr.)는",
            "ⴰⵣⵓⵍ ⵍ<ⴰⵎⴷⴷⴰⴽⴽⵍ,",
            "&quot;नई किताब&quot; के बारे में",
            "研究人员表示，这种方法可以帮助农村/偏远地区的学校更早发现问题。在这些农村/偏远地区，学生的阅读成绩可能只有城市的一半。",
            "E a kaya o Ana Lima, mai KAHU Radio( Morning Stories’ home station)",
            "Ana Lima (1980-2003)\nPau Serra (2003-2006)",
            "(Verse 1)\n很久以前，满天星光\n(Chorus)\n我们一起航向前方",
            // Notes, warnings, tickers, citations and pronouns that read as prose.
            "btw: bin gleich da\nps: hab dich lieb\nalso: bring brot mit",
            "termin: morgen\nort: bei mir\nthema: planung\nessen: pizza",
            "WARNING: Das ist nur ein Test, bitte nicht löschen",
            "ERROR: die Seite lädt nicht mehr bei mir",
            "Geöffnet Mo/Di/Mi von 9 bis 18 Uhr, he/him/his",
            "Der $BTC steigt, sagt Wikipedia[1].",
            "Am Ende: Danke!\n-- Anna",
            "Τσάι θες;",
            // Tatoeba sentence 10528535 by Both (https://tatoeba.org/en/sentences/show/10528535), licensed CC BY 2.0 FR
            // (https://creativecommons.org/licenses/by/2.0/fr/): a word that starts with a slash, in Nuer prose.
            "Töm /cɛ mɛrɛ ŋäth.",
        ] {
            assert_eq!(prose(text), read(text, false), "{text:?}");
        }
    }

    #[test]
    fn a_fence_on_one_line_is_code_on_that_line_only() {
        assert_eq!(
            prose("Formula:\n```F = dQ/dt```\nLa carica scorre."),
            "Formula: La carica scorre."
        );
    }

    #[test]
    fn a_backtick_between_letters_is_an_apostrophe() {
        assert_eq!(prose("O`zbek tili `code` g`alaba"), "O'zbek tili g'alaba");
    }

    #[test]
    fn hyphens_and_plus_signs_in_words_stay() {
        assert_eq!(
            prose("C'est un état-major, 2 + 2 = 4."),
            "C'est un état-major, 2 + 2 = 4."
        );
    }
}
