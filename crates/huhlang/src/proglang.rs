//! The programming language of a code span: a fence's tag names it, a
//! shebang decides, and otherwise a table of each language's signals (`fn ` and `::` for Rust, `:=` and
//! `err != nil` for Go), weighted by hand from each language's syntax, scores the span, but only a span of
//! [`MIN_LINES`] lines or more. On the test half of a labelled set of chat messages with
//! code the table named 91-96% of blocks of 6 lines or more right
//! and about half the one-line fragments: `let v = ...` or `return total / nombre` is valid in several
//! languages, so a shorter span is code with no language named.

/// The fewest lines a span needs before the table names its language.
pub const MIN_LINES: usize = 6;

/// The languages the table can name, in the order a tie is broken.
const LANGS: [&str; 12] = [
    "python",
    "javascript",
    "typescript",
    "java",
    "c",
    "cpp",
    "rust",
    "go",
    "shell",
    "sql",
    "json",
    "yaml",
];

/// The index of JSON and of YAML in [`LANGS`], which score by their shape.
const JSON: usize = 10;
const YAML: usize = 11;

/// The language a fence's tag names, as huh? names it: `py` and `python3` are `python`, `sh` and `zsh` are
/// `shell`. Tags of languages the table does not score are named too, from the names people use most.
#[must_use]
pub fn from_tag(tag: &str) -> Option<&'static str> {
    let tag = tag.trim().trim_start_matches('{').trim_start_matches('.');
    let tag = tag
        .split([' ', ',', '{', '}'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    Some(match tag.as_str() {
        "python" | "py" | "python3" | "py3" | "ipython" => "python",
        "javascript" | "js" | "jsx" | "mjs" | "cjs" | "node" => "javascript",
        "typescript" | "ts" | "tsx" => "typescript",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "c++" | "cc" | "cxx" | "hpp" => "cpp",
        "rust" | "rs" => "rust",
        "go" | "golang" => "go",
        "shell" | "sh" | "bash" | "zsh" | "console" | "shell-session" | "fish" | "ksh" => "shell",
        "sql" | "mysql" | "postgresql" | "postgres" | "psql" | "sqlite" | "plsql" | "tsql" => "sql",
        "json" | "jsonc" | "json5" | "jsonl" => "json",
        "yaml" | "yml" => "yaml",
        "csharp" | "c#" | "cs" => "csharp",
        "kotlin" | "kt" => "kotlin",
        "swift" => "swift",
        "ruby" | "rb" => "ruby",
        "php" => "php",
        "html" | "htm" | "xhtml" => "html",
        "css" | "scss" | "sass" | "less" => "css",
        "xml" | "svg" => "xml",
        "toml" => "toml",
        "ini" | "cfg" | "conf" => "ini",
        "dockerfile" | "docker" => "dockerfile",
        "makefile" | "make" => "makefile",
        "powershell" | "ps1" | "pwsh" => "powershell",
        "bat" | "batch" | "cmd" => "batch",
        "lua" => "lua",
        "r" => "r",
        "perl" | "pl" => "perl",
        "scala" => "scala",
        "haskell" | "hs" => "haskell",
        "dart" => "dart",
        "elixir" | "ex" | "exs" => "elixir",
        "erlang" | "erl" => "erlang",
        "clojure" | "clj" => "clojure",
        "julia" | "jl" => "julia",
        "matlab" => "matlab",
        "objective-c" | "objc" => "objective-c",
        "vb" | "vbnet" | "vba" => "visual-basic",
        "assembly" | "asm" | "nasm" => "assembly",
        "graphql" | "gql" => "graphql",
        "latex" | "tex" => "latex",
        "markdown" | "md" => "markdown",
        "diff" | "patch" => "diff",
        "hcl" | "terraform" | "tf" => "hcl",
        "solidity" | "sol" => "solidity",
        "zig" => "zig",
        "nix" => "nix",
        "vue" => "vue",
        "svelte" => "svelte",
        "groovy" | "gradle" => "groovy",
        "fortran" => "fortran",
        "cobol" => "cobol",
        "pascal" | "delphi" => "pascal",
        "prolog" => "prolog",
        "lisp" | "elisp" | "scheme" | "racket" => "lisp",
        "ocaml" | "ml" => "ocaml",
        "fsharp" | "f#" | "fs" => "fsharp",
        "gdscript" => "gdscript",
        "verilog" | "systemverilog" | "vhdl" => "hdl",
        _ => return None,
    })
}

/// Signals of each language: a piece of text and its weight.
fn signals(lang: &str) -> &'static [(&'static str, f32)] {
    match lang {
        "typescript" => TYPESCRIPT,
        "javascript" => JAVASCRIPT,
        "python" => PYTHON,
        "rust" => RUST,
        "java" => JAVA,
        "c" => C,
        "cpp" => CPP,
        "go" => GO,
        "shell" => SHELL,
        "sql" => SQL,
        _ => &[],
    }
}

