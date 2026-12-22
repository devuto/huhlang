//! What a code span says in a human language: its comments and string literals, and the names its authors
//! chose, split into words (`calculerMoyenne` is "calculer moyenne"). A cheap lexer per language knows each
//! one's comment and string syntax only, which is all the language of the comments and names needs.

/// The comments and strings of a piece of code as one text, and the words of its names.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Lexed {
    /// Comments and string literals, joined by line breaks.
    pub text: String,
    /// The words of the names, keywords and words of one or two letters left out, each name once, lower case,
    /// joined by spaces.
    pub names: String,
    /// How many words `names` holds.
    pub name_words: usize,
}

#[derive(Clone, Copy)]
struct Syntax {
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Python's docstrings and triple-quoted strings.
    triple_quotes: bool,
    quotes: &'static [char],
    /// `'` opens a character literal only when it closes within a few characters (Rust's `'a` is a lifetime).
    short_single_quote: bool,
    /// `#` starts a comment only at the line's start or after a space (shell's `$#`, YAML's `a#b`).
    hash_after_space: bool,
}

const C_LIKE: Syntax = Syntax {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    triple_quotes: false,
    quotes: &['"', '\''],
    short_single_quote: true,
    hash_after_space: false,
};

const HASH: Syntax = Syntax {
    line_comments: &["#"],
    block_comment: None,
    triple_quotes: false,
    quotes: &['"', '\''],
    short_single_quote: false,
    hash_after_space: true,
};

/// The syntax of `prog`; for code whose language is not known, `//`, `/* */` and `#` comments and both quotes.
fn syntax(prog: Option<&str>) -> Syntax {
    match prog {
        Some("typescript" | "javascript") => Syntax {
            quotes: &['"', '\'', '`'],
            short_single_quote: false,
            ..C_LIKE
        },
        Some("go") => Syntax {
            quotes: &['"', '\'', '`'],
            ..C_LIKE
        },
        Some("rust" | "java" | "c" | "cpp" | "csharp" | "kotlin" | "swift" | "scala" | "dart") => C_LIKE,
        Some("python") => Syntax {
            triple_quotes: true,
            hash_after_space: false,
            ..HASH
        },
        Some("shell" | "yaml" | "ruby" | "perl" | "powershell" | "toml" | "ini" | "dockerfile" | "makefile") => HASH,
        Some("sql") => Syntax {
            line_comments: &["--"],
            quotes: &['\''],
            short_single_quote: false,
            ..C_LIKE
        },
        // JSON: strings only.
        Some("json") => Syntax {
            line_comments: &[],
            block_comment: None,
            triple_quotes: false,
            quotes: &['"'],
            short_single_quote: false,
            hash_after_space: false,
        },
        _ => Syntax {
            line_comments: &["//", "#"],
            short_single_quote: false,
            hash_after_space: true,
            ..C_LIKE
        },
    }
}

/// Keywords and common library names of `typescript` | `javascript`, sorted.
const JS: &[&str] = &[
    "Array",
    "JSON",
    "Math",
    "Object",
    "Promise",
    "any",
    "as",
    "async",
    "await",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "console",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "document",
    "else",
    "enum",
    "export",
    "exports",
    "extends",
    "false",
    "filter",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "length",
    "let",
    "log",
    "map",
    "module",
    "never",
    "new",
    "null",
    "number",
    "of",
    "private",
    "protected",
    "public",
    "push",
    "readonly",
    "require",
    "return",
    "set",
    "static",
    "string",
    "super",
    "switch",
    "then",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "unknown",
    "var",
    "void",
    "while",
    "window",
];

/// Keywords and common library names of `python`, sorted.
const PYTHON: &[&str] = &[
    "False",
    "None",
    "True",
    "and",
    "append",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "class",
    "continue",
    "def",
    "del",
    "dict",
    "elif",
    "else",
    "except",
    "finally",
    "float",
    "for",
    "from",
    "global",
    "if",
    "import",
    "in",
    "init",
    "int",
    "is",
    "isinstance",
    "lambda",
    "len",
    "list",
    "main",
    "name",
    "nonlocal",
    "not",
    "np",
    "open",
    "or",
    "pass",
    "print",
    "raise",
    "range",
    "return",
    "self",
    "set",
    "str",
    "super",
    "try",
    "tuple",
    "while",
    "with",
    "yield",
];

