# huh? for Go

huh?'s language identification for Go: a small package over huh?'s C library, which it links in statically with
huh?'s model inside, so nothing is downloaded or read from disk at run time and the program needs no other file. Its
answers are byte for byte the ones the `huh` command and the other packages give.

```go
h, err := huhlang.New(huhlang.Settings{})
if err != nil {
    log.Fatal(err)
}
defer h.Close()
a, _ := h.Identify("Wie spät ist es gerade in Tokio?")
fmt.Println(a.Lang, a.Sure) // deu 0.92
```

## Install

The package is not on the Go module proxy yet. Each release carries it as `huhlang-go-VERSION.zip`: the package's
Go source (Apache-2.0), huh?'s header and its static library for macOS on Apple silicon (`darwin/arm64`) and Linux on
x86_64 and ARM (`linux/amd64`, `linux/arm64`), this page, the licence and the notices. Unzip it next to your module
and point the module path at it:

```
unzip huhlang-go-1.0.0.zip
go mod edit -require github.com/devuto/huhlang/go@v1.0.0 -replace github.com/devuto/huhlang/go=./huhlang-go-1.0.0
```
```go
import huhlang "github.com/devuto/huhlang/go"
```

It needs Go 1.26 or later and cgo: a C compiler on the machine (Xcode's command line tools on macOS, `gcc` on
Linux) and `CGO_ENABLED=1`, the default when one is found. A cross-build sets `CC` to a compiler for the target, as
for any cgo package. The library adds about 12 MB to a program.

## API

- `huhlang.New(huhlang.Settings{...})` makes a `*Huh`. The zero `Settings` is the default: `Only` and `Ignore`
  take ISO 639-3 codes (an unknown code in `Only` is an error), `MinLength` answers `und` below that many UTF-16
  units, and `NoCodeLines`, `NoCodeLanguage`, `NoCodeText` and `NoChatMarkers` turn off a layer.
- `Identify(text)`: an `Answer` with `Lang`, `Sure` and `Rivals`. `Lang` is `"und"` (`huhlang.Undetermined`,
  `Known()` false) when huh? can't tell, with its best guesses in `Rivals`. `Sure` is the chance the answer is
  right, two decimals rounded down.
- `Detect(text)`: the most likely language, with no threshold.
- `Spans(text)`: the text in parts, each a `Span` with `Start` and `End` in bytes, so `text[s.Start:s.End]` is the
  part, its `Answer`, and for code and data its `Kind` (`"code"`, `"json"`, `"log"` ...), `Code` (the programming
  language), `Comments` and `Names`.
- `Line(text)`: the answer with its spans as the command's JSON line (`huh --spans`).
- `IdentifyMany`, `DetectMany`, `SpansMany` and `JSONLines` take a `[]string`, cross into the library once and, from
  a few hundred texts on, read them on every core.
- `huhlang.Languages()`, `huhlang.Version()` and `huhlang.Attribution()` (the notice the model ships with).

A text that is not valid UTF-8 returns `huhlang.ErrInvalidUTF8`. A `*Huh` is safe for many goroutines at once.
`Close` frees it (a call after it returns `huhlang.ErrClosed`); one never closed is freed by the garbage collector.

## How fast

Microseconds per text on huh?'s test texts (chat messages, many with code, and sentences in every language), on an Apple
M-series Mac with nothing else running, 21 Dec 2026, the best of three runs:

| | identify, one call each | identify, one batch | spans, one call each | spans, one batch |
| --- | --- | --- | --- | --- |
| Rust (huhlang-json) | 11.3 µs | 2.7 µs | 25.9 µs | 6.7 µs |
| Go (cgo) | 11.7 µs | 2.9 µs | 26.9 µs | 7.0 µs |

Go costs about 0.4 µs a text more than Rust for an answer and 1 µs for the spans, for the call through cgo and copying
each answer into Go values. A batch crosses once and spreads its texts over every core, so it is about four times faster
per text than a loop.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or licences
screen or page, or a licences file), or include the files. `huhlang.Attribution()` returns ATTRIBUTION.md's text for
such a screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
