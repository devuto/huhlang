//! The `huh` command, as a library so its behaviour is tested without spawning processes.
//!
//! Input is texts on the command line, or standard input read line by line: each line a text, or with
//! `--field`, each line a JSON record with the text at a path. Output is one line per input line, in input
//! order, while lines are spread over every core. A line that cannot be read is printed back unchanged and
//! reported on standard error, so output stays line for line with input.

use std::fmt::{self, Write as _};
use std::io::{BufRead, Write};
use std::process::ExitCode;

use huhlang::{ATTRIBUTION, Model, SpanKind, UnknownLanguages, script_counts};
use huhlang_json::{Huh, Offsets, Settings, kind_name};
use serde_json::Value;

/// The text `huh --help` prints.
pub const USAGE: &str = "\
usage: huh [OPTIONS] [TEXT...]
  Prints the language of each TEXT (each argument is one text), or of each line of standard input, as one JSON
  line each: {\"lang\":\"eng\",\"sure\":0.97}. Languages are ISO 639-3 codes. \"sure\" is the chance the answer
  is right, calibrated on huh?'s tuning sets (an answer at 0.9 was right 9 times in 10 there). \"und\" means
  huh? cannot tell: no letter, under 3 letters, or a best guess under 0.5; its guesses are then in \"rivals\",
  which otherwise names the languages that came close. A TEXT that starts with - goes after --. huh?'s model is
  compiled in: nothing is downloaded.

  --only CODES            consider only these languages, comma-separated (eng,rus); a code huh?'s model does
                          not know is refused (--languages lists its 212)
  --ignore CODES          never answer these languages; a text the model reads as one of them is \"und\"
                          unless it gives another language at least 0.01
  --min-length N          answer \"und\" below N UTF-16 units (default 0)
  --top N                 add \"top\": the N most probable languages with the model's probabilities
  --spans                 add \"spans\": the text in parts by language, each {\"start\",\"end\",\"lang\",\"sure\"}
                          (and \"rivals\" when some came close) with start and end in UTF-8 bytes of the text
                          read (with --field, of the decoded string, not of the record's line); a part
                          changes language only when its evidence beats the cost of a switch, so a lone
                          foreign word is not a part of its own. Code and data on lines of their own are
                          parts of their own, with \"lang\":\"und\" and \"kind\": code, json, yaml, log,
                          trace, path or command. A code part has \"code\": its programming language
                          (python, rust ...) when a fence's tag or a shebang names it, or for a part of 6
                          lines or more; a shorter one is just code
  --no-code-lines         find code only in markdown fences (any marker closes one) and between backticks:
                          the line rule (pasted code, logs, JSON, stack traces, commands and code-shaped
                          words in sentences) is not run. With the rule on, a message that is only code is
                          \"und\" (no prose)
  --no-code-language      with --spans, do not name a code part's programming language (nothing of it runs,
                          but reading comments still picks the code's syntax with its table)
  --no-code-text          with --spans, do not read the language of a code or data part's comments, strings
                          and names (nothing of it runs). On, a part has \"comments\": {\"lang\",\"sure\"},
                          named from 40 characters (else \"und\" with the guess in \"rivals\"), and, from 11
                          name words, \"names\" with \"provisional\":true; --scripts adds the part's letters
                          per writing system
  --no-chat-markers       do not read chat markers (nothing of it runs). On, a message of only laughter or
                          short forms that casual chat writes in one language more than others (kkkk, vc:
                          Portuguese; jajaja: Spanish; mdr: French; www: Japanese; 555: Thai) is \"und\"
                          with that language in \"rivals\" at 0.30: a lean, never an answer
  --scripts               add \"scripts\": letters per writing system, exact on any length
  --field PATH            each line is a JSON object; the text is at PATH (dot-separated keys and array
                          indexes, e.g. message.content.0). A value that is not a string contributes all of its
                          string values, keys skipped; a missing value is an empty text (\"und\"). The line is
                          printed back with \"huh\" added before its closing brace.
  --whole                 read standard input as one text, not line by line
  --plain                 print only the language code (with --top: code and probability pairs; with
                          --spans: start-end:code for each part)
  --languages             print the languages huh? can answer, one code per line
  --attribution           print the notice huh?'s model ships with: the sources it learnt from and their licences
  -V, --version           print huh's version
  -h, --help              this text
exit: 0 every line read, 1 a line could not be read (reported on standard error), 2 bad arguments
licence: huh?'s code is under the Apache License 2.0, its model under the huh? Model Licence 1.0 (LICENSE-MODEL,
  next to this program in its release) and franc's writing-system table under the MIT License (NOTICE); using the
  model means you accept its licence
";

/// The text `huh --version` prints: the command's name and the version of huh? it was built from.
pub const VERSION: &str = concat!("huh ", env!("CARGO_PKG_VERSION"), "\n");

/// What the command was asked to do.
#[derive(Debug)]
pub enum Command {
    /// Name the language of texts.
    Detect(Box<Options>),
    /// Print `USAGE`.
    Help,
    /// Print these language codes, one per line.
    Languages(Vec<&'static str>),
    /// Print this text: the model's attribution notice, or [`VERSION`].
    Print(&'static str),
}

/// The command's settings, parsed from its arguments.
#[derive(Debug)]
pub struct Options {
    /// The model, writing spans in bytes as the command prints them.
    huh: Huh,
    top: usize,
    scripts: bool,
    spans: bool,
    input: Input,
    plain: bool,
    texts: Vec<String>,
}

/// How standard input is read when no TEXT is given.
#[derive(Debug)]
enum Input {
    /// Each line is a text.
    Lines,
    /// All of it is one text.
    Whole,
    /// Each line is a JSON record with the text at this path.
    Field(Vec<String>),
}

/// Why [`parse`] refused the arguments. Its text is the message the command prints on standard error.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArgsError {
    /// An option that takes a value came last.
    MissingValue(&'static str),
    /// An option huh? does not have.
    UnknownOption(String),
    /// An option's value is not a whole number.
    NotANumber {
        /// The option.
        option: &'static str,
        /// The value it was given.
        value: String,
    },
    /// `--field` came with a TEXT or `--whole`.
    FieldWithText,
    /// `--only` named codes the model does not know.
    UnknownLanguages(UnknownLanguages),
}

impl fmt::Display for ArgsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgsError::MissingValue(option) => write!(f, "{option} needs a value"),
            ArgsError::UnknownOption(option) => {
                write!(
                    f,
                    "unknown option {option} (a text that starts with - goes after --)\n\n{USAGE}"
                )
            }
            ArgsError::NotANumber { option, value } => write!(f, "{option} needs a whole number, not {value:?}"),
            ArgsError::FieldWithText => {
                f.write_str("--field reads JSON lines from standard input; it takes no TEXT and no --whole")
            }
            ArgsError::UnknownLanguages(unknown) => write!(f, "--only: {unknown} (huh --languages lists them)"),
        }
    }
}

impl std::error::Error for ArgsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ArgsError::UnknownLanguages(unknown) => Some(unknown),
            _ => None,
        }
    }
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// An [`ArgsError`] for arguments the command cannot run with.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, ArgsError> {
    let mut languages = false;
    let (mut only, mut ignore, mut min_length) = (Vec::new(), Vec::new(), None);
    let (mut top, mut scripts, mut field, mut whole, mut plain) = (1, false, None, false, false);
    let (mut spans, mut code_lines, mut code_language, mut code_text) = (false, true, true, true);
    let mut chat_markers = true;
    let mut texts = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |option: &'static str| args.next().ok_or(ArgsError::MissingValue(option));
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--only" => only = codes(&value("--only")?),
            "--ignore" => ignore = codes(&value("--ignore")?),
            "--min-length" => min_length = Some(number("--min-length", value("--min-length")?)?),
            "--top" => top = number("--top", value("--top")?)?.max(1),
            "--scripts" => scripts = true,
            "--spans" => spans = true,
            "--no-code-lines" => code_lines = false,
            "--no-code-language" => code_language = false,
            "--no-code-text" => code_text = false,
            "--no-chat-markers" => chat_markers = false,
            "--field" => field = Some(value("--field")?.split('.').map(str::to_owned).collect()),
            "--whole" => whole = true,
            "--plain" => plain = true,
            "--languages" => languages = true,
            "--attribution" => return Ok(Command::Print(ATTRIBUTION)),
            "-V" | "--version" => return Ok(Command::Print(VERSION)),
            "--" => texts.extend(args.by_ref()),
            option if option.starts_with('-') && option.len() > 1 => return Err(ArgsError::UnknownOption(arg)),
            _ => texts.push(arg),
        }
    }
    if field.is_some() && (whole || !texts.is_empty()) {
        return Err(ArgsError::FieldWithText);
    }
    if languages {
        return Ok(Command::Languages(Model::languages().to_vec()));
    }
    let model = Settings {
        only,
        ignore,
        min_length: min_length.unwrap_or(0),
        code_lines,
        code_language,
        code_text,
        chat_markers,
    }
    .model()
    .map_err(ArgsError::UnknownLanguages)?;
    let huh = Huh::from_model(model, Offsets::Bytes);
    Ok(Command::Detect(Box::new(Options {
        huh,
        top,
        scripts,
        spans,
        input: match (field, whole) {
            (Some(path), _) => Input::Field(path),
            (None, true) => Input::Whole,
            (None, false) => Input::Lines,
        },
        plain,
        texts,
    })))
}

