//! Code and data on lines of their own, and code-shaped words inside sentences: the line rule.
//! None of it is in the language a reader would name, and without the rule a pasted block with no markdown fence is
//! read as the message: on messages with a pasted block of 31 lines or more and one sentence of prose, huh? then
//! named the prose language right 16 times in 100.
//!
//! Each line gets a score from facts of its text (symbols and brackets, how it ends, its first word, comment
//! markers, indentation, JSON and YAML keys, words shaped like code, against plain words and a sentence's end);
//! a line at [`THRESHOLD`] or more is code. Lines of logs, stack traces, JSON, YAML, paths and command lines are
//! data of their own kind. Neighbours then settle doubtful lines: a comment or a short line between code lines
//! is code, a docstring runs to its closer, and a line that scores as code but is mostly plain words, with no
//! code next to it, is a sentence with a fragment in it. The rule was built and its threshold chosen on the
//! tuning half of a labelled set of chat messages with code, and checked against huh?'s chat tuning set, where most
//! messages hold no code: a message with no line or word the rule takes for code reads exactly as it would without
//! the rule.

use std::ops::Range;

/// The score at which a line is code, chosen on that set's tuning half.
const THRESHOLD: f32 = 1.3;

/// A kind of data: text that is neither prose nor a program, found on lines of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataKind {
    /// JSON: objects, arrays, `"key": value` lines.
    Json,
    /// YAML: `key: value` lines, nested by indentation, and `- item` lists under a key.
    Yaml,
    /// Log lines: a time stamp, an access-log address or a level (`ERROR`, `[INFO]`) first.
    Log,
    /// A stack trace: `at f (file.js:3:7)`, `File "x.py", line 3`, an exception's first line next to them.
    Trace,
    /// File paths (`/usr/local/bin`, `C:\Users\...`, `./src/main.rs`).
    Path,
    /// Command lines: a prompt (`$ `), or a known command with flags, a path, a pipe or a subcommand.
    Command,
}

impl DataKind {
    /// The kind's name in huh?'s output: `json`, `yaml`, `log`, `trace`, `path`, `command`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            DataKind::Json => "json",
            DataKind::Yaml => "yaml",
            DataKind::Log => "log",
            DataKind::Trace => "trace",
            DataKind::Path => "path",
            DataKind::Command => "command",
        }
    }
}

/// What one line of a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// Prose, or empty.
    Prose,
    /// Source code found by the line rule.
    Code,
    /// Data found by the line rule.
    Data(DataKind),
    /// A markdown fence line, or a line inside a fenced block.
    Fenced,
}

impl LineKind {
    /// Code, data or fenced: anything but prose.
    fn is_code(self) -> bool {
        self != LineKind::Prose
    }
}

/// One line of a text: its bytes (the line ending included) and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub range: Range<usize>,
    pub kind: LineKind,
}

/// A count as `f32`; counts here are line and word lengths, capped at 65,535 so the conversion is exact.
fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// The line without its line ending.
fn bare(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// Whether `line` opens or closes a markdown fence, and its marker.
pub(crate) fn fence_marker(line: &str) -> Option<&'static str> {
    let trimmed = line.trim_start();
    ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m))
}

/// The lines of `text` (split after each `\n`), each with its kind. With `rule` off only fenced blocks are code.
pub(crate) fn lines(text: &str, rule: bool) -> Vec<Line> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let range = at..at + line.len();
        at += line.len();
        let marker = fence_marker(line);
        if !rule {
            // Fences alone: any marker opens or closes one, except a fence on one line.
            if let Some(m) = marker
                && !line.trim_start()[3..].contains(m)
            {
                fence = if fence.is_some() { None } else { Some(m) };
            }
            let kind = if marker.is_some() || fence.is_some() {
                LineKind::Fenced
            } else {
                LineKind::Prose
            };
            out.push(Line { range, kind });
            continue;
        }
        let kind = match (fence, marker) {
            (Some(open), Some(close)) if open == close => {
                fence = None;
                LineKind::Fenced
            }
            (Some(_), _) => LineKind::Fenced,
            // A fence opened and closed on one line is code on that line only.
            (None, Some(m)) if line.trim_start()[3..].contains(m) => LineKind::Fenced,
            (None, Some(m)) => {
                fence = Some(m);
                LineKind::Fenced
            }
            (None, None) => LineKind::Prose,
        };
        out.push(Line { range, kind });
    }
    if rule && may_hold_code(text) && out.iter().any(|l| l.kind == LineKind::Prose) {
        rule_lines(text, &mut out);
    }
    out
}

/// Whether `text` holds a byte that code, data or a command line on its own line needs: a text of words and
/// sentence punctuation alone is prose, without scoring a line (most chat messages are).
///
/// shortcut: a command with a subcommand and nothing else (`git status`, `npm install`) is read as prose in a
/// message of plain words only; it names no language either way, and the cost of scoring every message is not.
pub(crate) fn may_hold_code(text: &str) -> bool {
    // A command's flag: ` -m`, ` --since`.
    let flag = text.match_indices(" -").any(|(i, _)| {
        text.as_bytes()
            .get(i + 2)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-')
    });
    flag || text.bytes().any(|b| {
        matches!(
            b,
            b'(' | b')'
                | b'{'
                | b'}'
                | b'['
                | b']'
                | b';'
                | b'='
                | b'<'
                | b'>'
                | b'$'
                | b'\\'
                | b'|'
                | b'&'
                | b'/'
                | b':'
                | b'#'
                | b'*'
                | b'_'
                | b'`'
                | b'@'
                | b'\t'
        )
    })
}

/// The line rule over the lines outside fences.
fn rule_lines(text: &str, lines: &mut [Line]) {
    #[cfg(test)]
    crate::runs::count(&crate::runs::LINE_RULE);
    let texts: Vec<&str> = lines.iter().map(|l| bare(&text[l.range.clone()])).collect();
    let open = |i: usize| lines[i].kind == LineKind::Prose;
    let blank: Vec<bool> = texts.iter().map(|t| t.trim().is_empty()).collect();
    let mut scores = vec![0.0_f32; lines.len()];
    let mut kinds: Vec<LineKind> = lines.iter().map(|l| l.kind).collect();
    for i in 0..lines.len() {
        if !open(i) || blank[i] {
            continue;
        }
        if let Some(kind) = data_line(texts[i]) {
            kinds[i] = LineKind::Data(kind);
            continue;
        }
        scores[i] = line_score(texts[i]);
        if scores[i] >= THRESHOLD {
            kinds[i] = LineKind::Code;
        }
    }
    if !kinds.iter().any(|k| matches!(k, LineKind::Code | LineKind::Data(_))) && !yaml_runs(&texts, &blank, &mut kinds)
    {
        return;
    }
    traces(&texts, &blank, &mut kinds);
    levels(&texts, &blank, &mut kinds);
    block_comments(&texts, &blank, &mut kinds);
    fragments(&texts, &blank, &mut kinds);
    neighbours(&texts, &blank, &scores, &mut kinds);
    yaml_runs(&texts, &blank, &mut kinds);
    settle_runs(&blank, &mut kinds);
    for (line, kind) in lines.iter_mut().zip(kinds) {
        line.kind = kind;
    }
}