const TYPESCRIPT: &[(&str, f32)] = &[
    (": string", 3.0),
    (": number", 3.0),
    (": boolean", 3.0),
    ("interface ", 2.0),
    (": void", 3.0),
    ("readonly ", 2.0),
    ("as const", 3.0),
    ("Promise<", 2.0),
    ("export type ", 3.0),
    ("type ", 0.5),
    ("implements ", 1.0),
    ("private ", 1.0),
    ("public ", 0.5),
    ("import {", 1.0),
    ("=>", 1.0),
    ("const ", 1.0),
    ("let ", 0.5),
    ("?.", 1.0),
    ("<T>", 1.0),
    (": any", 3.0),
    ("export const", 1.0),
    ("React.", 1.0),
    ("): ", 1.5),
    ("?: ", 2.5),
    ("enum ", 1.0),
    ("===", 1.0),
];

const JAVASCRIPT: &[(&str, f32)] = &[
    ("const ", 1.0),
    ("let ", 1.0),
    ("var ", 1.5),
    ("function", 1.5),
    ("=>", 1.0),
    ("require(", 3.0),
    ("module.exports", 3.0),
    ("console.log", 1.5),
    ("document.", 2.0),
    ("===", 1.5),
    ("!==", 1.5),
    ("async ", 0.5),
    ("await ", 0.5),
    ("export default", 1.0),
    ("import ", 0.5),
    ("this.", 1.0),
    ("});", 1.5),
    ("window.", 2.0),
    ("addEventListener", 2.0),
    ("undefined", 1.5),
    ("null", 0.5),
];

const PYTHON: &[(&str, f32)] = &[
    ("def ", 3.0),
    ("elif ", 3.0),
    ("self.", 2.0),
    ("import ", 1.0),
    ("from ", 0.5),
    ("None", 1.5),
    ("True", 1.0),
    ("False", 1.0),
    ("print(", 1.0),
    ("__init__", 3.0),
    ("lambda ", 1.0),
    ("not in ", 2.0),
    (" is not ", 2.0),
    ("except ", 3.0),
    ("raise ", 2.0),
    ("\"\"\"", 3.0),
    ("# ", 0.5),
    ("):\n", 2.0),
    ("):", 1.0),
    (" in range(", 3.0),
    ("len(", 1.0),
    (" and ", 0.5),
    (" or ", 0.5),
    ("np.", 2.0),
    ("f\"", 1.0),
    ("pass\n", 2.0),
];

const RUST: &[(&str, f32)] = &[
    ("fn ", 3.0),
    ("let mut ", 3.0),
    ("impl ", 3.0),
    ("pub fn", 3.0),
    ("::", 1.0),
    ("-> ", 1.0),
    ("match ", 1.5),
    ("&self", 3.0),
    ("&mut ", 3.0),
    ("Option<", 2.0),
    ("Result<", 2.0),
    ("Vec<", 2.0),
    ("#[derive", 4.0),
    ("println!", 3.0),
    ("unwrap()", 3.0),
    ("pub struct", 2.0),
    ("use std", 3.0),
    ("mod ", 1.0),
    ("Some(", 1.5),
    ("Ok(", 1.5),
    ("::new(", 1.0),
    ("pub(crate)", 3.0),
    ("&str", 3.0),
    ("u32", 1.5),
    ("usize", 2.0),
    ("i64", 1.0),
    ("///", 1.0),
    ("=> ", 0.5),
    ("?;", 2.0),
    ("let ", 0.5),
];