fn codes(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .collect()
}

fn number(option: &'static str, value: String) -> Result<usize, ArgsError> {
    value.parse().map_err(|_| ArgsError::NotANumber { option, value })
}

/// Lines handed to the threads at a time: enough to keep every core busy, few enough to stream.
const CHUNK: usize = 16 * 1024;

/// One input line's outcome: its output line, or the input line unchanged with why it could not be read.
type LineResult = Result<String, (Vec<u8>, String)>;

/// Runs the command. Returns whether every input line was read.
///
/// # Errors
///
/// The first error reading `input` or writing `output` or `errors`.
pub fn run(
    options: &Options,
    mut input: impl BufRead,
    output: &mut impl Write,
    errors: &mut impl Write,
) -> std::io::Result<bool> {
    if !options.texts.is_empty() {
        for text in &options.texts {
            writeln!(output, "{}", options.describe(text))?;
        }
        return Ok(true);
    }
    if matches!(options.input, Input::Whole) {
        let mut text = String::new();
        input.read_to_string(&mut text)?;
        // The newline that ends the last line (echo writes one) is not part of the text.
        let text = text
            .strip_suffix('\n')
            .map_or(text.as_str(), |t| t.strip_suffix('\r').unwrap_or(t));
        writeln!(output, "{}", options.describe(text))?;
        return Ok(true);
    }

    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut all_read = true;
    let mut number = 0usize;
    loop {
        let chunk = read_chunk(&mut input)?;
        if chunk.is_empty() {
            break;
        }
        let per_thread = chunk.len().div_ceil(threads);
        let results: Vec<Vec<LineResult>> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .chunks(per_thread)
                .map(|part| scope.spawn(move || part.iter().map(|line| options.line(line)).collect()))
                .collect();
            // A thread that panicked passes its panic on to the caller, as if the work had run here.
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                .collect()
        });
        for result in results.into_iter().flatten() {
            number += 1;
            match result {
                Ok(line) => writeln!(output, "{line}")?,
                Err((line, why)) => {
                    all_read = false;
                    writeln!(errors, "huh: line {number}: {why}")?;
                    output.write_all(&line)?;
                    output.write_all(b"\n")?;
                }
            }
        }
    }
    Ok(all_read)
}