/// A run of code and data lines, blank lines between them included, is one thing: the kind most of its lines
/// have (code on a tie). A closing `}` inside a program is the program's, as is `cd` in a shell script, and a
/// line of code a Python trace quotes is the trace's.
fn settle_runs(blank: &[bool], kinds: &mut [LineKind]) {
    let mut i = 0;
    while i < kinds.len() {
        if !matches!(kinds[i], LineKind::Code | LineKind::Data(_)) {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i;
        let mut j = i + 1;
        while j < kinds.len() {
            if matches!(kinds[j], LineKind::Code | LineKind::Data(_)) {
                end = j;
            } else if !(blank[j] && kinds[j] == LineKind::Prose) {
                break;
            }
            j += 1;
        }
        let mut tally: Vec<(LineKind, usize)> = Vec::new();
        for (k, _) in kinds[start..=end].iter().zip(&blank[start..=end]).filter(|(_, b)| !**b) {
            match tally.iter_mut().find(|(t, _)| t == k) {
                Some((_, n)) => *n += 1,
                None => tally.push((*k, 1)),
            }
        }
        let code = tally.iter().find(|(k, _)| *k == LineKind::Code).map_or(0, |&(_, n)| n);
        let winner = tally
            .iter()
            .filter(|&&(_, n)| n > code)
            .max_by_key(|&&(_, n)| n)
            .map_or(LineKind::Code, |&(k, _)| k);
        for (k, b) in kinds[start..=end].iter_mut().zip(&blank[start..=end]) {
            if !b {
                *k = winner;
            }
        }
        i = end + 1;
    }
}

/// The nearest line before `i` that is not blank.
fn previous(blank: &[bool], i: usize) -> Option<usize> {
    (0..i).rev().find(|&j| !blank[j])
}

/// The nearest line after `i` that is not blank.
fn next(blank: &[bool], i: usize) -> Option<usize> {
    (i + 1..blank.len()).find(|&j| !blank[j])
}

/// A docstring or block comment opened on a code line runs to its closer: its lines read like prose but are the
/// code's.
fn block_comments(texts: &[&str], blank: &[bool], kinds: &mut [LineKind]) {
    let mut i = 0;
    while i < texts.len() {
        let t = texts[i].trim();
        if kinds[i] == LineKind::Fenced {
            i += 1;
            continue;
        }
        // `/*` opens a block comment only at the line's start or after a space, and not as a glob (`build/*.o`).
        let block_opener = !t.contains("/*.") && (t.starts_with("/*") || t.contains(" /*") || t.contains("\t/*"));
        let opener = ["\"\"\"", "'''", "/*"]
            .into_iter()
            .find(|o| if *o == "/*" { block_opener } else { t.contains(o) });
        // The opener's own line reads like prose too (`"""Returns the list`), so the line before it counts.
        let after_code = previous(blank, i).is_some_and(|j| kinds[j] == LineKind::Code);
        if let Some(o) = opener
            && (kinds[i] == LineKind::Code || after_code)
        {
            kinds[i] = LineKind::Code;
            let closer = if o == "/*" { "*/" } else { o };
            let after = &t[t.find(o).map_or(0, |at| at + o.len())..];
            if !after.contains(closer) {
                let mut j = i + 1;
                while j < texts.len() && kinds[j] != LineKind::Fenced && !texts[j].contains(closer) {
                    kinds[j] = LineKind::Code;
                    j += 1;
                }
                if j < texts.len() && kinds[j] != LineKind::Fenced {
                    kinds[j] = LineKind::Code;
                }
                i = j;
            }
        }
        i += 1;
    }
}

/// A line scored as code but made mostly of plain words, with no code line next to it, is a sentence with a
/// fragment in it (`Danke, aber noch if [[ -n "$X" ]]; then etwas düsterer`): it stays prose, and the fragment's
/// words go ([`word_shape`]).
fn fragments(texts: &[&str], blank: &[bool], kinds: &mut [LineKind]) {
    let snapshot = kinds.to_vec();
    let is_code = |j: Option<usize>| j.is_some_and(|j| snapshot[j].is_code());
    for i in 0..texts.len() {
        if snapshot[i] != LineKind::Code || is_code(previous(blank, i)) || is_code(next(blank, i)) {
            continue;
        }
        let t = texts[i].trim();
        // A comment in any script is the code's, and a line ending as a statement or a block does is code.
        let comment = ["//", "/*", "#", "*", "--"].iter().any(|m| t.starts_with(m));

        // A line written mostly in Japanese or Chinese is a sentence, even with a fragment glued into it: those
        // scripts put no space around the fragment, so it cannot be cut out, and they are rare in code.
        // So is a line whose letters are mostly outside ASCII (Korean, Tifinagh, Devanagari, Cyrillic): code is
        // written in ASCII, and those scripts use `<`, `(` or `;` as prose does.
        let (mut visible, mut cjk, mut ascii, mut other) = (0, 0, 0, 0);
        for c in texts[i].chars().filter(|c| !c.is_whitespace()) {
            visible += 1;
            cjk +=
                usize::from(matches!(c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}'));
            ascii += usize::from(c.is_ascii_alphabetic());
            other += usize::from(!c.is_ascii() && c.is_alphabetic());
        }
        let script = other > 0 && other >= ascii;
        if !comment && (cjk * 4 >= visible || script) {
            kinds[i] = LineKind::Prose;
            continue;
        }
        // A line in ASCII letters ending as a statement or a block does is code (`private int column;`); Greek
        // ends a question with `;`.
        if t.ends_with([';', '{', '}']) {
            continue;
        }
        let (mut words, mut plain) = (0, 0);
        for w in texts[i].split_whitespace() {
            words += 1;
            // A plain word: letters only, and no keyword (`if`, `then`, `return`).
            let t = trim_word(w);
            plain += usize::from(
                t.chars().nth(1).is_some()
                    && t.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '’')
                    && !code_start(t),
            );
        }
        // In a message with no other code, `-- Anna`, `# Title` or `* item` is a signature, a heading or a list
        // item.
        let alone = !snapshot.iter().enumerate().any(|(j, k)| j != i && *k == LineKind::Code);
        let marked = alone
            && ["--", "#", "*"].iter().any(|m| t.starts_with(m))
            && !t.contains(['(', ')', '{', '}', '[', ']', ';', '=', '<', '>', '$', '\\', '|', '&']);
        if marked && plain >= 1 || plain >= 2 && plain * 2 >= words {
            kinds[i] = LineKind::Prose;
        }
    }
}

/// Until nothing changes: a doubtful line (a comment, a short line, an indented one, one that nearly scored as
/// code) between two code lines is code, and so is a comment next to code. `//` and `/*` are comments wherever
/// they are; `#`, `*` and `--` start markdown headings, list items and signatures too, so a line starting with
/// them joins code next to it only when it is indented or has fewer than three plain words, or (`#`, `--`) when
/// that code is two lines or more, unless code is on both sides of it.
fn neighbours(texts: &[&str], blank: &[bool], scores: &[f32], kinds: &mut [LineKind]) {
    // Per line: a comment wherever it is, a comment next to code, doubtful between code lines.
    let facts: Vec<(bool, bool, bool, bool)> = texts
        .iter()
        .zip(scores)
        .map(|(line, &s)| {
            let t = line.trim();
            let hard = t.starts_with("//") || t.starts_with("/*");
            let hash = t.starts_with('#') || t.starts_with("--");
            let soft = hash || t.starts_with('*');
            // Prose between two code lines is rarely indented; a loop's head inside a function is.
            let indented = line.starts_with([' ', '\t']);
            let plain = t
                .split_whitespace()
                .filter(|w| plain_word(w).is_some() && w.chars().nth(1).is_some())
                .count();
            let comment = hard || soft;
            let beside = hard || soft && (indented || plain < 3);
            (
                comment,
                beside,
                hash,
                s >= THRESHOLD - 1.0 || t.chars().count() < 12 || indented,
            )
        })
        .collect();
    let settle = |i: usize, kinds: &mut [LineKind]| {
        if kinds[i] != LineKind::Prose || blank[i] {
            return false;
        }
        let code_or_data = |j: Option<usize>| j.is_some_and(|j| matches!(kinds[j], LineKind::Code | LineKind::Data(_)));
        let code = |j: Option<usize>| j.is_some_and(|j| kinds[j] == LineKind::Code);
        let (p, n) = (previous(blank, i), next(blank, i));
        let (comment, beside, hash, unsure) = facts[i];
        // A `#` or `--` comment with words heads or ends a program of two lines or more, not a lone command.
        let block = |j: Option<usize>, step: fn(&[bool], usize) -> Option<usize>| {
            j.is_some_and(|j| kinds[j] == LineKind::Code && step(blank, j).is_some_and(|k| kinds[k] == LineKind::Code))
        };
        let beside = beside || hash && (block(p, previous) || block(n, next));
        // Indented lines inside a block (`    for note in notes:`, `        continue`) read like words; a run of them
        // with code before and after it is the block's.
        let indented = |j: usize| kinds[j] == LineKind::Prose && texts[j].starts_with([' ', '\t']);
        let run_end = |mut j: Option<usize>, step: fn(&[bool], usize) -> Option<usize>| {
            while let Some(k) = j.filter(|&k| indented(k)) {
                j = step(blank, k);
            }
            j
        };
        let inside = indented(i) && code(run_end(p, previous)) && code(run_end(n, next));
        let between = code_or_data(p) && code_or_data(n) && (unsure || comment) || inside;
        // A block's last line, indented under the code line before it (`    return x / 0`).
        let tail = code_or_data(p) && texts[i].starts_with([' ', '\t']) && scores[i] >= THRESHOLD - 1.0;
        if between || beside && (code(p) || code(n)) || tail {
            kinds[i] = LineKind::Code;
            return true;
        }
        false
    };
    // A pass forwards and one backwards carry a change along a run of comments in either direction, so this ends
    // after a few passes, not one per line.
    loop {
        let mut changed = false;
        for i in 0..texts.len() {
            changed |= settle(i, kinds);
        }
        for i in (0..texts.len()).rev() {
            changed |= settle(i, kinds);
        }
        if !changed {
            return;
        }
    }
}

/// A trace's first line (`TypeError: ...`, `Exception in thread "main" ...`) and the code lines a Python trace
/// quotes are the trace's when a trace line is next to them.
fn traces(texts: &[&str], blank: &[bool], kinds: &mut [LineKind]) {
    const TRACE: LineKind = LineKind::Data(DataKind::Trace);
    for i in 0..texts.len() {
        if kinds[i] == TRACE || kinds[i] == LineKind::Fenced || blank[i] {
            continue;
        }
        let t = texts[i].trim();
        let next_trace = next(blank, i).is_some_and(|j| kinds[j] == TRACE);
        let before = previous(blank, i).map(|j| texts[j].trim_start());
        let after_file = before.is_some_and(|b| b.starts_with("File \""));
        // A Rust panic's message is the line after `panicked at`.
        let after_panic = before.is_some_and(|b| b.starts_with("thread '") && b.contains("' panicked at "));
        if (next_trace && exception_head(t)) || (after_file && texts[i].starts_with("    ")) || after_panic {
            kinds[i] = TRACE;
        }
    }
    // An exception's last line follows the trace in Python (`ValueError: ...` after the frames).
    for i in 0..texts.len() {
        if kinds[i] != TRACE && !blank[i] && previous(blank, i).is_some_and(|j| kinds[j] == TRACE) {
            let t = texts[i].trim();
            if exception_head(t) {
                kinds[i] = TRACE;
            }
        }
    }
}

/// A line that starts with a log level (`ERROR: ...`) is a log line next to other log lines; on its own it is as
/// often a sentence (`WARNING: Das ist nur ein Test`).
fn levels(texts: &[&str], blank: &[bool], kinds: &mut [LineKind]) {
    const LOG: LineKind = LineKind::Data(DataKind::Log);
    for forwards in [true, false] {
        for k in 0..kinds.len() {
            let i = if forwards { k } else { kinds.len() - 1 - k };
            let log = |j: Option<usize>| j.is_some_and(|j| kinds[j] == LOG);
            if kinds[i] == LineKind::Prose
                && level_first(texts[i].trim()).is_some()
                && (log(previous(blank, i)) || log(next(blank, i)))
            {
                kinds[i] = LOG;
            }
        }
    }
}

/// `TypeError: ...`, `java.lang.NullPointerException: ...`, `Exception in thread "main" ...`, `panic: ...`.
fn exception_head(t: &str) -> bool {
    if t.starts_with("Exception in thread ") || t.starts_with("panic: ") || t.starts_with("Caused by: ") {
        return true;
    }
    let name = t.split([':', ' ']).next().unwrap_or_default();
    (name.ends_with("Error") || name.ends_with("Exception"))
        && name.len() > 5
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        && t[name.len()..].starts_with(':')
}

/// Runs of YAML lines: two or more `key: value` lines (or keys opening a block) whose keys are written as YAML
/// writes them, with list items and comments among them, and at least one nested key or three keys. Returns
/// whether it marked any.
fn yaml_runs(texts: &[&str], blank: &[bool], kinds: &mut [LineKind]) -> bool {
    let mut marked = false;
    let mut i = 0;
    while i < texts.len() {
        if kinds[i] == LineKind::Fenced || blank[i] || yaml_line(texts[i]).is_none() {
            i += 1;
            continue;
        }
        let start = i;
        let (mut keys, mut nested, mut data, mut end) = (0, false, false, i);
        let mut j = i;
        while j < texts.len() && kinds[j] != LineKind::Fenced {
            if blank[j] {
                j += 1;
                continue;
            }
            match yaml_line(texts[j]) {
                Some((key, value)) => {
                    keys += usize::from(key);
                    nested |= key && texts[j].starts_with(' ');
                    data |= value;
                    end = j;
                    j += 1;
                }
                None => break,
            }
        }
        // `termin: morgen` and `ort: bei mir` are how people write notes too: a run is YAML only with a nested key,
        // or with three keys and a value written as data.
        if keys >= 2 && (nested || keys >= 3 && data) {
            for kind in &mut kinds[start..=end] {
                *kind = LineKind::Data(DataKind::Yaml);
            }
            marked = true;
        }
        i = end + 1;
    }
    marked
}

/// `Some(true)` for a YAML key line (`name: value`, `name:`, `"name": value`), `Some(false)` for a list item or a
/// comment, `None` for anything else. A key is how YAML files write one: lower-case first, or with an underscore,
/// or all capitals, so a sentence's `Note: ...` or `Pros:` is no key.
fn yaml_line(line: &str) -> Option<(bool, bool)> {
    let t = line.trim();
    if t.starts_with("- ") || t == "-" {
        return Some((false, false));
    }
    if t.starts_with("# ") && line.starts_with('#') {
        return Some((false, false));
    }
    let (key, value) = t.split_once(':')?;
    if !(value.is_empty() || value.starts_with(' ')) {
        return None;
    }
    let key = key.trim_matches(|c| c == '"' || c == '\'');
    let first = key.chars().next()?;
    let shaped = key.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    let yaml_case =
        first.is_lowercase() || key.contains('_') || key.chars().all(|c| !c.is_lowercase()) || !first.is_alphabetic();
    // A value is short or quoted: a sentence after a colon is prose.
    let value = value.trim();
    let short = value.split_whitespace().count() <= 4 || value.starts_with(['"', '\'', '[', '{']);
    let data = value.starts_with(['"', '\'', '[', '{', '.', '/', '~', '$'])
        || matches!(value, "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~")
        || value.chars().next().is_some_and(|c| c.is_ascii_digit())
        || value.contains(['/', ':', '=', '_']);
    (shaped && yaml_case && short && !key.chars().all(|c| c.is_ascii_digit())).then_some((true, data))
}

/// The data kind of a line on its own: a log line, a trace frame, JSON, a path or a command line.
fn data_line(line: &str) -> Option<DataKind> {
    let t = line.trim();
    if trace_frame(line) {
        return Some(DataKind::Trace);
    }
    if log_line(t) {
        return Some(DataKind::Log);
    }
    if json_line(t) {
        return Some(DataKind::Json);
    }
    if path_line(t) {
        return Some(DataKind::Path);
    }
    if command_line(t) {
        return Some(DataKind::Command);
    }
    None
}

/// A frame of a stack trace: `    at f (file.js:3:7)`, `\tat a.B.c(B.java:58)`, `  File "x.py", line 3, in f`,
/// `Traceback (most recent call last):`, Go's `goroutine 1 [running]:`.
fn trace_frame(line: &str) -> bool {
    let t = line.trim();
    if t.starts_with("Traceback (most recent call last)") || (t.starts_with("goroutine ") && t.ends_with("]:")) {
        return true;
    }
    if t.starts_with("File \"") && t.contains("\", line ") {
        return true;
    }
    // Rust: `thread 'main' panicked at src/parser.rs:118:22:` and the note after it.
    if t.starts_with("thread '") && t.contains("' panicked at ") || t.starts_with("note: run with `RUST_BACKTRACE") {
        return true;
    }
    if let Some(rest) = t.strip_prefix("at ") {
        // A place in a file: `:12` before `)` or the end, or `.java:`.
        let place = rest.contains(".java:")
            || rest.contains(".kt:")
            || rest
                .trim_end_matches(')')
                .rsplit(':')
                .next()
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        return place && (!rest.contains(' ') || rest.contains(" ("));
    }
    false
}

/// A log line: a time stamp first (`2026-12-04 13:02:11`, `[04/Dec/2026:13:02:11`, `Dec 12 10:47:01`,
/// `13:02:11`), an address followed by ` - ` as access logs write, or a level (`ERROR`, `[INFO]`, `WARN:`).
fn log_line(t: &str) -> bool {
    let bracketed = t.starts_with('[');
    let t = t.strip_prefix('[').unwrap_or(t);
    let b = t.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let at = |i: usize, c: u8| b.get(i) == Some(&c);
    // 2026-12-04T13:02 or 2026/12/04 13:02
    let iso = (0..4).all(digit)
        && (at(4, b'-') || at(4, b'/'))
        && digit(5)
        && digit(6)
        && digit(8)
        && digit(9)
        && (at(10, b'T') || at(10, b' '))
        && digit(11)
        && digit(12)
        && at(13, b':');
    // 13:02:11
    let clock = digit(0) && digit(1) && at(2, b':') && digit(3) && digit(4) && at(5, b':') && digit(6);
    // 04/Dec/2026:13:02:11
    let access = digit(0) && digit(1) && at(2, b'/') && b.get(3).is_some_and(u8::is_ascii_alphabetic) && at(6, b'/');
    // Dec 12 10:47:01, in any language's month (Dez, déc)
    let month = t
        .split(' ')
        .next()
        .is_some_and(|m| (3..=5).contains(&m.chars().count()) && m.chars().all(char::is_alphabetic));
    let syslog = month && {
        let rest = t.split_once(' ').map_or("", |(_, r)| r).trim_start();
        let r = rest.as_bytes();
        let d = |i: usize| r.get(i).is_some_and(u8::is_ascii_digit);
        d(0) && (d(1)
            && r.get(2) == Some(&b' ')
            && d(3)
            && d(4)
            && r.get(5) == Some(&b':')
            && d(6)
            && d(7)
            && r.get(8) == Some(&b':')
            || r.get(1) == Some(&b' ')
                && d(2)
                && d(3)
                && r.get(4) == Some(&b':')
                && d(5)
                && d(6)
                && r.get(7) == Some(&b':'))
    };
    // 192.0.2.17 - - [
    let address = t.split_once(" - ").is_some_and(|(ip, _)| {
        ip.split('.').count() == 4
            && ip
                .split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    });
    // `[ERROR]`; a level without brackets (`ERROR: die Seite lädt nicht`) only next to other log lines.
    let level = bracketed && level_first(t).is_some_and(|rest| rest.starts_with(']'));
    iso || clock || access || syslog || address || level
}

/// The rest of a line that starts with a log level (`ERROR`, `WARN`, `INFO` ...).
fn level_first(t: &str) -> Option<&str> {
    [
        "ERROR", "WARNING", "WARN", "INFO", "DEBUG", "TRACE", "FATAL", "CRITICAL",
    ]
    .iter()
    .find_map(|l| t.strip_prefix(l))
    .filter(|rest| rest.starts_with([']', ':', ' ']))
}

/// A line of JSON: a whole object or array on one line with a key in it, or a `"key": value` line. A lone bracket
/// scores as code and goes with its neighbours ([`settle_runs`]).
fn json_line(t: &str) -> bool {
    if let Some(rest) = t.strip_prefix('"')
        && let Some((_, after)) = rest.split_once('"')
        && after.trim_start().starts_with(':')
    {
        return true;
    }
    (t.starts_with('{') && t.ends_with(['}', ',']) || t.starts_with('[') && t.ends_with([']', ',']))
        && t.contains("\":")
}

/// A path on its own line: one word with two or more separators, or starting `~/`, `./`, `../` or a drive.
fn path_line(t: &str) -> bool {
    let t = t.trim_end_matches(':');
    // A comment is no path, nor is a sentence written without spaces (`国家/地区的患者，`).
    if t.starts_with("//") || t.len() > 260 || t.contains(['，', '。', '、', '！', '？']) {
        return false;
    }
    !t.is_empty() && !t.contains(char::is_whitespace) && path_word(t)
}

/// A word that is a file path, not a link.
fn path_word(w: &str) -> bool {
    if w.contains("://") || w.starts_with("www.") {
        return false;
    }
    let drive = w.len() > 3 && w.as_bytes()[0].is_ascii_alphabetic() && w[1..].starts_with(":\\");
    let slashes = w.matches('/').count();
    let backslashes = w.matches('\\').count();
    let lettered = w.chars().any(char::is_alphabetic);
    let anchored = w.starts_with(['/', '\\']) || ["~/", "./", "../"].iter().any(|p| w.starts_with(p));
    // Without a root, `he/him/his` and `Mo/Di/Mi` are prose: a path then needs a file name or long segments.
    let shaped = anchored
        || w.rsplit(['/', '\\']).next().is_some_and(|last| last.contains('.'))
        || w.split(['/', '\\']).filter(|s| s.chars().count() > 3).count() >= 2;
    let relative = ["~/", "./", "../"].iter().any(|p| w.starts_with(p)) && w.len() > 3;
    lettered && shaped && (drive || slashes >= 2 || backslashes >= 2 || relative)
}

/// The subcommands of a command people paste, which make a line one even without a flag or a path; `None` for a
/// word that is no such command. A `match`, as [`code_start`] is.
fn subcommands(first: &str) -> Option<&'static [&'static str]> {
    Some(match first {
        "git" => &[
            "clone", "commit", "push", "pull", "checkout", "status", "log", "diff", "add", "rebase", "merge", "switch",
            "fetch", "reset", "stash", "init",
        ],
        "npm" => &["install", "i", "run", "start", "test", "ci", "init", "publish"],
        "npx" | "curl" | "wget" | "cd" | "source" | "echo" | "ls" | "cat" | "grep" | "chmod" | "chown" | "ssh"
        | "scp" | "rsync" | "python" | "python3" | "node" | "mkdir" | "rm" | "cp" | "mv" | "tar" | "journalctl" => &[],
        "pnpm" => &["install", "add", "run", "dev", "build", "test"],
        "yarn" => &["install", "add", "dev", "build", "test"],
        "pip" | "pip3" => &["install", "uninstall", "freeze", "list"],
        "docker" => &[
            "run", "build", "compose", "ps", "exec", "pull", "push", "logs", "images",
        ],
        "kubectl" => &["get", "apply", "describe", "logs", "delete", "exec", "rollout"],
        "cargo" => &[
            "build", "run", "test", "add", "install", "check", "clippy", "fmt", "new",
        ],
        "rustup" => &["update", "install", "default", "target", "component"],
        "go" => &["build", "run", "test", "mod", "get", "install", "vet"],
        "make" => &["install", "clean", "all", "build", "test"],
        "sudo" => &[
            "apt",
            "apt-get",
            "dnf",
            "yum",
            "systemctl",
            "docker",
            "pacman",
            "npm",
            "pip",
            "rm",
            "chmod",
            "chown",
            "mkdir",
            "reboot",
        ],
        "brew" => &["install", "update", "upgrade", "services", "uninstall"],
        "apt" | "apt-get" => &["install", "update", "upgrade", "remove"],
        "systemctl" => &["start", "stop", "restart", "status", "enable", "disable"],
        "terraform" => &["init", "plan", "apply", "destroy"],
        "helm" => &["install", "upgrade", "repo", "list"],
        _ => return None,
    })
}

