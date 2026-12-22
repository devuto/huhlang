# huh? for C and C++

huh?'s language identification as a C library: one header and a static or a shared library, with huh?'s model
inside, so nothing is downloaded or read from disk at run time. It is the same Rust code as the `huh` command, and
its answers are byte for byte the ones the command and the other packages give. C++ includes the same header.

```c
#include <stdio.h>
#include <string.h>
#include "huhlang.h"

int main(void) {
    huh *h;
    if (huh_new(NULL, &h, NULL) != HUH_OK) return 1;
    const char *text = "Wie spät ist es gerade in Tokio?";
    huh_answer a;
    if (huh_identify(h, text, strlen(text), &a) == HUH_OK) printf("%s %.2f\n", a.lang, a.sure);  // deu 0.92
    huh_free(h);
    return 0;
}
```

## Install

Each release carries one archive per platform: `huhlang-c-VERSION-macos-arm64.tar.gz` (macOS 11 or later on Apple
silicon), `huhlang-c-VERSION-linux-x86_64.tar.gz` and `huhlang-c-VERSION-linux-arm64.tar.gz` (Linux; the shared
library needs glibc 2.17 or later, so not Alpine, which uses musl). Each holds `include/huhlang.h`,
`lib/libhuhlang.a`, `lib/libhuhlang.dylib` or `lib/libhuhlang.so`, `lib/pkgconfig/huhlang.pc`, this page, the
licence and the notices.

```
tar -xzf huhlang-c-1.0.0-linux-x86_64.tar.gz
cd huhlang-c-1.0.0-linux-x86_64
# static: the library goes into the program
cc -I include hello.c lib/libhuhlang.a $(sed -n 's/^Libs.private: //p' lib/pkgconfig/huhlang.pc) -o hello
# shared: the program loads lib/libhuhlang.so (or .dylib) when it starts
cc -I include hello.c -L lib -lhuhlang -Wl,-rpath,"$PWD/lib" -o hello
```

With pkg-config, `PKG_CONFIG_PATH=$PWD/lib/pkgconfig pkg-config --cflags --libs huhlang` gives the shared library's
flags (`--static` adds the system libraries the static one needs). The static library holds the model, so a program
linked with it is about 12 MB larger and needs no other file. The shared library is named `@rpath/libhuhlang.dylib`
on macOS: put it beside your program, or set an rpath, as above. On macOS a file downloaded with a browser is
quarantined; `xattr -dr com.apple.quarantine huhlang-c-1.0.0-macos-arm64` lets it load.

## API

`include/huhlang.h` documents every function and field. In short:

- `huh_new(settings, &h, &error)` makes a `huh`; `huh_free(h)` frees it. `settings` is `NULL` for the defaults or a
  `huh_settings` from `huh_settings_default()` with your changes: `only` and `ignore` (ISO 639-3 codes joined by
  commas; an unknown code in `only` fails with `HUH_ERROR_UNKNOWN_LANGUAGE` and a message in `error`),
  `min_length`, the layer switches `code_lines`, `code_language`, `code_text` and `chat_markers` (all on), and
  `offsets`, what span positions count: UTF-8 bytes (the default), UTF-16 units or characters.
- `huh_identify(h, text, length, &answer)`: a `huh_answer` with `lang`, `sure` and up to three `rivals`. `lang` is
  `"und"` (`HUH_UNDETERMINED`) when huh? can't tell, with its best guesses in `rivals`. `sure` is the chance the
  answer is right, two decimals rounded down.
- `huh_detect(h, text, length, &lang)`: the most likely language, with no threshold.
- `huh_spans(h, text, length, &list)`: the text in parts, each a `huh_span` with `start` and `end`, its `answer`,
  and for code and data its `kind` (`"code"`, `"json"`, `"log"` ...), `code` (the programming language),
  `comments` and `names`. Free the list with `huh_span_list_free(&list)`.
- `huh_identify_many`, `huh_detect_many` and `huh_spans_many` take a batch: the texts back to back in one buffer, its
  length, and where each text ends (the last end is the length). A batch crosses into the library once and, from a few
  hundred texts on, is read on every core.
- `huh_identify_json`, `huh_spans_json`, `huh_line_json` and `huh_json_lines` give the `huh` command's JSON, freed
  with `huh_string_free`.
- `huh_language_count()` and `huh_language(i)` list the 212 languages; `huh_version()` and `huh_attribution()`
  (the notice the model ships with) are static.

Texts are UTF-8 with their length in bytes; a text that is not valid UTF-8 fails with `HUH_ERROR_UTF8`. Every
function returns a `huh_status` and writes nothing on an error but `huh_new`'s message; `huh_status_message(status)`
names it.

**Ownership.** Strings returned as `const char *` (codes, kinds, messages, the version) are static and never freed.
JSON returned as `char *` is yours: free it with `huh_string_free`. A span list is yours: free it with
`huh_span_list_free`.

**Threads.** A `huh` is read only, so any number of threads may use one at once. Free it only after every call on it
has returned. The model is read once per process and shared by every `huh`.

## How fast

Microseconds per text on huh?'s test texts (chat messages, many with code, and sentences in every language), on an Apple
M-series Mac with nothing else running, 21 Dec 2026, the best of three runs:

| | identify, one call each | identify, one batch | spans, one call each | spans, one batch |
| --- | --- | --- | --- | --- |
| Rust (huhlang-json) | 11.3 µs | 2.7 µs | 25.9 µs | 6.7 µs |
| C (static library) | 11.4 µs | 2.8 µs | 26.0 µs | 6.8 µs |

C costs what Rust costs: the call into the library adds about 0.1 µs. A batch spreads its texts over every core, so it
is about four times faster per text than a loop.

## Licence

huh?'s code is under the Apache License 2.0 (LICENSE-APACHE). Its model, compiled into this package, is under the huh?
Model Licence 1.0 (LICENSE-MODEL): you may use it with any software and ship it unchanged, also in paid products, with
LICENSE-MODEL, NOTICE and ATTRIBUTION.md; you may not change, retrain or convert it, train another language identifier
on its answers, or charge for the model itself or for a package, app or online service whose main use is identifying
languages with it. franc's writing-system table, compiled in too, is under the MIT License (NOTICE). Using, copying or
distributing this package means you accept the model's licence; if you do not accept it, do not use this package.

When you give this package to others inside your product, put the text of LICENSE-APACHE, LICENSE-MODEL, NOTICE,
THIRD-PARTY-LICENSES and ATTRIBUTION.md where your product lists its licence notices (an "Acknowledgements" or licences
screen or page, or a licences file), or include the files. `huh_attribution()` returns ATTRIBUTION.md's text for such a
screen. Running huh? only on servers that you alone control, and giving nobody a copy, needs no notice.

huh? is published by devuto GmbH: [legal notice (Impressum)](https://devuto.com/imprint/) ·
[privacy notice](https://devuto.com/privacy/).