/// Up to `CHUNK` lines as bytes, without their line endings, so a line that is not UTF-8 is reported on its own.
fn read_chunk(input: &mut impl BufRead) -> std::io::Result<Vec<Vec<u8>>> {
    let mut chunk = Vec::new();
    while chunk.len() < CHUNK {
        let mut line = Vec::new();
        if input.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
        }
        chunk.push(line);
    }
    Ok(chunk)
}

impl Options {
    /// One output line for one input line.
    fn line(&self, raw: &[u8]) -> LineResult {
        let fail = |why: String| Err((raw.to_vec(), why));
        let Ok(line) = std::str::from_utf8(raw) else {
            return fail("not UTF-8".to_owned());
        };
        let Input::Field(path) = &self.input else {
            return Ok(self.describe(line));
        };
        let record = match serde_json::from_str::<Value>(line) {
            Ok(Value::Object(record)) => record,
            Ok(_) => return fail("not a JSON object".to_owned()),
            Err(e) => return fail(format!("not JSON: {e}")),
        };
        if record.contains_key("huh") {
            return fail("the record already has a \"huh\" key".to_owned());
        }
        let mut steps = path.iter();
        let first = steps.next().and_then(|key| record.get(key));
        let found = steps.try_fold(first, |value, step| {
            Some(match value? {
                Value::Object(map) => map.get(step),
                Value::Array(items) => step.parse::<usize>().ok().and_then(|i| items.get(i)),
                _ => None,
            })
        });
        let text = match found.flatten() {
            Some(Value::String(text)) => text.clone(),
            Some(value) => strings_of(value),
            None => String::new(),
        };
        // The record is printed back byte for byte, with the result added before its closing brace, so key order,
        // number formatting and any trailing whitespace are untouched.
        let Some(close) = line.rfind('}') else {
            return fail("not a JSON object".to_owned());
        };
        let separator = if record.is_empty() { "" } else { "," };
        Ok(format!(
            "{}{separator}\"huh\":{}{}",
            &line[..close],
            self.describe(&text),
            &line[close..]
        ))
    }