/// Keywords and common library names of `rust`, sorted.
const RUST: &[&str] = &[
    "Box", "Clone", "Debug", "Err", "None", "Ok", "Option", "Result", "Self", "Some", "String", "Vec", "as", "async",
    "await", "bool", "break", "clone", "const", "continue", "crate", "derive", "dyn", "else", "enum", "f32", "f64",
    "false", "fn", "for", "format", "from", "i32", "i64", "if", "impl", "in", "into", "iter", "let", "loop", "match",
    "mod", "move", "mut", "new", "println", "pub", "ref", "return", "self", "static", "std", "str", "struct", "super",
    "trait", "true", "type", "u16", "u32", "u64", "u8", "unsafe", "unwrap", "use", "usize", "where", "while",
];

/// Keywords and common library names of `java`, sorted.
const JAVA: &[&str] = &[
    "ArrayList",
    "HashMap",
    "Integer",
    "List",
    "Map",
    "Object",
    "Override",
    "String",
    "System",
    "abstract",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "continue",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "new",
    "null",
    "out",
    "package",
    "println",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "throws",
    "true",
    "try",
    "var",
    "void",
    "while",
];

/// Keywords and common library names of `c` | `cpp`, sorted.
const C_FAMILY: &[&str] = &[
    "NULL",
    "auto",
    "bool",
    "break",
    "case",
    "char",
    "class",
    "const",
    "continue",
    "cout",
    "default",
    "define",
    "delete",
    "do",
    "double",
    "else",
    "endif",
    "endl",
    "enum",
    "extern",
    "false",
    "float",
    "for",
    "free",
    "goto",
    "if",
    "ifdef",
    "ifndef",
    "include",
    "inline",
    "int",
    "long",
    "malloc",
    "namespace",
    "new",
    "nullptr",
    "override",
    "printf",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "signed",
    "size_t",
    "sizeof",
    "static",
    "std",
    "string",
    "struct",
    "switch",
    "template",
    "this",
    "true",
    "typedef",
    "typename",
    "uint32_t",
    "uint8_t",
    "union",
    "unsigned",
    "using",
    "vector",
    "virtual",
    "void",
    "while",
];

/// Keywords and common library names of `go`, sorted.
const GO: &[&str] = &[
    "Errorf",
    "Printf",
    "Println",
    "append",
    "bool",
    "break",
    "byte",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "err",
    "error",
    "false",
    "fmt",
    "for",
    "func",
    "go",
    "if",
    "import",
    "int",
    "int64",
    "interface",
    "len",
    "make",
    "map",
    "new",
    "nil",
    "package",
    "range",
    "return",
    "select",
    "string",
    "struct",
    "switch",
    "true",
    "type",
    "var",
];

/// Keywords and common library names of `shell` | `command`, sorted.
const SHELL: &[&str] = &[
    "awk", "case", "cat", "cd", "cp", "do", "done", "echo", "elif", "else", "esac", "exit", "export", "false", "fi",
    "for", "function", "grep", "if", "in", "local", "ls", "mkdir", "mv", "printf", "read", "return", "rm", "sed",
    "set", "shift", "source", "sudo", "test", "then", "true", "while",
];

/// Keywords and common library names of `sql`, sorted.
const SQL: &[&str] = &[
    "ADD",
    "ALTER",
    "AND",
    "AS",
    "ASC",
    "BEGIN",
    "BOOLEAN",
    "BY",
    "CASE",
    "COMMIT",
    "CONSTRAINT",
    "COUNT",
    "CREATE",
    "DATE",
    "DEFAULT",
    "DELETE",
    "DESC",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "EXISTS",
    "FOREIGN",
    "FROM",
    "FUNCTION",
    "GROUP",
    "HAVING",
    "IN",
    "INDEX",
    "INNER",
    "INSERT",
    "INT",
    "INTEGER",
    "INTO",
    "IS",
    "JOIN",
    "KEY",
    "LEFT",
    "LIKE",
    "LIMIT",
    "NOT",
    "NULL",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "PRIMARY",
    "REFERENCES",
    "RETURN",
    "RETURNS",
    "RIGHT",
    "SELECT",
    "SERIAL",
    "SET",
    "SUM",
    "TABLE",
    "TEXT",
    "THEN",
    "TIMESTAMP",
    "UNIQUE",
    "UPDATE",
    "VALUES",
    "VARCHAR",
    "VIEW",
    "WHEN",
    "WHERE",
];

