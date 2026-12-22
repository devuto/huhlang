//! The command's behaviour, through its library entry points.

fn run(args: &[&str], input: &str) -> (String, String, bool) {
    let huhlang_cli::Command::Detect(options) =
        huhlang_cli::parse(args.iter().map(|a| (*a).to_owned())).expect("arguments parse")
    else {
        panic!("not a detect command: {args:?}");
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = huhlang_cli::run(&options, input.as_bytes(), &mut out, &mut err).expect("run");
    (String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap(), ok)
}

#[test]
fn each_input_line_gets_one_output_line_in_order() {
    let input = "Das ist ein ganz normaler deutscher Satz.\n\nЭто предложение написано на русском языке.\n";
    let (out, _, ok) = run(&["--plain"], input);
    assert!(ok);
    assert_eq!(out, "deu\nund\nrus\n");
}

#[test]
fn many_lines_keep_their_order_across_threads() {
    let lines: Vec<&str> = (0..40_000)
        .map(|i| {
            if i % 3 == 0 {
                "Das ist ein ganz normaler deutscher Satz."
            } else {
                "This is an ordinary English sentence."
            }
        })
        .collect();
    let (out, _, _) = run(&["--plain"], &lines.join("\n"));
    let got: Vec<&str> = out.lines().collect();
    assert_eq!(got.len(), lines.len());
    assert!(got.iter().enumerate().all(|(i, code)| (*code == "deu") == (i % 3 == 0)));
}

#[test]
fn texts_on_the_command_line_and_json_extras() {
    let (out, _, _) = run(&["--top", "2", "--scripts", "Hello there, мир and friends"], "");
    assert!(out.starts_with("{\"lang\":\""), "{out}");
    assert!(out.contains("\"top\":[[\""), "{out}");
    assert!(out.contains("\"scripts\":{\"Latin\":20,\"Cyrillic\":3}"), "{out}");
}

#[test]
fn field_reads_a_path_and_prints_the_record_back_with_the_result() {
    let input = concat!(
        r#"{"id":7,"message":{"content":"Das ist ein ganz normaler deutscher Satz."}}"#,
        "\n",
        r#"{"id":8,"message":{"content":[{"type":"text","text":"Das ist ein ganz normaler deutscher Satz."}]}}"#,
        "\n",
        "not json\n",
        "{}\n",
    );
    let (out, err, ok) = run(&["--field", "message.content"], input);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        r#"{"id":7,"message":{"content":"Das ist ein ganz normaler deutscher Satz."},"huh":{"lang":"deu","sure":0.98}}"#
    );
    // A value that is not a string contributes its string values, keys skipped: "text" alone is no language.
    assert!(
        lines[1].ends_with(r#","huh":{"lang":"deu","sure":0.97}}"#),
        "{}",
        lines[1]
    );
    assert_eq!(lines[2], "not json");
    assert_eq!(lines[3], r#"{"huh":{"lang":"und","sure":0.00}}"#);
    assert!(!ok);
    assert!(err.starts_with("huh: line 3: not JSON"), "{err}");
}

#[test]
fn unreadable_lines_are_printed_back_and_reported_without_losing_others() {
    let input: &[u8] =
        b"Das ist ein ganz normaler deutscher Satz.\n\xFF\xFE broken\nDas ist ein ganz normaler deutscher Satz.";
    let Ok(huhlang_cli::Command::Detect(options)) = huhlang_cli::parse(["--plain".to_owned()]) else {
        panic!("--plain parses");
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let ok = huhlang_cli::run(&options, input, &mut out, &mut err).unwrap();
    assert!(!ok);
    assert_eq!(out, b"deu\n\xFF\xFE broken\ndeu\n");
    assert_eq!(String::from_utf8(err).unwrap(), "huh: line 2: not UTF-8\n");
}

#[test]
fn field_keeps_the_record_bytes_and_refuses_a_second_huh_key() {
    let input = "{\"t\":\"Das ist ein ganz normaler deutscher Satz.\"}  \r\n{\"huh\":1,\"t\":\"x\"}\n";
    let (out, err, ok) = run(&["--field", "t"], input);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        r#"{"t":"Das ist ein ganz normaler deutscher Satz.","huh":{"lang":"deu","sure":0.98}}  "#
    );
    assert_eq!(lines[1], r#"{"huh":1,"t":"x"}"#);
    assert!(!ok);
    assert!(err.contains("line 2: the record already has a \"huh\" key"), "{err}");
}

#[test]
fn whole_input_ignores_the_final_newline() {
    // "Hallo Welt" is 10 units; with echo's newline it must not count as 11.
    let args = ["--whole", "--min-length", "11", "--plain"].map(str::to_owned);
    let Ok(huhlang_cli::Command::Detect(options)) = huhlang_cli::parse(args) else {
        panic!("the arguments parse");
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    huhlang_cli::run(&options, &b"Hallo Welt\n"[..], &mut out, &mut err).unwrap();
    assert_eq!(out, b"und\n");
}

#[test]
fn bad_arguments_are_refused() {
    use huhlang_cli::ArgsError;
    assert_eq!(refused(&["-x"]), ArgsError::UnknownOption("-x".to_owned()));
    assert!(matches!(
        huhlang_cli::parse(["--".to_owned(), "-x".to_owned()]),
        Ok(huhlang_cli::Command::Detect(_))
    ));
    assert_eq!(refused(&["--bogus"]), ArgsError::UnknownOption("--bogus".to_owned()));
    assert_eq!(refused(&["--top"]), ArgsError::MissingValue("--top"));
    assert_eq!(
        refused(&["--top", "many"]),
        ArgsError::NotANumber {
            option: "--top",
            value: "many".to_owned()
        }
    );
    assert_eq!(refused(&["--field", "a", "text"]), ArgsError::FieldWithText);
    assert!(matches!(
        huhlang_cli::parse(["--help".to_owned()]),
        Ok(huhlang_cli::Command::Help)
    ));
}

fn refused(args: &[&str]) -> huhlang_cli::ArgsError {
    huhlang_cli::parse(args.iter().map(|a| (*a).to_owned())).expect_err("refused")
}

fn parse_error(args: &[&str]) -> String {
    refused(args).to_string()
}

#[test]
fn short_text_gets_the_model_answer() {
    // A short sentence of rare words, which letter-statistics methods read as Scots.
    assert_eq!(
        run(&["--plain", "The quick brown fox jumps over the lazy dog"], "").0,
        "eng\n"
    );
    let (out, _, _) = run(&["--top", "2", "ok thanks, see you tomorrow!"], "");
    assert!(out.starts_with("{\"lang\":\"eng\",\"sure\":0.9"), "{out}");
    assert!(out.contains(",\"top\":[[\"eng\",0."), "{out}");
}

#[test]
fn only_limits_the_model_and_refuses_codes_it_does_not_know() {
    let ukrainian = "Дякую, все працює добре.";
    assert_eq!(run(&["--plain", ukrainian], "").0, "ukr\n");
    assert_eq!(run(&["--plain", "--only", "eng,rus", ukrainian], "").0, "rus\n");
    let (out, _, _) = run(&["--top", "5", "--only", "eng,rus", ukrainian], "");
    assert!(out.starts_with("{\"lang\":\"rus\",\"sure\":0.9"), "{out}");
    assert!(out.contains(",\"top\":[[\"rus\","), "{out}");
    assert!(out.contains("],[\"eng\","), "{out}");
    assert_eq!(out.matches('[').count(), 3, "two languages allowed: {out}");
    assert_eq!(
        parse_error(&["--only", "eng,sco"]),
        "--only: huh?'s model does not know sco (huh --languages lists them)"
    );
    // --ignore takes any code: one the model does not know is never answered anyway. The model gives every
    // language but Ukrainian next to nothing, so with Ukrainian ignored there is no answer, not a stray Persian.
    let (out, _, ok) = run(&["--plain", "--ignore", "ukr,sco", ukrainian], "");
    assert!(ok);
    assert_eq!(out, "und\n");
    // With Bosnian ignored, the next guesses are Slovenian, Serbian and Croatian, none of them more likely right
    // than wrong on this one short sentence, so the answer is und with all three as guesses.
    let (out, _, _) = run(&["--ignore", "bos", "Hvala, vidimo se sutra."], "");
    assert!(out.starts_with("{\"lang\":\"und\","), "{out}");
    assert!(out.contains("\"rivals\":[\"slv\",\"srp\",\"hrv\"]"), "{out}");
    let (out, _, _) = run(&["--ignore", "bos", "--top", "2", "Hvala, vidimo se sutra."], "");
    assert!(out.contains("\"top\":[[\"slv\","), "{out}");
}

#[test]
fn text_with_no_letter_is_und_also_with_top() {
    assert_eq!(run(&["--plain", "12:30 👍"], "").0, "und\n");
    assert_eq!(run(&["--plain", "--top", "3", "12:30 👍"], "").0, "und\n");
    assert_eq!(
        run(&["--top", "3", "2026"], "").0,
        "{\"lang\":\"und\",\"sure\":0.00,\"top\":[]}\n"
    );
}

#[test]
fn attribution_prints_the_notice_the_model_ships_with() {
    let Ok(huhlang_cli::Command::Print(text)) = huhlang_cli::parse(["--attribution".to_owned()]) else {
        panic!("--attribution parses");
    };
    assert!(text.contains("Tatoeba") && text.contains("CC BY 2.0 FR"), "{text}");
}

#[test]
fn version_prints_the_name_and_the_version() {
    for option in ["--version", "-V"] {
        let Ok(huhlang_cli::Command::Print(text)) = huhlang_cli::parse([option.to_owned()]) else {
            panic!("{option} parses");
        };
        assert_eq!(text, format!("huh {}\n", env!("CARGO_PKG_VERSION")));
    }
    assert!(huhlang_cli::USAGE.contains("--version"));
}

#[test]
fn languages_lists_what_the_model_can_answer() {
    let Ok(huhlang_cli::Command::Languages(model)) = huhlang_cli::parse(["--languages".to_owned()]) else {
        panic!("--languages parses");
    };
    assert_eq!(model.len(), 212);
    assert!(model.contains(&"eng") && !model.contains(&"sco"));
}

#[test]
fn every_answer_says_how_sure_it_is_and_unsure_ones_are_und_with_their_guesses() {
    let (out, _, _) = run(&["Merci beaucoup pour votre aide, c'est très gentil."], "");
    assert_eq!(out, "{\"lang\":\"fra\",\"sure\":0.99}\n");
    // Close relatives the model cannot tell apart on one short sentence: no answer, the guesses named.
    let (out, _, _) = run(&["Hvala, vidimo se sutra."], "");
    assert!(out.starts_with("{\"lang\":\"und\",\"sure\":0.3"), "{out}");
    assert!(out.ends_with(",\"rivals\":[\"bos\",\"slv\",\"srp\"]}\n"), "{out}");
    // Too little text.
    assert!(run(&["ok"], "").0.starts_with("{\"lang\":\"und\""));
    assert_eq!(run(&["--plain", "ok"], "").0, "und\n");
}

#[test]
fn spans_give_byte_ranges_with_a_language_and_a_score_each() {
    let text = "Ich habe das Paket gestern abgeschickt. It should arrive by Friday at the latest.";
    let (out, _, _) = run(&["--spans", text], "");
    assert!(
        out.contains(",\"spans\":[{\"start\":0,\"end\":39,\"lang\":\"deu\",\"sure\":0.9"),
        "{out}"
    );
    assert!(
        out.contains("{\"start\":40,\"end\":81,\"lang\":\"eng\",\"sure\":0.9"),
        "{out}"
    );
    assert_eq!(run(&["--plain", "--spans", text], "").0, "0-39:deu 40-81:eng\n");
    // One language with a foreign word in it is one span.
    assert_eq!(
        run(
            &[
                "--plain",
                "--spans",
                "We had a lovely time, merci, and we will come back next summer."
            ],
            ""
        )
        .0,
        "0-63:eng\n"
    );
    assert_eq!(run(&["--plain", "--spans", "12:30"], "").0, "0-5:und\n");
    assert_eq!(run(&["--plain", "--spans", ""], "").0, "\n");
}

#[test]
fn code_and_data_are_spans_of_their_own_and_the_line_rule_can_be_off() {
    let text = "Warum stürzt das ab?\n\ndef f(x):\n    return x / 0\n\nIch verstehe es nicht.";
    assert_eq!(
        run(&["--plain", "--spans", "--whole"], text).0,
        "0-21:deu 23-49:code 51-73:deu\n"
    );
    let (out, _, _) = run(&["--spans", "--whole"], text);
    assert!(
        out.contains("{\"start\":23,\"end\":49,\"lang\":\"und\",\"sure\":0.00,\"kind\":\"code\"}"),
        "{out}"
    );
    let log = "Was heißt das?\n2026-12-04 13:02:11 ERROR payment provider timed out";
    assert_eq!(run(&["--plain", "--spans", "--whole"], log).0, "0-15:deu 16-68:log\n");
    // A message that is only code has no prose: "und", with the code reported in its spans.
    assert_eq!(run(&["--plain", "--whole"], "def f(x):\n    return x + 1").0, "und\n");
    // Without the line rule the pasted code is read as prose.
    assert!(
        !run(&["--plain", "--spans", "--whole", "--no-code-lines"], text)
            .0
            .contains("code")
    );
}

#[test]
fn code_parts_name_their_programming_language_from_a_tag_or_six_lines() {
    let text = "Hier:\n```py\nx = 1\n```\nUnd das hier:\ndef f(x):\n    if x is None:\n        return 0\n    total = 0\n    for i in range(x):\n        total += i\n    return total\nFertig.";
    let (plain, _, _) = run(&["--plain", "--spans", "--whole"], text);
    assert_eq!(plain.matches(":python").count(), 2, "{plain}");
    let (out, _, _) = run(&["--spans", "--whole"], text);
    assert!(out.contains("\"kind\":\"code\",\"code\":\"python\""), "{out}");
    // Two lines are code with no language named.
    let (short, _, _) = run(&["--plain", "--spans", "--whole"], "Warum?\nx = f(1);\ny = g(x);");
    assert!(short.ends_with(":code\n"), "{short}");
    let (off, _, _) = run(&["--plain", "--spans", "--whole", "--no-code-language"], text);
    assert!(!off.contains("python") && off.contains(":code"), "{off}");
}

#[test]
fn code_parts_give_the_language_of_their_comments() {
    let text = "Kannst du das prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```";
    let (out, _, _) = run(&["--spans", "--whole"], text);
    assert!(
        out.contains("\"code\":\"python\",\"comments\":{\"lang\":\"fra\""),
        "{out}"
    );
    let (off, _, _) = run(&["--spans", "--whole", "--no-code-text"], text);
    assert!(!off.contains("comments"), "{off}");
}

#[test]
fn chat_markers_lean_and_turn_off() {
    let (out, _, _) = run(&["kkkkkk"], "");
    assert_eq!(out, "{\"lang\":\"und\",\"sure\":0.30,\"rivals\":[\"por\"]}\n");
    let (off, _, _) = run(&["--no-chat-markers", "kkkkkk"], "");
    assert!(!off.contains("por"), "{off}");
}