/// A command line: a prompt (`$ `, `PS C:\>`) first, or a known command followed by a flag, a path, a pipe, a
/// redirection, an assignment or one of its subcommands, and no sentence end.
fn command_line(t: &str) -> bool {
    if let Some(rest) = t.strip_prefix("$ ").or_else(|| t.strip_prefix("% ")) {
        return rest
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c == '.' || c == '/');
    }
    if t.starts_with("PS ") && t.contains('>') {
        return true;
    }
    let mut words = t.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let Some(subcommands) = subcommands(first) else {
        return false;
    };
    if t.ends_with(['.', '!', '?']) && !t.ends_with("..") {
        return false;
    }
    let rest: Vec<&str> = words.collect();
    let Some(second) = rest.first() else {
        return false;
    };
    subcommands.contains(second)
        || rest.iter().any(|w| {
            (w.starts_with('-') && w.len() > 1 && w[1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-'))
                || matches!(*w, "|" | "&&" | ">" | ">>" | "2>&1")
                || w.contains('/')
                || w.contains('=')
                || w.starts_with('$')
                || (first == "echo" && w.starts_with('"'))
        })
}

/// First words that start a line of code in one of the languages people paste, and shell commands; sorted, so a
/// line's first word is found by binary search (this runs on every line of a message).
const CODE_STARTS: &[&str] = &[
    "#!/bin/bash",
    "#!/usr/bin/env",
    "#define",
    "#endif",
    "#ifdef",
    "#ifndef",
    "#include",
    "*/",
    "--",
    "/*",
    "//",
    "<!--",
    "@Override",
    "@app",
    "ALTER",
    "CREATE",
    "DELETE",
    "DROP",
    "FROM",
    "File",
    "GROUP",
    "INSERT",
    "JOIN",
    "ORDER",
    "SELECT",
    "System.out",
    "Traceback",
    "UPDATE",
    "WHERE",
    "[",
    "]",
    "apt",
    "apt-get",
    "async",
    "at",
    "await",
    "brew",
    "cargo",
    "case",
    "cat",
    "catch",
    "cd",
    "chmod",
    "class",
    "console.log",
    "const",
    "cp",
    "crate",
    "curl",
    "def",
    "defer",
    "do",
    "docker",
    "done",
    "echo",
    "elif",
    "else",
    "end",
    "enum",
    "esac",
    "except",
    "export",
    "fi",
    "finally",
    "find",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "git",
    "go",
    "grep",
    "if",
    "impl",
    "import",
    "interface",
    "kubectl",
    "lambda",
    "let",
    "loop",
    "ls",
    "make",
    "match",
    "mkdir",
    "mod",
    "mv",
    "namespace",
    "node",
    "npm",
    "npx",
    "package",
    "pip",
    "pnpm",
    "println!",
    "private",
    "protected",
    "pub",
    "public",
    "python",
    "python3",
    "raise",
    "return",
    "rm",
    "set",
    "ssh",
    "static",
    "struct",
    "sudo",
    "switch",
    "template",
    "then",
    "throw",
    "trait",
    "try",
    "type",
    "typedef",
    "use",
    "using",
    "var",
    "wget",
    "where",
    "while",
    "with",
    "yarn",
    "yield",
    "{",
    "}",
];

/// Whether `first` is one of [`CODE_STARTS`].
fn code_start(first: &str) -> bool {
    CODE_STARTS.binary_search(&first).is_ok()
}

/// First words' starts that make a line code (`self.items`, `print(x)`, `std::mem`).
const CODE_PREFIXES: [&str; 5] = ["self.", "this.", "print(", "fmt.", "std::"];

/// Whether a word counts as code for a line's score: brackets, operators, `snake_case`, `camelCase`, `a.b`,
/// `::`, a `$` variable.
fn scored_code_word(word: &str) -> bool {
    if let Some(camel) = plain_word(word) {
        return camel;
    }
    // An aside's brackets around a word (`(Verse`, `1)`) are prose's.
    let w = trim_word(word);
    let w = trim_word(w.strip_prefix('(').unwrap_or(w));
    let w = if w.matches('(').count() < w.matches(')').count() {
        trim_word(w.strip_suffix(')').unwrap_or(w))
    } else {
        w
    };
    // A link is no code: huh? takes it out on its own.
    if w.chars().nth(1).is_none() || crate::prose::is_address(w) {
        return false;
    }
    if w.contains(['(', ')', '{', '}', '[', ']', ';', '=', '<', '>', '$', '\\', '|', '&'])
        || w.contains("::")
        || w.contains("->")
    {
        return true;
    }
    weak_code_word(w)
}

/// For a word of letters only (ASCII or not), with sentence punctuation around it at most, whether it is
/// `camelCase`; `None` for any other word. Most words of a message are such words, and this tells them in one
/// pass over their bytes, where the full checks take several.
fn plain_word(word: &str) -> Option<bool> {
    let w = word.trim_matches(|c: char| matches!(c, ',' | '.' | '!' | '?' | ':' | ';' | '"' | '\''));
    let b = w.as_bytes();
    if b.is_empty() || !b.iter().all(|&c| c.is_ascii_alphabetic() || c >= 0x80) {
        return None;
    }
    if b.is_ascii() {
        return Some((2..b.len()).any(|i| b[i].is_ascii_uppercase() && b[i - 1].is_ascii_lowercase()));
    }
    let mut before: Option<char> = None;
    for (i, c) in w.chars().enumerate() {
        if i >= 2 && c.is_uppercase() && before.is_some_and(char::is_lowercase) {
            return Some(true);
        }
        before = Some(c);
    }
    Some(false)
}

/// Sentence punctuation around a word.
fn trim_word(word: &str) -> &str {
    word.trim_matches(|c: char| {
        matches!(
            c,
            ',' | '.' | '!' | '?' | ':' | ';' | '"' | '\'' | '«' | '»' | '“' | '”' | '、' | '。'
        )
    })
}

/// `snake_case`, `camelCase` (a lower-case letter then a capital, after the first two letters: not `iPhone`), or
/// a dot between letters as in a member access (`items.iter`), but not an abbreviation (`z.B.`, `e.g.`).
fn weak_code_word(w: &str) -> bool {
    // One pass over the characters with the one before and after each, without collecting them: this runs on
    // every word of a message.
    let n = w.chars().count();
    let mut chars = w.chars().enumerate().peekable();
    let mut before: Option<char> = None;
    while let Some((i, c)) = chars.next() {
        let after = chars.peek().map(|&(_, a)| a);
        if let (Some(b), Some(a)) = (before, after)
            && (c == '_' && b.is_alphanumeric() && a.is_alphanumeric()
                || c == '.' && b.is_alphanumeric() && a.is_alphabetic() && n - i > 3)
        {
            return true;
        }
        if i >= 2 && c.is_uppercase() && before.is_some_and(char::is_lowercase) {
            return true;
        }
        before = Some(c);
    }
    false
}

/// How much a word inside a sentence looks like code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A word of prose.
    Word,
    /// `snake_case`, `camelCase`, `a.b`: code in a message that holds code, but also brand names (`YouTube`) and
    /// file names in prose, so it goes only when the message has code lines.
    Weak,
    /// A call, an operator, brackets, a path, a `$` variable: code wherever it is.
    Strong,
}