/// The keywords of `prog`, sorted for a binary search.
fn keywords(prog: &str) -> &'static [&'static str] {
    match prog {
        "typescript" | "javascript" => JS,
        "python" => PYTHON,
        "rust" => RUST,
        "java" | "csharp" | "kotlin" | "swift" | "scala" | "dart" => JAVA,
        "c" | "cpp" => C_FAMILY,
        "go" => GO,
        "shell" | "ruby" | "perl" | "powershell" => SHELL,
        "sql" => SQL,
        _ => OTHER,
    }
}

/// Every keyword list, for the test that they are sorted.
#[cfg(test)]
const CODE_KEYWORD_LISTS: [&[&str]; 9] = [JS, PYTHON, RUST, JAVA, C_FAMILY, GO, SHELL, SQL, OTHER];

/// The words every other language and data format shares, sorted.
const OTHER: &[&str] = &["false", "null", "true"];

fn is_keyword(prog: Option<&str>, word: &str) -> bool {
    let list = keywords(prog.unwrap_or_default());
    if prog == Some("sql") {
        list.binary_search(&word.to_ascii_uppercase().as_str()).is_ok()
    } else {
        list.binary_search(&word).is_ok()
    }
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || matches!(c, '\u{0300}'..='\u{036F}')
}

/// Lexes `code` as `prog` (`None`: a language not known).
pub(crate) fn lex(code: &str, prog: Option<&str>) -> Lexed {
    match prog {
        Some("html") => return lex_markup(code, false),
        Some("xml") => return lex_markup(code, true),
        _ => {}
    }
    let syn = syntax(prog);
    let chars: Vec<char> = code.chars().collect();
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, c)| chars.get(i + k) == Some(&c));
    let mut text: Vec<String> = Vec::new();
    let mut strings: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(marker) = syn.line_comments.iter().find(|m| at(i, m)) {
            let hash = marker.starts_with('#') && syn.hash_after_space;
            if !hash || i == 0 || chars[i - 1].is_whitespace() {
                let start = i + marker.chars().count();
                let end = (start..chars.len()).find(|&j| chars[j] == '\n').unwrap_or(chars.len());
                text.push(chars[start..end].iter().collect());
                i = end;
                continue;
            }
        }
        if let Some((open, close)) = syn.block_comment.filter(|(open, _)| at(i, open)) {
            let start = i + open.len();
            let end = (start..chars.len()).find(|&j| at(j, close)).unwrap_or(chars.len());
            text.push(chars[start..end].iter().collect());
            i = (end + close.len()).min(chars.len());
            continue;
        }
        if syn.triple_quotes && (at(i, "\"\"\"") || at(i, "'''")) {
            let q: String = chars[i..i + 3].iter().collect();
            let start = i + 3;
            let end = (start..chars.len()).find(|&j| at(j, &q)).unwrap_or(chars.len());
            text.push(chars[start..end].iter().collect());
            i = (end + 3).min(chars.len());
            continue;
        }
        if syn.quotes.contains(&c) {
            // A quote with no partner on its line (an apostrophe in a comment-less line, Rust's `'a`) is not a
            // string.
            let line_end = (i + 1..chars.len()).find(|&j| chars[j] == '\n').unwrap_or(chars.len());
            let close = (i + 1..chars.len())
                .find(|&j| chars[j] == c && !escaped(&chars, j) && (c == '`' || chars[j - 1] != '\n'))
                .filter(|&j| c == '`' || j < line_end);
            let close = if c == '\'' && syn.short_single_quote {
                close.filter(|&j| j - i <= 3 || chars[i + 1] == '\\')
            } else {
                close
            };
            if let Some(j) = close {
                strings.push(chars[i + 1..j].iter().collect());
                i = j + 1;
                continue;
            }
        }
        if (c.is_alphabetic() || c == '_') && (i == 0 || !in_name(chars[i - 1])) {
            let end = (i..chars.len()).find(|&j| !in_name(chars[j])).unwrap_or(chars.len());
            let word: String = chars[i..end].iter().collect();
            if !is_keyword(prog, &word) {
                names.push(word);
            }
            i = end;
            continue;
        }
        i += 1;
    }
    // In JSON a string followed by `:` is a key, which its authors named.
    if prog == Some("json") {
        let keys = json_keys(code);
        strings.retain(|s| !keys.contains(s));
        names = keys;
    }
    // In YAML the keys are the names and a value is text, quoted or not (`titel: Bericht über das Jahr`).
    if prog == Some("yaml") {
        names.clear();
        for line in code.lines() {
            let line = line.trim_start().trim_start_matches("- ");
            if line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once(':') {
                names.push(key.trim().trim_matches(['"', '\'']).to_owned());
                let value = value.split(" #").next().unwrap_or_default().trim();
                if !value.starts_with(['"', '\'']) && value.chars().any(char::is_alphabetic) {
                    strings.push(value.to_owned());
                }
            }
        }
    }
    text.extend(strings);
    let (names, name_words) = name_words(&names);
    Lexed {
        text: text.join("\n"),
        names,
        name_words,
    }
}

