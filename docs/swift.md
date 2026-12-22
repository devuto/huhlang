# huh? for Swift

huh?'s language identification for Swift on macOS and iOS: a Swift package with a small Swift API over huh?'s C
library, which comes as a binary XCFramework with huh?'s model inside, so nothing is downloaded or read from disk at
run time. Its answers are byte for byte the ones the `huh` command and the other packages give. It is written for
Swift 6's strict concurrency: a `Huh` is `Sendable`.

```swift
import Huhlang

let huh = try Huh()
let answer = huh.identify("Wie spät ist es gerade in Tokio?")
print(answer.lang, answer.sure)  // deu 0.92
```

## Install

The package is not in a package registry yet. Each release carries it as `huhlang-swift-VERSION.zip`: `Package.swift`,
the Swift source (Apache-2.0), `HuhlangC.xcframework` (macOS 13 or later on Apple silicon, iOS 16 or later on devices
and on the simulator on Apple silicon; its macOS library also has the Intel half a Mac app's release build links, which
is built but not tested), this page, the licence and the notices. Unzip it beside your project and add it as a local
package: in Xcode, File > Add Package Dependencies > Add Local, or in a `Package.swift`:

```swift
dependencies: [.package(path: "../huhlang-swift-1.0.0")],
targets: [.target(name: "MyApp", dependencies: [.product(name: "Huhlang", package: "huhlang-swift-1.0.0")])]
```

The library is linked into the app and adds about 10 MB to it.

## API

- `try Huh()` or `try Huh(.init(only: ["eng", "deu"], ...))`: `only` and `ignore` take ISO 639-3 codes (an
  unknown code in `only` throws `HuhError.unknownLanguage`), `minLength` answers `und` below that many UTF-16
  units, and the layer switches `codeLines`, `codeLanguage`, `codeText` and `chatMarkers` are all on by default.
- `identify(text)`: an `Answer` with `lang`, `sure` and `rivals`. `lang` is `"und"` (`Huh.undetermined`,
  `isUndetermined`) when huh? can't tell, with its best guesses in `rivals`. `sure` is the chance the answer is
  right, two decimals rounded down.
- `detect(text)`: the most likely language, with no threshold.
- `spans(text)`: the text in parts, each a `Span` with its `answer` (and `lang`), for code and data its `kind`
  (`"code"`, `"json"`, `"log"` ...), `code` (the programming language), `comments` and `names`, and its place:
  `text[span.range(in: text)]` is the part (`start` and `end` count `text.utf8`).
- `line(text)`: the answer with its spans as the command's JSON line (`huh --spans`).
- `identifyMany`, `detectMany`, `spansMany` and `jsonLines` take an array of texts, cross into the library once
  and, from a few hundred texts on, read them on every core.
- `Huh.languages`, `Huh.version` and `Huh.attribution` (the notice the model ships with).

A `Huh` may be used from any number of tasks and threads at once, and frees itself when the last reference goes.
The model is read once per process and shared by every `Huh`. A Swift string is always valid UTF-8, so the calls
cannot fail; a fault inside huh?'s library stops the program, as a failed precondition does.

## How fast

Microseconds per text on huh?'s test texts (chat messages, many with code, and sentences in every language), on an Apple
M-series Mac with nothing else running, 21 Dec 2026, the best of three runs, with Rust measured in the same run:

| | identify, one call each | identify, one batch | spans, one call each | spans, one batch |
| --- | --- | --- | --- | --- |
| Rust (huhlang-json) | 12.0 µs | 2.8 µs | 27.4 µs | 7.1 µs |
| Swift | 15.1 µs | 6.4 µs | 30.8 µs | 11.0 µs |

Swift costs about 3 µs a text more than Rust, most of it in building Swift strings and arrays for each answer, so a
batch saves less here than in the other packages: about 2.5 times faster per text than a loop.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or licences
screen or page, or a licences file), or include the files. `Huh.attribution` holds ATTRIBUTION.md's text for such a
screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