/// The shape of a word inside a sentence. A word holding Japanese or Chinese is a whole clause written without
/// spaces, and stays.
pub(crate) fn word_shape(word: &str) -> Shape {
    if let Some(camel) = plain_word(word) {
        // CJK has no capitals, so a word glued to Japanese or Chinese is a plain word here too.
        return if camel { Shape::Weak } else { Shape::Word };
    }
    if word
        .chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}'))
    {
        return Shape::Word;
    }
    let w = trim_word(word);
    if w.chars().nth(1).is_none() {
        return Shape::Word;
    }
    if strong_code_word(w) {
        Shape::Strong
    } else if weak_code_word(w) {
        Shape::Weak
    } else {
        Shape::Word
    }
}

/// A call (`fetchData()`, `items.iter().map(`), an operator between names (`a=b`, `x->y`, `==`, `=>`, `::`,
/// `&&`), braces, an index (`a[0]`), a `$` variable, a tag (`<div>`, `Vec<T>`) or a path. Not prose's
/// parentheses: `(see`, `file(s)`, `Lehrer(innen)`.
fn strong_code_word(w: &str) -> bool {
    const OPERATORS: [&str; 11] = ["::", "->", "=>", "==", "!=", "&&", "||", "+=", "</", "/>", "();"];
    if OPERATORS.iter().any(|op| w.contains(op)) || w.contains(['{', '}']) {
        return true;
    }
    let b = w.as_bytes();
    let name = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    for (i, &c) in b.iter().enumerate() {
        let after_name = i > 0 && name(i - 1);
        match c {
            // `f()`, `f(x)`, `a.b(c)`: a call after a letter or `_`, closed in the word. Not `word(word)` with
            // nothing code-like about it, `Buffalo(` before a space, or a time's `9.30(0230 UTC)`.
            b'(' if i > 0 && (b[i - 1].is_ascii_alphabetic() || b[i - 1] == b'_') => {
                let inside = &w[i + 1..];
                if let Some(end) = inside.find(')') {
                    let body = &inside[..end];
                    let plain = !body.is_empty()
                        && body.chars().all(char::is_alphabetic)
                        && w[..i].chars().all(char::is_alphabetic);
                    if !plain {
                        return true;
                    }
                }
            }
            // `a[0]`, but not a citation (`Wikipedia[1]`).
            b'[' if after_name => {
                let inside = w[i + 1..].trim_end_matches(['.', ',', ';', ':']);
                let citation = inside
                    .strip_suffix(']')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
                if !citation {
                    return true;
                }
            }
            b'=' if after_name && name(i + 1) => return true,
            // `$HOME`, `${x}`, `$(cmd)`, but not a ticker (`$BTC`).
            b'$' if b
                .get(i + 1)
                .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'{' | b'(')) =>
            {
                let rest = &w[i + 1..];
                let ticker = (2..=5).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_uppercase());
                if !ticker {
                    return true;
                }
            }
            b'<' if after_name && w[i + 1..].contains('>') => return true,
            // `a;b`, but not an HTML entity (`&quot;`, `&#39;`) or a time typed with `;` (`11;29`).
            b';' if i + 1 < b.len() && i > 0 && !b[i - 1].is_ascii_digit() && !entity(&w[..i]) => return true,
            _ => {}
        }
    }
    path_word(w)
}