/// Whether code whose language is not known is markup, and which: `xml` when it opens with an XML declaration,
/// else `html` when it starts with a tag and closes one or holds a comment. The language table scores no markup,
/// so its guess for HTML is some C-like language, and a URL in the text would open a `//` comment; this is asked
/// first. PHP (`<?php`) and JSX (`onClick={...}`) are code around tags, so they are left to the table.
pub(crate) fn markup_language(code: &str) -> Option<&'static str> {
    let start = code.trim_start();
    if !start.starts_with('<') || code.contains("<?php") || code.contains("<?=") || code.contains("={") {
        return None;
    }
    if start.starts_with("<?xml") {
        return Some("xml");
    }
    (code.contains("</") || code.contains("/>") || code.contains("<!--")).then_some("html")
}

/// Whether `rest` starts a tag: a `<` followed by a letter, `/`, `!` or `?`. Any other `<` is text (`x < 5`).
fn starts_tag(rest: &str) -> bool {
    let mut chars = rest.chars();
    chars.next() == Some('<')
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || "/!?".contains(c))
}

/// Lexes HTML or XML: comments (`<!-- -->`), CDATA and the text between tags are its text. In XML the element and
/// attribute names are names, since its authors chose them (`<rechnung betrag="3">`); HTML's are the standard's,
/// so it has none. The insides of `<script>` and `<style>` are another language and not read.
fn lex_markup(code: &str, xml: bool) -> Lexed {
    let mut text: Vec<&str> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut rest = code;
    while !rest.is_empty() {
        let delimited = [("<!--", "-->"), ("<![CDATA[", "]]>")]
            .into_iter()
            .find_map(|(open, close)| rest.strip_prefix(open).map(|after| (after, close)));
        if let Some((after, close)) = delimited {
            let (inside, tail) = after.split_once(close).unwrap_or((after, ""));
            text.push(inside);
            rest = tail;
            continue;
        }
        if starts_tag(rest) {
            let after = &rest[1..];
            let end = tag_end(after);
            let tag = &after[..end];
            rest = after.get(end + 1..).unwrap_or_default();
            if tag.starts_with(['/', '?', '!']) {
                continue;
            }
            // A tag starts with a letter (`starts_tag`), so its element name is its first bytes.
            let element_end = tag
                .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .unwrap_or(tag.len());
            let element = &tag[..element_end];
            let self_closing = tag.ends_with('/');
            if !self_closing && (element.eq_ignore_ascii_case("script") || element.eq_ignore_ascii_case("style")) {
                let close = format!("</{}", element.to_ascii_lowercase());
                // `to_ascii_lowercase` changes only ASCII bytes, so an offset in the copy is one in `rest`.
                rest = rest.to_ascii_lowercase().find(&close).map_or("", |at| &rest[at..]);
                continue;
            }
            if xml {
                names.push(element.to_owned());
                names.extend(attribute_names(&tag[element_end..]));
            }
            continue;
        }
        // Text runs to the next tag; a `<` that starts none is part of it.
        let end = rest
            .char_indices()
            .skip(1)
            .find(|&(i, _)| starts_tag(&rest[i..]))
            .map_or(rest.len(), |(i, _)| i);
        text.push(&rest[..end]);
        rest = &rest[end..];
    }
    let text: Vec<&str> = text
        .into_iter()
        .map(str::trim)
        .filter(|t| t.chars().any(char::is_alphabetic))
        .collect();
    let (names, name_words) = name_words(&names);
    Lexed {
        text: text.join("\n"),
        names,
        name_words,
    }
}

