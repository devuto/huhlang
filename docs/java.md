# huh? for Java

huh?'s language identification for Java 8 and later: the same Rust code as the `huh` command, called through JNI,
with huh?'s model inside, so nothing is downloaded at run time. One JAR carries the native library for macOS on
Apple silicon, Linux x86_64 and Linux aarch64 and loads the right one from itself. Answers are byte for byte the
ones the command and the other packages give.

```java
import com.devuto.huhlang.Answer;
import com.devuto.huhlang.Huh;
import com.devuto.huhlang.Span;

try (Huh huh = new Huh()) {
    huh.identify("Das ist ein ganz normaler deutscher Satz.");  // {"lang":"deu","sure":0.98}
    String text = "Kannst du das bitte prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```";
    for (Span span : huh.spans(text)) {
        System.out.println(span.lang() + " " + span.code().orElse("-") + " " + span.comments().map(Answer::lang).orElse("-"));
    }
    // deu - -
    // und python fra
}
```

## Install

The JAR is on Maven Central as `com.devuto.huhlang:huhlang`, with no dependencies of its own. In a Gradle build:

```kotlin
implementation("com.devuto.huhlang:huhlang:1.0.0")
```

In Maven:

```xml
<dependency>
  <groupId>com.devuto.huhlang</groupId>
  <artifactId>huhlang</artifactId>
  <version>1.0.0</version>
</dependency>
```

Each release on GitHub also carries the JAR as `huhlang-VERSION.jar`, to put on the class path as it is.

Its module name is `com.devuto.huhlang`. The Linux libraries need glibc 2.17 or later (any Linux of the last ten
years but Alpine, which uses musl).

## API

- `new Huh()` or `Huh.builder()...build()`: `only(codes)` and `ignore(codes)` take ISO 639-3 codes (an unknown
  code in `only` throws `IllegalArgumentException`), `minLength(chars)`, and the layer switches `codeLines`,
  `codeLanguage`, `codeText` and `chatMarkers`, all on by default.
- `identify(text)`: an `Answer` with `lang()`, `sure()` and `rivals()`. `lang()` is `"und"` (`Huh.UNDETERMINED`,
  `isUndetermined()`) when huh? can't tell, with its best guesses in `rivals()`. `sure()` is the chance the answer
  is right, two decimals rounded down.
- `detect(text)`: the most likely language, with no threshold.
- `spans(text)`: the text in parts, each a `Span` with `start()` and `end()` in `char`s, so
  `text.substring(span.start(), span.end())` is the part; code and data have `kind()`, `code()` (the programming
  language), `comments()` and `names()`.
- `line(text)`: the answer with its spans, as `huh --spans` prints it.
- `identifyMany`, `detectMany`, `spansMany`, `linesMany` take a `List<String>`, cross into native code once and, from a
  few hundred texts on, read them on every core; `jsonLines(texts)` gives each text's line as JSON Lines, to write as they are.
- `toJson()` on `Answer`, `Span` and `Line` writes the command's JSON; `languages()` and `attribution()` (the notice
  the model ships with) are static.

A `Huh` is only its settings (the model is read once per process), safe to share between threads, and holds a
little native memory that `close()` frees (for a `Huh` never closed, the next `Huh` made after the garbage
collector found it unreachable frees it). A call after `close()` throws `IllegalStateException`, also when it
races `close()` on another thread: the native side holds each `Huh` under a number, never a pointer.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or
licences screen or page, or a licences file), or include the files. `Huh.attribution()` returns ATTRIBUTION.md's text
for such a screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