/// The asides of a line of prose: `(...)` after a space or at the start, with no code symbol inside and a space,
/// the end or sentence punctuation after it (`Jordi Pujol (1980-2003)`, `(Chorus)`, `Fabrik (Factory Method)`),
/// and whether the line ends with one. `if (x == 1)` and `f(x)` are not asides.
fn asides(t: &str) -> (usize, bool) {
    let b = t.as_bytes();
    let (mut found, mut ends) = (0, false);
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') {
            let Some(len) = t[i + 1..].find(')') else {
                break;
            };
            let close = i + 1 + len;
            let inside = &t[i + 1..close];
            let after = b.get(close + 1).copied();
            let plain = !inside.is_empty()
                && !inside.contains(['=', ';', '{', '}', '<', '>', '"', '\'', '(', '[', '$', '&', '|', '*'])
                && after.is_none_or(|c| matches!(c, b' ' | b'\t' | b'.' | b',' | b';' | b':' | b'!' | b'?'));
            if plain {
                found += 1;
                ends |= close + 1 == b.len();
            }
            i = close + 1;
            continue;
        }
        i += 1;
    }
    (found, ends)
}

/// Which of the operators `==`, `!=`, `=>`, `->`, `::`, `&&`, `||`, ` = `, `+=`, `()`, `):`, `</`, `/>` a line
/// holds, one bit each, in one pass over its bytes.
fn operators(t: &str) -> u16 {
    let b = t.as_bytes();
    let mut found = 0u16;
    for i in 0..b.len().saturating_sub(1) {
        found |= match (b[i], b[i + 1]) {
            (b'=', b'=') => 1,
            (b'!', b'=') => 1 << 1,
            (b'=', b'>') => 1 << 2,
            (b'-', b'>') => 1 << 3,
            (b':', b':') => 1 << 4,
            (b'&', b'&') => 1 << 5,
            (b'|', b'|') => 1 << 6,
            (b' ', b'=') if b.get(i + 2) == Some(&b' ') => 1 << 7,
            (b'+', b'=') => 1 << 8,
            (b'(', b')') => 1 << 9,
            (b')', b':') => 1 << 10,
            (b'<', b'/') => 1 << 11,
            (b'/', b'>') => 1 << 12,
            _ => 0,
        };
    }
    found
}

