# huh? for JavaScript and TypeScript

huh?'s language identification in Node and in browsers: the same Rust code as the `huh` command, compiled to one
WebAssembly file with huh?'s model inside (about 9.8 MB, 6.9 MB gzipped), so nothing is downloaded at run time.
Types are included. Answers are byte for byte the ones the command and the other packages give.

````ts
import { Huh } from "huhlang";

const huh = new Huh();
huh.identify("Das ist ein ganz normaler deutscher Satz."); // { lang: "deu", sure: 0.98 }
const text =
  "Kannst du das bitte prüfen?\n```python\n# On ignore les notes vides, elles ne comptent pas dans la moyenne\ntotal = sum(n for n in notes if n is not None)\n```";
huh
  .spans(text)
  .map((s) => (s.kind ? `${s.code}, comments ${s.comments?.lang}` : s.lang));
// ["deu", "python, comments fra"]
````

## Install

```
npm install huhlang
```

Each release on GitHub also carries the package as `huhlang-VERSION.tgz`. It is one WebAssembly build, so it should
run on every platform Node runs on; it is tested on macOS and Linux.

## API

- `new Huh(options?)`: `only` and `ignore` (ISO 639-3 codes; an unknown code in `only` throws), `minLength`
  (UTF-16 units), and the layer switches `codeLines`, `codeLanguage`, `codeText`, `chatMarkers`, all on by default.
- `identify(text)`: `{ lang, sure, rivals? }`. `lang` is `"und"` (`UNDETERMINED`) when huh? can't tell, with its
  best guesses in `rivals`. `sure` is the chance the answer is right, two decimals rounded down.
- `detect(text)`: the most likely language, with no threshold.
- `spans(text)`: the text in parts, each `{ start, end, lang, sure, rivals?, kind?, code?, comments?, names? }`, with
  `start` and `end` in UTF-16 units, so `text.slice(start, end)` is the part.
- `line(text)`: the answer with `spans`, as `huh --spans` prints it.
- `identifyMany`, `detectMany`, `spansMany` take an array of texts; `jsonLines(texts)` gives each text's `line` as
  JSON Lines. A batch crosses into WebAssembly once.
- `languages()`, `attribution()` (the notice the model ships with, also `ATTRIBUTION.md` in the package).

The types name `Symbol.dispose` (wasm-bindgen's `using` support), so TypeScript needs `"lib": ["esnext"]` or
`skipLibCheck`. In Node, `import` reads the `.wasm` from disk synchronously; in a browser or bundler it is fetched next to
`index.js` once, with a top-level `await`. A `Huh` holds memory in WebAssembly until `huh.free()`, or until it is
garbage-collected.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or
licences screen or page, or a licences file), or include the files. A web page that loads huh? gives each visitor a
copy, so the page needs the notices too. `attribution()` returns ATTRIBUTION.md's text for such a screen. Running huh?
only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
