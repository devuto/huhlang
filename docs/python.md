# huh? for Python

huh?'s language identification as a native Python module: the same Rust code as the `huh` command, built with
PyO3 into one wheel per platform for every Python from 3.9 on (the stable ABI, abi3), with huh?'s model inside, so
nothing is downloaded at run time. Types are in `huhlang.pyi`. Answers are byte for byte the ones the command and the other
packages give.

```python
import huhlang

huh = huhlang.Huh()
huh.identify("Das ist ein ganz normaler deutscher Satz.")  # {'lang': 'deu', 'sure': 0.98}
text = "Kannst du das bitte prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```"
[(s["lang"], s.get("code"), s.get("comments", {}).get("lang")) for s in huh.spans(text)]
# [('deu', None, None), ('und', 'python', 'fra')]
```

## Install

```
pip install huhlang
```

There are wheels for Linux on x86_64 and on aarch64 (glibc 2.17 or later; not Alpine, which uses musl) and for macOS 11
or later on Apple silicon. Windows and Intel Macs come later; until then pip finds no wheel there and stops. Each
release on GitHub also carries the wheels.

## API

- `Huh(*, only=None, ignore=None, min_length=0, code_lines=True, code_language=True, code_text=True,
  chat_markers=True)`: `only` and `ignore` take ISO 639-3 codes (an unknown code in `only` raises `ValueError`),
  `min_length` counts UTF-16 units, the rest are the layer switches. A `Huh` is safe to share between threads.
- `identify(text)`: `{"lang", "sure", "rivals"?}`. `lang` is `"und"` (`huhlang.UNDETERMINED`) when huh? can't tell,
  with its best guesses in `rivals`. `sure` is the chance the answer is right, two decimals rounded down.
- `detect(text)`: the most likely language, with no threshold.
- `spans(text)`: the text in parts, each `{"start", "end", "lang", "sure", ...}` with `start` and `end` in
  characters, so `text[start:end]` is the part; code and data have `"kind"`, `"code"`, `"comments"`, `"names"`.
- `line(text)`: the answer with `"spans"`, as `huh --spans` prints it.
- `identify_many`, `detect_many`, `spans_many` take a list of texts and read them on every core with the
  interpreter's lock released; `json_lines(texts)` gives each text's `line` as JSON Lines, to write as they are.
  For a large log, one batch of a few thousand texts at a time is about 4 times faster than a loop.
- `languages()`, `huhlang.ATTRIBUTION` (the notice the model ships with).

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or
licences screen or page, or a licences file), or include the files. `huhlang.ATTRIBUTION` holds ATTRIBUTION.md's text
for such a screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