/// Whether `before` ends with the start of an HTML entity, `&quot` or `&#39`, whose `;` comes next.
fn entity(before: &str) -> bool {
    before.rfind('&').is_some_and(|at| {
        let name = &before[at + 1..];
        (2..=8).contains(&name.len())
            && (name.bytes().all(|c| c.is_ascii_alphabetic())
                || name
                    .strip_prefix('#')
                    .is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit())))
    })
}

/// The score of one line: at [`THRESHOLD`] or more it is code.
fn line_score(line: &str) -> f32 {
    // Inline code between backticks is markdown, which huh? already takes out: it does not make the line around
    // it code.
    let unticked: std::borrow::Cow<'_, str> = if line.bytes().filter(|&b| b == b'`').nth(1).is_some() {
        line.split('`').step_by(2).collect::<Vec<_>>().join(" ").into()
    } else {
        line.into()
    };
    let t = unticked.trim();
    if t.is_empty() {
        return 0.0;
    }
    let (mut visible, mut symbols, mut brackets, mut cjk) = (0, 0, 0, 0);
    for c in t.chars().filter(|c| !c.is_whitespace()) {
        visible += 1;
        if matches!(c, '{' | '}' | '(' | ')' | '[' | ']' | '<' | '>') {
            brackets += 1;
            symbols += 1;
        } else if matches!(
            c,
            ';' | '='
                | '+'
                | '*'
                | '/'
                | '%'
                | '&'
                | '|'
                | '^'
                | '!'
                | '~'
                | '$'
                | '\\'
                | '@'
                | ':'
                | '#'
                | '"'
                | '\''
                | '`'
                | ','
                | '.'
                | '-'
                | '_'
        ) {
            symbols += 1;
        }
        if matches!(c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}') {
            cjk += 1;
        }
    }
    let (asides, ends_aside) = asides(t);
    symbols -= 2 * asides;
    brackets -= 2 * asides;
    let n = count(visible);
    let mut score = 3.0 * count(symbols) / n + 4.0 * count(brackets) / n;
    // A comma ends a list item or an argument in code, and a clause in prose (`Just after 11:00,`): it counts
    // only with a bracket (not an aside's) or `=` on the line.
    let comma_code = !t.ends_with(',') || brackets > 0 || t.contains('=');
    if t.ends_with([';', '{', '}', ')', '(', '[', ']', ',']) && !ends_aside && comma_code {
        score += 1.0;
    }
    // Python's block opener: a line ending in `:` with a bracket or a keyword before it.
    if t.ends_with(':') && (t.contains('(') || t.starts_with("else") || t.starts_with("try")) {
        score += 1.0;
    }
    let first = t.split_whitespace().next().unwrap_or_default();
    if code_start(first) || CODE_PREFIXES.iter().any(|k| first.starts_with(k)) {
        score += 1.0;
    }
    if ["//", "/*", "* ", "--", "# ", "#!"].iter().any(|m| t.starts_with(m)) {
        score += 0.6;
    }
    if unticked.starts_with("    ") || unticked.starts_with('\t') {
        score += 0.5;
    }
    // A JSON key (`"name": ...`), or an indented YAML key (`  name: ...`).
    if let Some(rest) = t.strip_prefix('"')
        && rest
            .split_once('"')
            .is_some_and(|(_, after)| after.trim_start().starts_with(':'))
    {
        score += 2.0;
    }
    if unticked.starts_with("  ")
        && t.split_once(':')
            .is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)))
    {
        score += 1.0;
    }
    // A line in Japanese or Chinese with no brackets or operators is prose: those scripts are rare in code.
    if count(cjk) / n > 0.5 {
        score -= 1.0;
    }
    score + words_score(t)
}