const JAVA: &[(&str, f32)] = &[
    ("public class", 4.0),
    ("private ", 1.5),
    ("public ", 1.5),
    ("static void", 2.0),
    ("System.out", 4.0),
    ("new ", 1.0),
    ("@Override", 4.0),
    ("import java", 4.0),
    ("String ", 1.5),
    ("throws ", 2.0),
    ("extends ", 1.0),
    ("implements ", 1.0),
    ("final ", 1.0),
    ("List<", 1.0),
    ("void ", 1.0),
    ("this.", 0.5),
    ("ArrayList", 2.0),
    ("@param", 1.5),
    ("@return", 1.5),
    ("Integer", 1.0),
    ("boolean ", 1.5),
    ("package ", 1.0),
    ("catch (", 1.0),
];

const C: &[(&str, f32)] = &[
    ("#include", 2.0),
    ("int main", 2.0),
    ("printf(", 2.0),
    ("malloc(", 3.0),
    ("->", 1.0),
    ("struct ", 1.0),
    ("sizeof(", 1.5),
    ("char *", 2.0),
    ("NULL", 2.0),
    ("void ", 0.5),
    ("static ", 0.5),
    ("unsigned ", 1.5),
    ("typedef ", 2.0),
    ("#define", 2.0),
    ("free(", 2.0),
    (".h>", 2.0),
    ("int ", 0.5),
    ("*)", 1.0),
    ("&&", 0.3),
    ("uint", 1.0),
    ("size_t", 1.5),
    ("memcpy", 2.0),
    ("strlen", 2.0),
    ("/* ", 0.5),
];

const CPP: &[(&str, f32)] = &[
    ("std::", 4.0),
    ("cout", 3.0),
    ("template<", 3.0),
    ("template <", 3.0),
    ("namespace ", 2.0),
    ("class ", 1.0),
    ("public:", 3.0),
    ("private:", 3.0),
    ("::", 1.0),
    ("nullptr", 3.0),
    ("auto ", 1.0),
    ("const&", 2.0),
    ("virtual ", 2.0),
    ("->", 0.5),
    ("new ", 0.5),
    ("#include <", 1.0),
    ("override", 1.0),
    ("unique_ptr", 3.0),
    ("vector<", 2.0),
    ("#include", 1.5),
    ("int ", 0.3),
    ("void ", 0.3),
    ("this->", 2.0),
    ("Q_", 1.0),
    ("// ", 0.3),
];

const GO: &[(&str, f32)] = &[
    ("func ", 3.0),
    ("package ", 1.5),
    (":= ", 3.0),
    ("fmt.", 3.0),
    ("err != nil", 5.0),
    ("go ", 0.5),
    ("defer ", 3.0),
    ("chan ", 2.0),
    ("interface{", 2.0),
    ("struct {", 1.5),
    ("[]string", 3.0),
    ("import (", 3.0),
    ("return nil", 1.0),
    ("range ", 1.5),
    ("*http.", 2.0),
    ("nil", 1.0),
    ("[]byte", 3.0),
    ("int64", 1.0),
];

const SHELL: &[(&str, f32)] = &[
    ("#!/bin/", 4.0),
    ("echo ", 2.0),
    ("$(", 2.0),
    ("${", 1.5),
    ("\nfi", 3.0),
    ("then", 1.0),
    ("done", 1.5),
    ("; do", 2.0),
    ("export ", 1.0),
    ("&& ", 0.5),
    ("| grep", 2.0),
    ("sudo ", 2.0),
    ("if [", 3.0),
    ("esac", 3.0),
    ("$1", 1.5),
    ("set -e", 3.0),
    (" -eq ", 3.0),
    (" -f ", 1.0),
    ("local ", 1.0),
    ("2>&1", 3.0),
    (">/dev/null", 3.0),
    ("\"$", 1.5),
];

const SQL: &[(&str, f32)] = &[
    ("SELECT ", 3.0),
    ("FROM ", 2.0),
    ("WHERE ", 2.0),
    ("INSERT INTO", 4.0),
    ("CREATE TABLE", 4.0),
    ("JOIN ", 2.0),
    ("GROUP BY", 3.0),
    ("ORDER BY", 3.0),
    ("VALUES", 2.0),
    ("PRIMARY KEY", 3.0),
    ("VARCHAR", 3.0),
    ("UPDATE ", 1.0),
    ("SET ", 0.5),
    (" AND ", 0.5),
    ("NOT NULL", 3.0),
    ("--", 0.5),
    ("CREATE ", 1.0),
    ("DELETE FROM", 3.0),
    ("INTEGER", 1.0),
    ("COUNT(", 2.0),
    (" AS ", 1.0),
    ("ALTER TABLE", 4.0),
    ("REFERENCES", 2.0),
];