    /// The result for one text, as a JSON object (or the plain form).
    fn describe(&self, text: &str) -> String {
        let model = self.huh.model();
        let answer = model.identify(text);
        let ranking = if self.top > 1 {
            model.top(text, self.top)
        } else {
            Vec::new()
        };
        if self.plain {
            if self.spans {
                return model
                    .spans(text)
                    .iter()
                    .map(|s| {
                        let part = match s.kind {
                            SpanKind::Code(Some(language)) => language,
                            kind => kind_name(kind).unwrap_or(s.lang()),
                        };
                        format!("{}-{}:{part}", s.range.start, s.range.end)
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            if self.top <= 1 || ranking.is_empty() {
                return answer.lang.to_owned();
            }
            return ranking
                .iter()
                .map(|(code, score)| format!("{code} {}", number_json(*score)))
                .collect::<Vec<_>>()
                .join(" ");
        }
        // Writing to a String cannot fail, so the results of `write!` are ignored.
        let mut out = String::from("{");
        huhlang_json::answer_fields(&mut out, &answer);
        if self.top > 1 {
            let pairs: Vec<String> = ranking
                .iter()
                .map(|(code, score)| format!("[\"{code}\",{}]", number_json(*score)))
                .collect();
            let _ = write!(out, ",\"top\":[{}]", pairs.join(","));
        }
        if self.scripts {
            let counts: Vec<String> = script_counts(text)
                .iter()
                .map(|c| format!("\"{}\":{}", c.script, c.characters))
                .collect();
            let _ = write!(out, ",\"scripts\":{{{}}}", counts.join(","));
        }
        if self.spans {
            out.push_str(",\"spans\":[");
            self.huh.write_spans(&mut out, text, self.scripts);
            out.push(']');
        }
        out.push('}');
        out
    }
}

/// Every string value inside `value`, depth first, keys skipped, one per line.
fn strings_of(value: &Value) -> String {
    fn walk(value: &Value, out: &mut String) {
        match value {
            Value::String(s) => {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(s);
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            Value::Object(map) => map.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = String::new();
    walk(value, &mut out);
    out
}

/// A probability as JSON: the shortest form that reads back as the same `f32` (0.4345091); JSON has no
/// infinities, so null.
fn number_json(score: f32) -> String {
    if score.is_finite() {
        score.to_string()
    } else {
        "null".to_owned()
    }
}

/// The command: reads the process's arguments and standard input, writes to standard output and error, and returns
/// the exit code (0 answered, 1 a line could not be read or output failed, 2 refused arguments). Both of the
/// package's commands, `huh` and `huhlang`, are this.
pub fn main() -> ExitCode {
    let options = match parse(std::env::args().skip(1)) {
        Ok(Command::Detect(options)) => options,
        Ok(Command::Help) => {
            // Not print!, which panics when the reader closed the pipe (huh --help | head -1).
            let _ = std::io::stdout().write_all(USAGE.as_bytes());
            return ExitCode::SUCCESS;
        }
        Ok(Command::Print(text)) => {
            let _ = std::io::stdout().write_all(text.as_bytes());
            return ExitCode::SUCCESS;
        }
        Ok(Command::Languages(codes)) => {
            let _ = std::io::stdout().write_all(format!("{}\n", codes.join("\n")).as_bytes());
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("huh: {message}");
            return ExitCode::from(2);
        }
    };
    let stdin = std::io::stdin().lock();
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    let mut stderr = std::io::stderr().lock();
    let outcome = run(&options, stdin, &mut stdout, &mut stderr).and_then(|ok| stdout.flush().map(|()| ok));
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        // A closed pipe (huh ... | head) is the reader's choice, not a failure.
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(stderr, "huh: {e}");
            ExitCode::from(1)
        }
    }
}