/// Where a tag that starts at the beginning of `tag` ends: its `>` outside quoted attribute values, or the end.
fn tag_end(tag: &str) -> usize {
    let mut quote = None;
    for (i, c) in tag.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return i,
            _ => {}
        }
    }
    tag.len()
}

/// The attribute names of a tag after its element name: each word before an `=`, quoted values skipped.
fn attribute_names(attributes: &str) -> Vec<String> {
    let mut names = Vec::new();
    // The word being read, and the one before the last space (`name = "x"`).
    let (mut word, mut last) = (String::new(), String::new());
    let mut quote = None;
    for c in attributes.chars() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '=') => names.push(std::mem::take(if word.is_empty() { &mut last } else { &mut word })),
            (None, c) if c.is_whitespace() || c == '/' => {
                if !word.is_empty() {
                    last = std::mem::take(&mut word);
                }
            }
            (None, c) => {
                if word.is_empty() {
                    last.clear();
                }
                word.push(c);
            }
        }
    }
    names.retain(|n| !n.is_empty());
    names
}

/// Whether the character at `at` is escaped: an odd run of backslashes before it (`"C:\\"` ends its string).
fn escaped(chars: &[char], at: usize) -> bool {
    chars[..at].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1
}

/// The keys of a JSON text: strings followed by `:`, escaped quotes inside strings skipped.
fn json_keys(code: &str) -> Vec<String> {
    let chars: Vec<char> = code.chars().collect();
    let mut keys = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '"' {
            i += 1;
            continue;
        }
        let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '"' && !escaped(&chars, j)) else {
            break;
        };
        let after = chars[end + 1..].iter().find(|c| !c.is_whitespace());
        if after == Some(&':') {
            keys.push(chars[i + 1..end].iter().collect());
        }
        i = end + 1;
    }
    keys
}

/// A name split into its words: `calculerMoyenne` -> `calculer`, `Moyenne`; `nombre_total` -> `nombre`,
/// `total`; `HTTPServer` -> `HTTP`, `Server`; digits dropped.
fn split_name(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphabetic() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1);
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| p.is_lowercase() || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase())));
        if boundary && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// The words of the names (keywords and words of one or two letters left out), each name once, lower case, and
/// how many there are.
fn name_words(names: &[String]) -> (String, usize) {
    let mut seen = std::collections::BTreeSet::new();
    let mut words = Vec::new();
    for n in names {
        if !seen.insert(n.as_str()) {
            continue;
        }
        words.extend(
            split_name(n)
                .into_iter()
                .filter(|w| w.chars().nth(2).is_some())
                .map(|w| w.to_lowercase()),
        );
    }
    let count = words.len();
    (words.join(" "), count)
}

#[cfg(test)]
mod tests {
    use super::{CODE_KEYWORD_LISTS, lex, markup_language, split_name};

    #[test]
    fn keyword_lists_are_sorted_for_the_binary_search() {
        for list in CODE_KEYWORD_LISTS {
            assert!(list.windows(2).all(|w| w[0] < w[1]), "{:?}", &list[..3]);
        }
    }