/// The score of each language for `code`, in [`LANGS`] order.
fn scores(code: &str) -> [f32; LANGS.len()] {
    // SQL is written in either case; its signals are upper case.
    let upper = code.to_uppercase();
    let mut out = [0.0; LANGS.len()];
    for (i, lang) in LANGS.iter().enumerate() {
        let hay = if *lang == "sql" { upper.as_str() } else { code };
        out[i] = signals(lang)
            .iter()
            .filter(|(s, _)| hay.contains(s))
            .map(|(_, w)| w)
            .sum();
    }
    let t = code.trim();
    let (mut lines, mut yamlish, mut jsonish, mut blocky) = (0_usize, 0_usize, 0_usize, false);
    for l in t.lines().filter(|l| !l.trim().is_empty()) {
        lines += 1;
        let s = l.trim_start();
        let key = s
            .split_once(": ")
            .or_else(|| s.strip_suffix(':').map(|k| (k, "")))
            .is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || "_-.\"'".contains(c)));
        yamlish += usize::from(s.starts_with("- ") || s.starts_with('#') || key);
        let s = s.trim_end();
        // A cut from the middle of a JSON file starts with no brace: its lines are `"key": value,` and brackets.
        jsonish +=
            usize::from((s.starts_with('"') && s.contains("\":")) || matches!(s, "{" | "}" | "}," | "[" | "]" | "],"));
        blocky |= s.ends_with([';', '{']);
    }
    if (t.starts_with('{') || t.starts_with('[')) && (t.ends_with('}') || t.ends_with(']')) && t.contains("\":") {
        out[JSON] += 8.0;
    }
    if lines > 0 {
        // A share in thousandths, so it converts to f32 exactly on a span of any length.
        let share = |n: usize| f32::from(u16::try_from(n * 1000 / lines).unwrap_or(1000)) / 1000.0;
        let (yamlish, jsonish) = (share(yamlish), share(jsonish));
        if jsonish >= 0.5 {
            out[JSON] += 8.0 * jsonish;
        }
        // YAML: `key: value` and `- item` lines, with no statement ending in `;` and no line opening a block.
        if yamlish >= 0.6 && jsonish < 0.5 && !blocky {
            out[YAML] += 6.0 * yamlish;
        }
    }
    out
}

/// What a shebang line says, if the code starts with one.
fn shebang(code: &str) -> Option<&'static str> {
    let first = code.lines().next()?.trim();
    let mut words = first.strip_prefix("#!")?.split_whitespace();
    // `#!/usr/bin/env bash -e`: the interpreter is the word after `env`, and its arguments do not count.
    let mut interpreter = words.next()?.rsplit('/').next()?;
    if interpreter == "env" {
        interpreter = words.find(|w| !w.starts_with('-'))?;
    }
    if interpreter.starts_with("python") {
        Some("python")
    } else if matches!(interpreter, "node" | "deno" | "bun") {
        Some("javascript")
    } else if matches!(interpreter, "sh" | "bash" | "zsh" | "dash" | "ksh") {
        Some("shell")
    } else {
        None
    }
}

/// The programming language of `code` (a span without its fence lines): a shebang's, or with 6 lines
/// or more the table's best score; `None` when the span is shorter or nothing scored.
#[must_use]
pub fn name(code: &str) -> Option<&'static str> {
    // Lines with something on them: blank lines between two statements are no evidence.
    if code.lines().filter(|l| !l.trim().is_empty()).count() < MIN_LINES {
        return shebang(code);
    }
    guess(code)
}

/// The table's best guess at any length (a shebang's first): not reported for a short span, but the best syntax
/// to read its comments and strings with.
pub(crate) fn guess(code: &str) -> Option<&'static str> {
    if let Some(lang) = shebang(code) {
        return Some(lang);
    }
    let s = scores(code);
    let (best, score) = s
        .iter()
        .enumerate()
        .fold((0, 0.0), |acc, (i, &v)| if v > acc.1 { (i, v) } else { acc });
    (score > 0.0).then_some(LANGS[best])
}

/// The programming language of a code piece of a message: a fenced block's tag, else [`name`] on the code
/// between its fences; any other piece, [`name`] on all of it.
pub(crate) fn of_piece(piece: &str) -> Option<&'static str> {
    #[cfg(test)]
    crate::runs::count(&crate::runs::CODE_LANGUAGE);
    let (tag, body) = fenced(piece);
    tag.and_then(from_tag).or_else(|| name(body))
}