/// The part of a line's score its words give: code-shaped words for, plain words and a sentence's end against.
fn words_score(t: &str) -> f32 {
    let mut score = 0.0;
    let (mut words, mut shaped, mut plain) = (0, 0, 0);
    for w in t.split_whitespace() {
        words += 1;
        if let Some(camel) = plain_word(w) {
            shaped += usize::from(camel);
            plain += 1;
            continue;
        }
        shaped += usize::from(scored_code_word(w));
        plain += usize::from(w.chars().all(|c| c.is_alphabetic() || ",.!?;:'’«»\"-".contains(c)));
    }
    score += 1.5 * count(shaped) / count(words);
    score += 0.5 * f32::from(u8::try_from(operators(t).count_ones()).unwrap_or(u8::MAX));
    // Prose: several plain words, ending like a sentence.
    if words >= 4 {
        score -= 1.5 * count(plain) / count(words);
    }
    if t.ends_with(['.', '!', '?', '。', '？', '！', '…']) && !t.ends_with("...") && words >= 3 {
        score -= 0.7;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::{DataKind, LineKind, Shape, lines, word_shape};

    fn kinds(text: &str) -> Vec<LineKind> {
        lines(text, true).into_iter().map(|l| l.kind).collect()
    }

    const P: LineKind = LineKind::Prose;
    const C: LineKind = LineKind::Code;

    #[test]
    fn a_french_python_block_in_german_prose_is_found() {
        let text = "Kannst du bitte diesen Code reviewen? Mir kommt die Schleife komisch vor:\n\ndef calculer_moyenne(notes):\n    # On ignore les notes vides\n    total = 0\n    for note in notes:\n        total += note\n    return total / len(notes)\n\nWas passiert, wenn die Liste leer ist?";
        assert_eq!(kinds(text), [P, P, C, C, C, C, C, C, P, P]);
    }

    #[test]
    fn prose_has_no_code_lines() {
        for text in [
            "Ich habe das Paket gestern abgeschickt.\nEs sollte morgen ankommen.",
            "Pros:\n- fast\n- cheap\nCons:\n- loud",
            "Note: this is important.\nName: John",
            "for example, this works fine (see the docs).",
            "If you go there, take an umbrella; it rains.",
            "make sure you have enough time",
            "10:30 works for me, see you then",
        ] {
            assert!(kinds(text).iter().all(|k| *k == P), "{text:?}: {:?}", kinds(text));
        }
    }

    #[test]
    fn data_lines_get_their_kind() {
        let log = "Das steht im Log:\n2026-12-04 13:02:11 ERROR payment provider timed out\n2026-12-04 13:02:12 INFO retrying";
        assert_eq!(kinds(log)[1], LineKind::Data(DataKind::Log));
        let trace = "Was heißt das?\nTypeError: Cannot read properties of undefined (reading 'map')\n    at renderList (src/List.tsx:23:31)\n    at render (src/App.tsx:5:3)";
        assert_eq!(kinds(trace)[1..], [LineKind::Data(DataKind::Trace); 3]);
        let json = "Hier:\n{\"stadt\": \"Köln\", \"plz\": \"50667\"}";
        assert_eq!(kinds(json)[1], LineKind::Data(DataKind::Json));
        let path = "Die Datei liegt unter\n/usr/local/etc/nginx/nginx.conf";
        assert_eq!(kinds(path)[1], LineKind::Data(DataKind::Path));
        let command = "Führe das aus:\nkubectl -n staging logs deploy/api --since=1h | grep -i timeout";
        assert_eq!(kinds(command)[1], LineKind::Data(DataKind::Command));
        let yaml = "Meine Config:\nservices:\n  web:\n    image: nginx:1.27\n    restart: unless-stopped";
        assert_eq!(kinds(yaml)[1..], [LineKind::Data(DataKind::Yaml); 4]);
    }

    #[test]
    fn fenced_lines_are_fenced_and_the_rule_can_be_off() {
        let text = "Hier:\n```\nx = 1\n```\ndef f(x):\n    return x";
        assert_eq!(
            kinds(text),
            [P, LineKind::Fenced, LineKind::Fenced, LineKind::Fenced, C, C]
        );
        let off: Vec<LineKind> = lines(text, false).into_iter().map(|l| l.kind).collect();
        assert_eq!(off[4..], [P, P]);
    }

    #[test]
    fn neighbours_traces_comments_and_runs() {
        const T: LineKind = LineKind::Data(DataKind::Trace);
        // A block comment and a docstring run to their closers.
        let block = "Schau:\nint f() {\n/* Diese Funktion gibt die Summe\n   aller Werte zurück */\n  return 1;\n}";
        assert_eq!(kinds(block)[1..], [C; 5]);
        let doc = "So:\ndef f():\n    \"\"\"Gibt die Summe\n    aller Werte zurück.\"\"\"\n    return 1";
        assert_eq!(kinds(doc)[1..], [C; 4]);
        // A Python trace quotes code under `File`, and ends with its exception.
        let python = "Hilfe:\nTraceback (most recent call last):\n  File \"x.py\", line 3, in f\n    return 1 / 0\nZeroDivisionError: division by zero";
        assert_eq!(kinds(python)[1..], [T; 4]);
        // A Rust panic's message follows `panicked at`.
        let rust = "Was ist das?\nthread 'main' panicked at src/parser.rs:118:22:\ncalled `Option::unwrap()` on a `None` value";
        assert_eq!(kinds(rust)[1..], [T; 2]);
        // Prompts, syslog and access logs.
        for (line, kind) in [
            ("$ ls -la /tmp", DataKind::Command),
            ("PS C:\\Users\\me> dir", DataKind::Command),
            ("Dez 03 22:41:09 server Starte Sicherung", DataKind::Log),
            (
                "192.0.2.17 - - [04/Dec/2026:13:02:11 +0100] \"GET / HTTP/1.1\" 200",
                DataKind::Log,
            ),
            ("[ERROR] connection refused", DataKind::Log),
        ] {
            assert_eq!(kinds(&format!("Das kam:\n{line}"))[1], LineKind::Data(kind), "{line}");
        }
        // A level without brackets is a log line only among log lines.
        let levels = "Log:\n2026-12-04 13:02:11 started\nERROR: payment provider timed out";
        assert_eq!(kinds(levels)[2], LineKind::Data(DataKind::Log));
        // A run of code with a JSON-looking line in it is the program's.
        let mixed = "Hier:\nconst cfg = {\n  \"name\": \"huh\",\n};\nrun(cfg);";
        assert_eq!(kinds(mixed)[1..], [C; 4]);
        // A comment line next to code is the code's; a heading with words is not.
        let commented = "So:\n// Summe bilden\nlet x = a + b;";
        assert_eq!(kinds(commented)[1..], [C; 2]);
        let heading = "So:\n# Die Installation auf dem Server\nnpm install --save lodash";
        assert_eq!(kinds(heading)[1], P);
    }

    #[test]
    fn code_starts_are_sorted_for_the_binary_search() {
        assert!(super::CODE_STARTS.windows(2).all(|w| w[0] < w[1]));
        assert!(super::code_start("def") && super::code_start("}") && !super::code_start("Def"));
    }

    #[test]
    fn words_are_shaped() {
        assert_eq!(word_shape("fetchData()"), Shape::Strong);
        assert_eq!(word_shape("items.iter().map(|x|"), Shape::Strong);
        assert_eq!(word_shape("a=b"), Shape::Strong);
        assert_eq!(word_shape("/usr/local/bin"), Shape::Strong);
        assert_eq!(word_shape("nombre_total"), Shape::Weak);
        assert_eq!(word_shape("calculerMoyenne"), Shape::Weak);
        for word in [
            "(see",
            "file(s)",
            "Lehrer(innen)",
            "iPhone",
            "z.B.",
            "état-major,",
            "and/or",
            "e.g.",
            "(2026)",
        ] {
            assert_eq!(word_shape(word), Shape::Word, "{word}");
        }
    }
}
