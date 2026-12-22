# huh? for .NET

huh?'s language identification for C# and every .NET language: the `Devuto.Huhlang` NuGet package, a small C# layer
over huh?'s native library, with huh?'s model inside, so nothing is downloaded or read from disk at run time. Its
answers are byte for byte the ones the `huh` command and the other packages give.

```csharp
using Devuto.Huhlang;

using var huh = new Huh();
Answer a = huh.Identify("Wie spät ist es gerade in Tokio?");
Console.WriteLine(a);  // deu 0.92
```

## Install

The package is attached to each [release](https://github.com/devuto/huhlang/releases) as
`Devuto.Huhlang.VERSION.nupkg`; it is not on nuget.org. In your project's folder, beside the `.csproj`, put it in a
folder `packages`, and save this as `nuget.config`. It makes that folder the only place `Devuto.Huhlang` is taken
from, so a package of the same name on another source is never used, and lets every other package come from
nuget.org as before:

```xml
<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <add key="huhlang" value="packages" />
  </packageSources>
  <packageSourceMapping>
    <packageSource key="huhlang">
      <package pattern="Devuto.Huhlang" />
    </packageSource>
    <packageSource key="nuget.org">
      <package pattern="*" />
    </packageSource>
  </packageSourceMapping>
</configuration>
```

Then add the package:

```
dotnet add package Devuto.Huhlang --version 1.0.0
```

It has an assembly for .NET 10 (`net10.0`) and one for `netstandard2.0`, for a project on .NET 6 to 9, and the native
library for macOS on Apple silicon (`osx-arm64`) and Linux on x86_64 and ARM (`linux-x64`, `linux-arm64`, glibc 2.17
or later), which .NET picks at run time. Both assemblies are tested on .NET 10. The package carries no library for
Windows or Intel Macs yet.

## API

- `new Huh()` or `new Huh(new HuhSettings { ... })`: `Only` and `Ignore` take ISO 639-3 codes (an unknown code in
  `Only` throws `ArgumentException`), `MinLength` answers `und` below that many UTF-16 units, and the layer switches
  `CodeLines`, `CodeLanguage`, `CodeText` and `ChatMarkers` are all on by default.
- `Identify(text)`: an `Answer` with `Lang`, `Sure` and `Rivals`. `Lang` is `"und"` (`Huh.Undetermined`,
  `IsUndetermined`) when huh? can't tell, with its best guesses in `Rivals`. `Sure` is the chance the answer is
  right, two decimals rounded down.
- `Detect(text)`: the most likely language, with no threshold.
- `Spans(text)`: the text in parts, each a `Span` with `Start`, `End` and `Length` in UTF-16 units, so
  `text.Substring(span.Start, span.Length)` is the part, its `Answer` (and `Lang`), and for code and data its `Kind`
  (`"code"`, `"json"`, `"log"` ...), `Code` (the programming language), `Comments` and `Names`.
- `Line(text)`: the answer with its spans as the command's JSON line (`huh --spans`).
- `IdentifyMany`, `DetectMany`, `SpansMany` and `JsonLines` take a list of texts, cross into native code once and,
  from a few hundred texts on, read them on every core.
- `Huh.Languages()`, `Huh.Version()` and `Huh.Attribution()` (the notice the model ships with) are static.

A `Huh` is safe to share between threads. `Dispose` frees it; a call after that throws `ObjectDisposedException`,
also when it races `Dispose` on another thread. One never disposed is freed by its finalizer.

## How fast

Microseconds per text on huh?'s test texts (chat messages, many with code, and sentences in every language), on an Apple
M-series Mac with nothing else running, 21 Dec 2026, the best of three runs:

| | identify, one call each | identify, one batch | spans, one call each | spans, one batch |
| --- | --- | --- | --- | --- |
| Rust (huhlang-json) | 11.3 µs | 2.7 µs | 25.9 µs | 6.7 µs |
| .NET 10 (P/Invoke) | 11.8 µs | 3.1 µs | 26.2 µs | 7.1 µs |

.NET costs about 0.5 µs a text more than Rust, for turning each text into UTF-8 and each answer into objects. A batch
crosses once and spreads its texts over every core, so it is about four times faster per text than a loop.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or licences
screen or page, or a licences file), or include the files. `Huh.Attribution()` returns ATTRIBUTION.md's text for such a
screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