    #[test]
    fn escapes_and_yaml_values() {
        // An escaped backslash ends its string; an escaped quote in JSON ends no key.
        let e = lex(r#"let p = "C:\\"; let n = "Datei";"#, Some("rust"));
        assert_eq!(e.text, "C:\\\\\nDatei");
        assert_eq!(e.name_words, 0);
        let k = lex(r#"{"m":"a \"hallo\": b"}"#, Some("json"));
        assert_eq!(k.names, "");
        // In YAML keys are names and values are text, quoted or not.
        let y = lex(
            "titel: Bericht über das vergangene Jahr\nautor: \"Jemand aus Berlin\"",
            Some("yaml"),
        );
        assert_eq!(y.text, "Jemand aus Berlin\nBericht über das vergangene Jahr");
        assert_eq!(y.names, "titel autor");
    }

    #[test]
    fn names_split_at_case_and_underscores() {
        assert_eq!(split_name("calculerMoyenne"), ["calculer", "Moyenne"]);
        assert_eq!(split_name("nombre_total"), ["nombre", "total"]);
        assert_eq!(split_name("HTTPServer2Port"), ["HTTP", "Server", "Port"]);
        assert_eq!(split_name("über_größe"), ["über", "größe"]);
    }

    #[test]
    fn comments_strings_and_names_are_told_apart() {
        let l = lex(
            "// Berechnet die Summe\nlet total = add(\"zwei Zahlen\", 'x'); /* fertig */",
            Some("rust"),
        );
        assert_eq!(l.text, " Berechnet die Summe\n fertig \nzwei Zahlen\nx");
        assert_eq!((l.names.as_str(), l.name_words), ("total add", 2));
        // Rust's lifetimes are no strings.
        assert_eq!(lex("fn get<'a>(v: &'a str) -> &'a str { v }", Some("rust")).text, "");
        let p = lex(
            "def f():\n    \"\"\"Retourne la liste.\"\"\"\n    return 'ok'  # fin",
            Some("python"),
        );
        assert_eq!(p.text, "Retourne la liste.\n fin\nok");
        let j = lex("{\"stadt\": \"Köln\", \"plz\": \"50667\"}", Some("json"));
        assert_eq!((j.names.as_str(), j.text.as_str()), ("stadt plz", "Köln\n50667"));
        // A language not known: both comment styles.
        let u = lex(
            "x = f(1) # On ignore les notes vides\ny = g(2) // puis la moyenne",
            None,
        );
        assert_eq!(u.text, " On ignore les notes vides\n puis la moyenne");
    }

    #[test]
    fn markup_comments_and_text_are_read() {
        let html = "<!-- Kopfzeile der Startseite -->\n<div class=\"kopf\" title='a > b'>\n  <h1>Willkommen auf unserer Seite</h1>\n  <a href=\"https://example.com/#start\">Zur Übersicht</a>\n</div>\n<script>// not this\nlet x = \"nor this\";</script>\n<style>p { color: red; }</style>\n<p>Ende</p>";
        let h = lex(html, Some("html"));
        assert_eq!(
            h.text,
            "Kopfzeile der Startseite\nWillkommen auf unserer Seite\nZur Übersicht\nEnde"
        );
        // HTML's element and attribute names are the standard's, not its authors'.
        assert_eq!(h.name_words, 0);
        assert_eq!(markup_language(html), Some("html"));
        let xml = "<?xml version=\"1.0\"?>\n<rechnung waehrung = \"EUR\" kundennummer=\"42\">\n  <!-- Betrag ohne Steuer -->\n  <betrag><![CDATA[drei Euro]]></betrag>\n</rechnung>";
        let x = lex(xml, Some("xml"));
        assert_eq!(x.text, "Betrag ohne Steuer\ndrei Euro");
        assert_eq!(x.names, "rechnung waehrung kundennummer betrag");
        // A comment that never closes runs to the end; other code that starts with `<` is not markup.
        assert_eq!(lex("<p>Hallo</p><!-- offen", Some("html")).text, "Hallo\noffen");
        assert_eq!(markup_language("<T>(x: T) => x // generisch"), None);
    }

    #[test]
    fn markup_edges() {
        // A `<` that starts no tag is text, also before a character of more than one byte.
        assert_eq!(
            lex("<p>Wenn x < 5 ist, dann</p>", Some("html")).text,
            "Wenn x < 5 ist, dann"
        );
        let x = lex("<note>Preis < 5€ / Stück</note>", Some("xml"));
        assert_eq!((x.text.as_str(), x.names.as_str()), ("Preis < 5€ / Stück", "note"));
        // Text after a script, with letters of more than one byte; a self-closing script hides nothing.
        let h = lex("<script>let s = 'é';</script><p>Größe</p>", Some("html"));
        assert_eq!(h.text, "Größe");
        let svg = lex("<svg><script href=\"a.js\"/><!-- Kommentar hier --></svg>", Some("xml"));
        assert_eq!(svg.text, "Kommentar hier");
        // An attribute quote that never closes runs to the end, as in a browser.
        assert_eq!(lex("<p title=\"offen>Text</p>", Some("html")).text, "");
        // Unfenced XML is XML; PHP and JSX are code around tags, left to the table.
        assert_eq!(markup_language("<?xml version=\"1.0\"?>\n<a>b</a>"), Some("xml"));
        assert_eq!(
            markup_language("<?php\n// Rechnung erstellen\necho \"<p>Hallo</p>\";"),
            None
        );
        assert_eq!(
            markup_language("<ul>{items.map(i => <li onClick={() => open(i)}>{i}</li>)}</ul>"),
            None
        );
    }
}
