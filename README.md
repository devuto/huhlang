# huh? language detection

By devuto GmbH · [Legal notice (Impressum)](https://devuto.com/imprint/) · [Privacy notice](https://devuto.com/privacy/)

huh? is language detection for human messages that contain code and logs. It tells you what language a text is
in, and says so when it can't tell. It knows 212 languages (accuracy varies by language), leaves code, logs and
markup in a chat message out before it decides, and runs from Rust, JavaScript, Python, Java, C and C++, Go, C#, Swift
or the command line, in about 5 µs a sentence on one core of an Apple M4, in the authors' benchmark. The model
(9.7 MB) is inside every package, so nothing is downloaded and no text leaves your machine.

The source code is under the Apache License 2.0. The model has its own licence: you may use it and ship it unchanged,
also commercially; you may not change, retrain, fine-tune or convert it. The model licence is not an open-source
licence ([licences](#licence-and-data-credits), [questions and answers](https://github.com/devuto/huhlang/blob/main/docs/licence-faq.md)).

```
$ huh "Wie spät ist es gerade in Tokio?" "Dobar dan, kako ste?" "12:30"
{"lang":"deu","sure":0.92}
{"lang":"und","sure":0.28,"rivals":["bos","hrv","srp"]}
{"lang":"und","sure":0.00}
```

German, 92% sure. The second is word for word the same in Bosnian, Croatian and Serbian, so huh? says it can't tell
and names all three. The third has no words.

## Install and use

| | Get it from | macOS, Apple silicon | Linux x86_64 and ARM | Windows, Intel Macs |
| --- | --- | --- | --- | --- |
| Rust library | crates.io: `huhlang` | yes | yes | builds from source, not tested |
| `huh` command | a [release](https://github.com/devuto/huhlang/releases), or crates.io: `huhlang-cli` | yes | yes | `cargo install`, not tested |
| JavaScript, TypeScript | npm: `huhlang` | yes | yes | WebAssembly, should run, not tested |
| Python | PyPI: `huhlang` | yes | yes | later |
| Java | Maven Central: `com.devuto.huhlang:huhlang` | yes | yes | later |
| C#, .NET | a [release](https://github.com/devuto/huhlang/releases) | yes | yes | later |
| C, C++ | a [release](https://github.com/devuto/huhlang/releases) | yes | yes | later |
| Go | a [release](https://github.com/devuto/huhlang/releases) | yes | yes | later |
| Swift | a [release](https://github.com/devuto/huhlang/releases) | macOS 13 and iOS 16 or later | no | Intel Macs: built, not tested |

Linux means glibc 2.17 or later (any distribution of the last ten years but Alpine, which uses musl). Every package
carries the licences and the notices. What changed in each version: [docs/changes.md](https://github.com/devuto/huhlang/blob/main/docs/changes.md).

**Rust** (1.88 or later; `rustc --version` shows yours, and `rustup update stable` updates it)

```
cargo add huhlang
```
```rust
let model = huhlang::Model::new();
let answer = model.identify("Wie spät ist es gerade in Tokio?"); // lang "deu", sure 0.92
```

`cargo doc --open -p huhlang` documents the library. The model file is in this repository, in `crates/huhlang/data/`, under
its own licence, so a build downloads nothing but the crates in `Cargo.lock`.

**Command** (macOS on Apple silicon, Linux on x86_64 and ARM; elsewhere, `cargo install huhlang-cli`)

```
$ tar -xzf huh-1.0.0-macos-arm64.tar.gz      # or huh-1.0.0-linux-x86_64 / huh-1.0.0-linux-arm64
$ huh-1.0.0-macos-arm64/huh "Wie spät ist es gerade in Tokio?"
{"lang":"deu","sure":0.92}
```

Copy `huh` to a folder on your `PATH`, such as `/usr/local/bin`. On macOS, a file downloaded with a browser is
quarantined: `xattr -d com.apple.quarantine huh` once lets it run. [docs/command.md](https://github.com/devuto/huhlang/blob/main/docs/command.md)

**JavaScript and TypeScript** (Node 20 and later, and browsers)

```
npm install huhlang
```
```js
import { Huh } from "huhlang";
new Huh().identify("Wie spät ist es gerade in Tokio?"); // { lang: "deu", sure: 0.92 }
```

[docs/javascript.md](https://github.com/devuto/huhlang/blob/main/docs/javascript.md)

**Python** (3.9 and later; macOS on Apple silicon and Linux on x86_64 and ARM; Windows comes later)

```
pip install huhlang
```
```python
import huhlang
huhlang.Huh().identify("Wie spät ist es gerade in Tokio?")  # {'lang': 'deu', 'sure': 0.92}
```

[docs/python.md](https://github.com/devuto/huhlang/blob/main/docs/python.md)

**Java** (8 and later; macOS on Apple silicon, Linux on x86_64 and ARM): one JAR with no dependencies, also attached
to each release.

```kotlin
implementation("com.devuto.huhlang:huhlang:1.0.0")
```
```java
try (Huh huh = new Huh()) {
    huh.identify("Wie spät ist es gerade in Tokio?");   // deu 0.92
}
```

[docs/java.md](https://github.com/devuto/huhlang/blob/main/docs/java.md)

**C# and .NET** (.NET 10, and `netstandard2.0`; macOS on Apple silicon, Linux on x86_64 and ARM): a NuGet package
attached to each release, not on nuget.org. In your project's folder, put `Devuto.Huhlang.1.0.0.nupkg` in a folder
`packages` and the `nuget.config` from [docs/dotnet.md](https://github.com/devuto/huhlang/blob/main/docs/dotnet.md#install), then:

```
dotnet add package Devuto.Huhlang --version 1.0.0
```
```csharp
using var huh = new Huh();
huh.Identify("Wie spät ist es gerade in Tokio?");   // deu 0.92
```

[docs/dotnet.md](https://github.com/devuto/huhlang/blob/main/docs/dotnet.md)

**C and C++** (macOS on Apple silicon, Linux on x86_64 and ARM): a header and a static or shared library, attached
to each release.

```
tar -xzf huhlang-c-1.0.0-linux-x86_64.tar.gz      # or -macos-arm64 / -linux-arm64
```
```c
huh *h;
huh_new(NULL, &h, NULL);
huh_answer a;
huh_identify(h, text, strlen(text), &a);              // a.lang "deu", a.sure 0.92
huh_free(h);
```

[docs/c.md](https://github.com/devuto/huhlang/blob/main/docs/c.md)

**Go** (1.26 and later, with cgo; macOS on Apple silicon, Linux on x86_64 and ARM), attached to each release

```
unzip huhlang-go-1.0.0.zip
go mod edit -require github.com/devuto/huhlang/go@v1.0.0 -replace github.com/devuto/huhlang/go=./huhlang-go-1.0.0
```
```go
h, _ := huhlang.New(huhlang.Settings{})
a, _ := h.Identify("Wie spät ist es gerade in Tokio?")  // a.Lang "deu", a.Sure 0.92
```

[docs/go.md](https://github.com/devuto/huhlang/blob/main/docs/go.md)

**Swift** (macOS 13 and iOS 16 and later): a Swift package with a binary XCFramework, attached to each release.

```swift
.package(path: "../huhlang-swift-1.0.0")            // the unzipped huhlang-swift-1.0.0.zip
```
```swift
let huh = try Huh()
huh.identify("Wie spät ist es gerade in Tokio?")    // lang "deu", sure 0.92
```

[docs/swift.md](https://github.com/devuto/huhlang/blob/main/docs/swift.md)

Every package is the same core with the same model, and gives byte for byte the same answers: a check runs about
8,600 test texts through each of them under every option and fails on one differing byte.

## The answer

- `lang` is an ISO 639-3 code (`deu`, `eng`, `hrv` ...). `und` means huh? can't tell.
- `sure` is the chance the answer is right. Answers given at 0.9 were right about 9 times in 10 on huh?'s tuning
  sets, and over its three test sets together the stated chance was on average within 0.9 points of the real share
  right. It is rounded down, so it never reads 1.00.
- huh? names a language only when it is more likely right than wrong (0.5 or more) and the text has at least 3
  letters, or one Chinese, Japanese or Korean character. Otherwise it answers `und` with its best guesses in
  `rivals`. A named answer lists in `rivals` the languages that came close.

huh? names the language of a text. It says nothing about the person who wrote it, and its answers are machine output
that can be wrong, more often on short text and between close relatives ("Where huh? loses" below). Don't use it on
its own to decide about people. huh? is not made for the high-risk uses of the EU AI Act (its Article 6 and Annex
III), such as examining applications for asylum, visas or residence: such uses are outside its intended purpose.

## How it compares

Measured by devuto GmbH in December 2026, each tool out of the box: lid.176 (Meta's fastText), GlotLID v4 and GlotLID
v4 small (Hugging Face `cis-lmu/glotlid` as of 16 Dec 2026, revision `4f3ae704`, which GlotLID has since replaced;
devuto GmbH gives the files' SHA-256 on request), lingua 1.8.0 (high accuracy), CLD2 (Google's code as the `cld2-sys`
crate 1.0.2 ships it), CLD3 (Google's code at commit `b48dc465`) and whatlang 0.18.0. Scored are the 30 languages with
the most pages in Common Crawl's crawl CC-MAIN-2026-47: English, Russian, German, Japanese, French, Spanish, Chinese,
Italian, Portuguese, Polish, Dutch, Czech, Turkish, Indonesian, Vietnamese, Korean, Swedish, Arabic, Ukrainian,
Romanian, Persian, Hungarian, Danish, Greek, Slovak, Finnish, Thai, Norwegian, Hebrew and Bulgarian. The three test
sets are public: [UDHR-LID](https://huggingface.co/datasets/cis-lmu/udhr-lid) (the Universal Declaration of Human
Rights, sentence by sentence), [SmolSent](https://huggingface.co/datasets/google/smol) (short translated sentences)
and [NTREX-128](https://github.com/MicrosoftTranslator/NTREX) (translated news). As far as their dates and published
sources show, none of the tools trained on SmolSent or NTREX-128. Two learned in part from the Universal Declaration
itself: whatlang's language profiles are built from its translations (through franc), and GlotLID v4 used its lines in
rare scripts. Test sentences found in huh?'s training text, or in OpenLID's public training data (from which huh? took
four of its sources), were removed for every tool. Two tools are level when the 95% interval of their difference
includes zero. The protocol was fixed before the first results; the current model was built after them, because they
showed huh? losing on short text, and was tuned on practice text only. The measuring code is not published; devuto
GmbH gives the protocol, the dataset revisions and the test sentences kept on request
([contact](https://devuto.com/imprint/)). The other tools are named only to compare them; their makers do not endorse
huh?.

| % right | UDHR | SmolSent | NTREX |
| --- | --- | --- | --- |
| **Whole sentences** | | | |
| huh? | 97.7 | 98.6 | 98.9 |
| GlotLID v4 | 99.6 | 99.9 | 99.7 |
| GlotLID v4 small | 99.0 | 99.6 | 99.2 |
| lid.176 | 99.3 | 99.3 | 98.8 |
| whatlang | 99.6 | 96.8 | 96.6 |
| lingua (high accuracy) | 97.2 | 95.3 | 98.6 |
| CLD2 | 98.3 | 93.9 | 96.7 |
| CLD3 | 98.3 | 93.3 | 97.0 |
| **20 characters of a sentence** | | | |
| huh? | 88.1 | 80.4 | 85.6 |
| huh?, first guess (`detect`) | 91.6 | 89.0 | 90.9 |
| GlotLID v4 | 96.0 | 95.0 | 94.3 |
| GlotLID v4 small | 90.2 | 89.4 | 88.5 |
| lid.176 | 90.5 | 86.9 | 87.0 |
| whatlang | 91.2 | 70.6 | 75.6 |
| lingua (high accuracy) | 90.3 | 82.9 | 88.1 |
| CLD2 | 73.6 | 65.8 | 69.1 |
| CLD3 | 81.9 | 66.1 | 74.0 |

| One sentence, one core of an Apple M4, 16 Dec 2026 | µs a text | Model file |
| --- | --- | --- |
| huh? | 4.85 | 9.7 MB |
| lid.176, Meta's fastText | 5.46 | 131 MB (0.9 MB compressed) |
| GlotLID v4 small | 7.67 | 131 MB |
| GlotLID v4 | 79.10 | 781 MB |

Earlier runs of the same comparison, which timed every tool 10 to 20% faster, also timed the tools this one left
out: CLD2 (1.85 µs) and lid.176 through the Rust fasttext crate (3.49 µs) are faster than huh?, and lingua (417 µs)
is far slower. A chat message takes longer, about 25 µs, because huh? finds its code and markdown first ("Chat, code
and logs" below).

Where huh? loses:

- **GlotLID v4 is more accurate on every set**, by 0.8 to 1.9 points on whole sentences and 8 to 15 points on 20
  characters, and its model has 2,580 language labels to huh?'s 212. It is about 80 times huh?'s
  size and 16 times slower. GlotLID v4 small is also more accurate on every set, at 1.6 times huh?'s time and 13
  times its size.
- **lid.176 is ahead on whole sentences of UDHR and SmolSent** (99.3 against 97.7 and 98.6). On NTREX news the two
  are level (98.9 against 98.8).
- **whatlang is ahead on UDHR**, whole sentences and 20 characters (its language profiles are built from the
  Declaration's translations).
- **On chat messages lid.176 is ahead:** 99.0% against 97.7% on huh?'s own chat test set (people's messages from
  OpenAssistant's oasst2 conversations that huh? did not train on).
- **On short text huh?'s own answer is behind lid.176 and lingua**, mostly because it says it can't tell for 6 to
  14% of 20-character pieces. Giving its first guess, it is ahead of both on two of the three sets. Single words
  are its weakest kind.
- **Across all 212 languages** it is right on 91.7% of short everyday sentences (Tatoeba sentences held out of
  training), 81.2% of [FLORES-200](https://github.com/facebookresearch/flores) sentences and 98.4% of chat
  messages. Languages with little training text read worse, and this model reads Tatoeba worse than the one before
  it (93.0%).
- **Faster tools exist:** CLD2, whichlang 0.1.1 (16 languages) and lid.176 in its Rust port.
- **Close relatives** (Bosnian, Croatian and Serbian; Malay and Indonesian; Norwegian Bokmål and Nynorsk) are where
  it is most often wrong.

## Chat, code and logs

A chat message is rarely clean prose. huh? leaves code out before it decides, and `--spans` shows each part of a
text: its language, or what kind of code or data it is.

```
$ printf 'Kannst du das bitte prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```\n' | huh --whole --spans
{"lang":"deu","sure":0.94,"spans":[{"start":0,"end":28,"lang":"deu","sure":0.94},{"start":29,"end":156,"lang":"und","sure":0.00,"kind":"code","code":"python","comments":{"lang":"fra","sure":0.93}}]}
```

A German question; the code is Python and its comment is French. (On this message lid.176 answers French and
GlotLID v4 English; over huh?'s whole chat test set lid.176 is ahead, see "Where huh? loses".)

Each layer is on by default and costs nothing when turned off, because it is not run. Costs are per message on one
thread, on chat messages people wrote:

| Layer | What it does | Turn off | Cost |
| --- | --- | --- | --- |
| Code lines | finds code pasted without a fence, logs, stack traces, JSON, YAML, paths, command lines and code-shaped words in a sentence | `--no-code-lines`, `code_lines` | about 5 µs; saves time on messages with code |
| Code language | names a code part's programming language from its fence tag, its shebang, or from 6 lines | `--no-code-language`, `code_language` | about 1 µs |
| Code text | names the language of a code part's comments and strings, from about 40 characters | `--no-code-text`, `code_text` | about 10 µs on a message with code, nothing without |
| Chat markers | a message of only laughter or chat short forms (`kkkk`, `jajaja`, `mdr`, `www`, `555`) leans to their language at 0.30, never an answer | `--no-chat-markers`, `chat_markers` | nothing measurable |

JavaScript spells the switches `codeLines`, `codeLanguage`, `codeText`, `chatMarkers`; Python takes the command's
names with underscores as keyword arguments; Java has them on `Huh.builder()`.

## Other switches

- `only` (`--only eng,deu,hrv`): consider only the languages you expect. Fewer mistakes between close relatives.
- `ignore` (`--ignore srp`): never answer these languages.
- `min_length` (`--min-length N`): answer `und` for shorter texts.
- `--field PATH`: read JSON lines, such as chat logs, and add `"huh":{...}` to each record.
- `--top N`: the N most probable languages with the model's own probabilities (these are not the chance of being
  right).
- `--scripts`: letters per writing system, exact on any length of text.
- Batch calls (`identifyMany` in JavaScript and Java, `identify_many` in Python, and the command's standard input)
  cross into the core once and, outside JavaScript, use every core.

`huh --help` and the pages in [docs](https://github.com/devuto/huhlang/tree/main/docs) list everything.

## Ideas, feedback and bugs

Ideas, feedback and bug reports are welcome: open an [issue](https://github.com/devuto/huhlang/issues/new/choose) with one of the forms. Code
contributions are not accepted, and pull requests are turned off: the source is here to read, build and use under
its licence, not to send changes to. A security problem goes through [SECURITY.md](https://github.com/devuto/huhlang/blob/main/SECURITY.md), not an issue.

Issues and comments are public. Each form asks you to give what you wrote yourself to everyone under [CC0
1.0](https://creativecommons.org/publicdomain/zero/1.0/), so that devuto GmbH and anyone else may use it for any
purpose, also commercially and in huh?'s code, tests, documentation and training text, without paying or naming you.
devuto GmbH uses text that someone else wrote, and text from comments, only to look into the report, unless its author
has agreed to the same terms. Leave out personal data, yours or anyone else's. devuto GmbH reads what comes in but
does not promise to answer, use or credit it, pays nothing for it, keeps nothing you send confidential, and may
already be working on something like it. To have something you posted removed from the issue, ask there; this does not
undo the CC0 grant. How devuto GmbH handles personal data: [privacy notice](https://devuto.com/privacy/).

## Licence and data credits

Copyright 2026 devuto GmbH. huh? comes under two licences of its own:

- **The source code** (the Rust crates in `crates/`, except the model file, its ATTRIBUTION.md and franc's
  writing-system table in `crates/huhlang/data/`) is under the [Apache License 2.0](https://github.com/devuto/huhlang/blob/main/LICENSE-APACHE).
- **The language model** (`crates/huhlang/data/huhlang.ftz`, and the same data compiled into every build) is under the
  [huh? Model Licence 1.0](https://github.com/devuto/huhlang/blob/main/LICENSE-MODEL), not under the Apache License. You may use it with any software and ship it
  unchanged, also inside paid products, with the licences and the notices. You may not change, retrain or convert it,
  train another language identifier on its answers, or charge for the model itself or for a package, app or online
  service whose main use is identifying languages with it.

The writing-system table (`crates/huhlang/data/scripts.json`) comes from franc and is under the MIT License (NOTICE).
Every built package contains all three, each under its own licence: its metadata says
`Apache-2.0 AND MIT AND LicenseRef-devuto-model-1.0`. Using, copying or distributing the model means you accept its
licence; if you do not accept it, do not use the model. [docs/licence-faq.md](https://github.com/devuto/huhlang/blob/main/docs/licence-faq.md) answers the common
questions (a web service, a web page, a container, training data, a paid product) in a table.

**Shipping huh? in your product.** Keep LICENSE-APACHE, LICENSE-MODEL, NOTICE, THIRD-PARTY-LICENSES and ATTRIBUTION.md
with every copy you give others: in an app or a web page (a web page that loads huh? gives each visitor a copy), put
their text where your product lists its licence notices, such as an "Acknowledgements" screen or page or a licences
file; in a container or an installer, include the files. Running huh? only on servers that you alone control, and
giving nobody a copy, needs no notice.

The model learned only from text whose licence explicitly allows commercial use. It holds no passage of that text
longer than a word, only numbers and a list of words, but the sources ask for credit, so [NOTICE](https://github.com/devuto/huhlang/blob/main/NOTICE) and
[ATTRIBUTION.md](https://github.com/devuto/huhlang/blob/main/ATTRIBUTION.md) ship with the source and every package, and `huh --attribution` prints the model's
part:

Tatoeba (CC BY 2.0 FR) · Common Voice sentences (CC0 1.0) · OpenAssistant oasst2 (Apache-2.0) · Global Voices
(CC BY 3.0) · DGT-TM 2021 (© European Union, Commission Decision 2011/833/EU) · Wikinews in Bosnian and Serbian
(CC BY 2.5 and CC BY 4.0) · Asian Language Treebank, NICT (CC BY 4.0) · ParlaMint 4.1 (CC BY 4.0) · PMIndia
(CC BY 4.0) · MIZAN (CC BY 4.0) · HKCanCor (CC BY 4.0) · Wikidata labels and descriptions (CC0 1.0). NOTICE also
credits the writing-system table from franc (MIT).

No text from general web crawls (such as Common Crawl) went into the model, and each source above is published under
a licence that allows commercial use. The code compiled into the packages (the Rust crates, the Rust standard library
and the runtime the Linux builds are linked with) is listed with its licences in
[THIRD-PARTY-LICENSES](https://github.com/devuto/huhlang/blob/main/THIRD-PARTY-LICENSES).

## Why “huh?”

A 2013 study compared recordings of everyday conversation in ten languages on five continents and found a word like
“huh?” in all of them, used the same way: when you didn't catch what someone said (Dingemanse, Torreira and Enfield,
[“Is ‘Huh?’ a Universal Word?”](https://doi.org/10.1371/journal.pone.0078273), PLOS ONE, 2013). Its authors won the
2015 Ig Nobel Prize in Literature for it. A language detector that says “huh?” when it can't tell seemed to deserve
the name.

## Legal notice

huh? is published by devuto GmbH, Berlin: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
