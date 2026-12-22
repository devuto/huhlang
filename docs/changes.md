# Changes

What changed for you in each version of huh?. Every package of a version has the same version number, the same model
and the same answers.

## When answers change

- **A patch release** (1.0.1) fixes bugs, packaging or documentation and changes no answer.
- **A release that changes answers**, with a new model or new rules, is at least a minor release (1.1.0). Its entry
  here says what moved, with the accuracy before and after, also where it got worse.
- **A change that breaks code using huh?**, such as a removed function or a changed field in the answer, comes only
  in a major release (2.0.0).

## 1.0.0

The first public release.

- **212 languages**, with an answer that says how sure it is and `und` when huh? can't tell, the parts of a mixed
  text by language, code and logs in a message left out before it decides, and the options `only`, `ignore` and
  `min_length`.
- **Packages:** the Rust library on crates.io (`huhlang`, with the `huh` command as `huhlang-cli`), JavaScript and
  TypeScript on npm (`huhlang`), Python on PyPI (`huhlang`) and Java on Maven Central (`com.devuto.huhlang:huhlang`).
  The command, .NET (`Devuto.Huhlang`), C and C++, Go and Swift are files attached to the release. All give byte for
  byte the same answers.
- **Platforms:** macOS on Apple silicon and Linux on x86_64 and ARM (glibc 2.17 or later). The JavaScript package is
  WebAssembly and should run anywhere Node runs. Windows, Intel Macs and Alpine (musl) come later.
- **Accuracy**, as the README's "How it compares" measures it: 97.7 to 98.9% right on whole sentences of three public
  test sets and 80.4 to 88.1% on 20-character pieces of them. GlotLID v4 is more accurate on every set; lid.176 is
  ahead on whole sentences of two of the sets and on chat messages; on short text lid.176 and lingua are ahead of
  huh?'s answer. The README's "Where huh? loses" lists every case.
- **Known weak spots:** very short texts such as greetings, where huh? often answers `und` or names a close relative,
  and close relatives such as Bosnian, Croatian and Serbian.
