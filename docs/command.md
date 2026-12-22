# The huh command

`huh` names the language of each text it is given: the arguments, or each line of standard input. It prints one
JSON line per text.

```
$ huh "Wie spät ist es gerade in Tokio?"
{"lang":"deu","sure":0.92}
$ printf 'Bonjour à tous\nGood morning, see you all at the meeting\n' | huh --plain
fra
eng
```

## Install

Each release carries one archive per platform: `huh-VERSION-macos-arm64.tar.gz` (macOS 11 or later on Apple
silicon), `huh-VERSION-linux-x86_64.tar.gz` and `huh-VERSION-linux-arm64.tar.gz` (Linux with glibc 2.17 or later; not
Alpine, which uses musl). Each holds the `huh` program, this page, the licence and the notices.

```
tar -xzf huh-1.0.0-linux-x86_64.tar.gz
sudo cp huh-1.0.0-linux-x86_64/huh /usr/local/bin/
```

On macOS a file downloaded with a browser is quarantined; `xattr -d com.apple.quarantine huh` lets it run. The
release's `SHA256SUMS` lists each file's SHA-256 (`shasum -a 256 -c SHA256SUMS --ignore-missing`).

## What it prints

- `lang`: an ISO 639-3 code, or `und` when huh? can't tell.
- `sure`: the chance the answer is right, two decimals rounded down.
- `rivals`: the languages that came close, or, with `und`, its best guesses.

## Options

| Option | What it does |
| --- | --- |
| `--only eng,deu,hrv` | consider only these languages |
| `--ignore srp` | never answer these languages |
| `--min-length N` | answer `und` below N UTF-16 units |
| `--top N` | add the N most probable languages with the model's own probabilities |
| `--spans` | add the text in parts: each part's language, or the kind of code or data it is |
| `--no-code-lines`, `--no-code-language`, `--no-code-text`, `--no-chat-markers` | turn a layer off (the huh? README, "Chat, code and logs") |
| `--scripts` | add the letters per writing system |
| `--field PATH` | read JSON lines and add `"huh":{...}` to each record; the text is at PATH, such as `message.content.0` |
| `--whole` | read standard input as one text, not line by line |
| `--plain` | print only the language code |
| `--languages` | print the languages huh? can answer |
| `--attribution` | print the notice the model ships with |
| `--version` | print the version, such as `huh 1.0.0` |

`huh --help` explains each in full. The command exits 0 when every line was read, 1 when a line could not be read
(reported on standard error) and 2 on bad arguments.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this program, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this program means you accept the model's licence; if you do not accept it, do not use this program.

When you give this program to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or
licences screen or page, or a licences file), or include the files. `huh --attribution` prints ATTRIBUTION.md. Running
huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