/// A code piece's fence tag (`None` when it is not fenced or its fence has none) and its code between the
/// fences. The fence is the whole run of backticks or tildes, so the tag of a four-backtick fence is read whole.
pub(crate) fn fenced(piece: &str) -> (Option<&str>, &str) {
    let Some(marker) = crate::code::fence_marker(piece) else {
        return (None, piece);
    };
    let (first, rest) = piece.split_once('\n').unwrap_or((piece, ""));
    let first = first.trim_start();
    let mark = marker.as_bytes()[0];
    let run = first.bytes().take_while(|&b| b == mark).count();
    let fence = &first[..run];
    let tag = first[run..].trim();
    // A fence on one line (```x = 1```) has no tag; its code is between the markers.
    if let Some(inner) = tag.strip_suffix(fence) {
        return (None, inner);
    }
    let body = rest.trim_end().strip_suffix(fence).unwrap_or(rest);
    ((!tag.is_empty()).then_some(tag), body)
}

#[cfg(test)]
mod tests {
    use super::{JSON, LANGS, YAML, from_tag, name, of_piece};

    #[test]
    fn long_fences_blank_lines_and_shebang_arguments() {
        assert_eq!(of_piece("````python\nx = 1\n````"), Some("python"));
        assert_eq!(super::fenced("````\nx = 1\n````").1.trim(), "x = 1");
        // Blank lines are no lines of code: two statements are too few to name.
        assert_eq!(of_piece("```\nconst x = 1;\n\n\n\n\nlet y = x;\n```"), None);
        assert_eq!(name("#!/usr/bin/env bash -e\nls"), Some("shell"));
        assert_eq!(name("#!/usr/bin/python3 -u\nprint(1)"), Some("python"));
    }

    #[test]
    fn a_fence_tag_names_the_language_at_any_length() {
        assert_eq!(
            of_piece(
                "```py
x = 1
```"
            ),
            Some("python")
        );
        assert_eq!(
            of_piece(
                "```
x = 1
```"
            ),
            None
        );
        assert_eq!(
            of_piece(
                "~~~json
{\"a\": 1}
~~~"
            ),
            Some("json")
        );
    }

    #[test]
    fn shape_indexes_name_json_and_yaml() {
        assert_eq!(LANGS[JSON], "json");
        assert_eq!(LANGS[YAML], "yaml");
    }

    #[test]
    fn blocks_of_six_lines_are_named_and_shorter_ones_are_not() {
        let python = "def f(x):\n    if x is None:\n        return 0\n    total = 0\n    for i in range(x):\n        total += i\n    return total";
        assert_eq!(name(python), Some("python"));
        let rust = "fn main() {\n    let mut v = Vec::new();\n    v.push(1);\n    for x in &v {\n        println!(\"{x}\");\n    }\n}";
        assert_eq!(name(rust), Some("rust"));
        let go = "func f() error {\n\tx, err := g()\n\tif err != nil {\n\t\treturn err\n\t}\n\tfmt.Println(x)\n\treturn nil\n}";
        assert_eq!(name(go), Some("go"));
        let sql = "SELECT nombre,\n  ciudad\nFROM clientes\nWHERE id = 1\n  AND activo = 1\nORDER BY nombre;";
        assert_eq!(name(sql), Some("sql"));
        // Too short to tell: `let x = 1;` is JavaScript, Rust and TypeScript.
        assert_eq!(name("let x = 1;\nreturn x;"), None);
        // A shebang decides at any length.
        assert_eq!(name("#!/bin/bash\nls"), Some("shell"));
    }

    #[test]
    fn fence_tags_are_named_as_huh_names_them() {
        assert_eq!(from_tag("py"), Some("python"));
        assert_eq!(from_tag("Python3"), Some("python"));
        assert_eq!(from_tag("zsh"), Some("shell"));
        assert_eq!(from_tag("c++"), Some("cpp"));
        assert_eq!(from_tag("rust,no_run"), Some("rust"));
        assert_eq!(from_tag("{.python}"), Some("python"));
        assert_eq!(from_tag("csharp"), Some("csharp"));
        assert_eq!(from_tag("text"), None);
        assert_eq!(from_tag(""), None);
    }
}
