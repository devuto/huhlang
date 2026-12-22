//! Tests on tiny models built here, byte by byte in fastText's format, against a plain reference written from
//! fastText's description: double-precision sums, every label scored, no shortcuts. The parity with the
//! `fasttext` crate itself, on real models, is checked by a separate comparison.

use std::collections::HashMap;

use crate::{LabelError, LoadError, Loss, Model, Prediction};

const EOS: &str = "</s>";

/// A fixed pseudo-random sequence, so every model and text here is the same on every run.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn float(&mut self) -> f32 {
        f32::from(u16::try_from(self.next() % 20_001).unwrap()) / 10_000.0 - 1.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next()).unwrap() % n
    }
}

#[derive(Clone, Copy)]
enum Prune {
    No,
    All,
    /// Keep every third bucket.
    Thirds,
}

#[derive(Clone, Copy)]
struct Options {
    loss: i32,
    dim: usize,
    minn: i32,
    maxn: i32,
    bucket: usize,
    word_ngrams: i32,
    quantized: bool,
    norms: bool,
    quantized_output: bool,
    prune: Prune,
}

const SOFTMAX: Options = Options {
    loss: 3,
    dim: 6,
    minn: 2,
    maxn: 4,
    bucket: 101,
    word_ngrams: 2,
    quantized: false,
    norms: false,
    quantized_output: false,
    prune: Prune::No,
};

const WORDS: [&str; 7] = [EOS, "the", "cat", "über", "日本", "😀", "a"];
const LABELS: [(&str, i64); 7] = [
    ("__label__a", 50),
    ("__label__b", 30),
    ("__label__c", 20),
    ("__label__d", 10),
    ("__label__e", 5),
    ("__label__f", 3),
    ("__label__g", 1),
];

/// What the reference needs: the settings and every matrix decoded to plain rows.
struct Reference {
    options: Options,
    input: Vec<Vec<f32>>,
    output: Vec<Vec<f32>>,
    /// Bucket to row among the kept ones; `None` when not pruned.
    kept: Option<HashMap<usize, usize>>,
}

struct Writer(Vec<u8>);

impl Writer {
    fn i32(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.0.extend(v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    /// A count, as fastText writes most of them.
    fn count32(&mut self, v: usize) {
        self.i32(i32::try_from(v).unwrap());
    }
    /// A count written as an `int64_t` (matrix shapes).
    fn count64(&mut self, v: usize) {
        self.i64(i64::try_from(v).unwrap());
    }
}

/// Writes a quantized matrix of `rows` random rows (pieces of 2) and returns the rows it decodes to.
fn write_quantized(w: &mut Writer, rng: &mut Lcg, rows: usize, dim: usize, norms: bool) -> Vec<Vec<f32>> {
    let dsub = 2;
    let nsubq = dim.div_ceil(dsub);
    let lastdsub = if dim.is_multiple_of(dsub) { dsub } else { dim % dsub };
    let centroids: Vec<f32> = (0..dim * 256).map(|_| rng.float()).collect();
    let codes: Vec<u8> = (0..rows * nsubq)
        .map(|_| u8::try_from(rng.below(256)).unwrap())
        .collect();
    let norm_centroids: Vec<f32> = (0..256).map(|_| rng.float().abs() + 0.5).collect();
    let norm_codes: Vec<u8> = (0..rows).map(|_| u8::try_from(rng.below(256)).unwrap()).collect();
    w.u8(u8::from(norms));
    w.count64(rows);
    w.count64(dim);
    w.count32(codes.len());
    w.0.extend(&codes);
    for v in [dim, nsubq, dsub, lastdsub] {
        w.count32(v);
    }
    for &c in &centroids {
        w.f32(c);
    }
    if norms {
        w.0.extend(&norm_codes);
        for v in [1, 1, 1, 1] {
            w.i32(v);
        }
        for &c in &norm_centroids {
            w.f32(c);
        }
    }
    (0..rows)
        .map(|r| {
            let norm = if norms {
                norm_centroids[usize::from(norm_codes[r])]
            } else {
                1.0
            };
            let mut row = Vec::with_capacity(dim);
            for m in 0..nsubq {
                let d = if m == nsubq - 1 { lastdsub } else { dsub };
                let code = usize::from(codes[r * nsubq + m]);
                let start = m * 256 * dsub + code * d;
                row.extend(centroids[start..start + d].iter().map(|c| norm * c));
            }
            row
        })
        .collect()
}

fn write_dense(w: &mut Writer, rng: &mut Lcg, rows: usize, dim: usize) -> Vec<Vec<f32>> {
    w.count64(rows);
    w.count64(dim);
    let data: Vec<Vec<f32>> = (0..rows).map(|_| (0..dim).map(|_| rng.float()).collect()).collect();
    for &v in data.iter().flatten() {
        w.f32(v);
    }
    data
}

fn build(o: Options, seed: u64) -> (Vec<u8>, Reference) {
    let mut rng = Lcg(seed);
    let mut w = Writer(Vec::new());
    w.i32(793_712_314);
    w.i32(12);
    let args = [
        i32::try_from(o.dim).unwrap(),
        5,
        5,
        1,
        5,
        o.word_ngrams,
        o.loss,
        3,
        i32::try_from(o.bucket).unwrap(),
        o.minn,
        o.maxn,
        100,
    ];
    for a in args {
        w.i32(a);
    }
    w.0.extend(1e-4f64.to_le_bytes());
    let kept: Option<HashMap<usize, usize>> = match o.prune {
        Prune::No => None,
        Prune::All => Some(HashMap::new()),
        Prune::Thirds => Some((0..o.bucket).step_by(3).enumerate().map(|(row, b)| (b, row)).collect()),
    };
    w.count32(WORDS.len() + LABELS.len());
    w.count32(WORDS.len());
    w.count32(LABELS.len());
    w.i64(1000);
    w.i64(match &kept {
        None => -1,
        Some(k) => i64::try_from(k.len()).unwrap(),
    });
    for (i, word) in WORDS.iter().enumerate() {
        w.0.extend(word.as_bytes());
        w.u8(0);
        w.i64(100 - i64::try_from(i).unwrap());
        w.u8(0);
    }
    for (label, count) in LABELS {
        w.0.extend(label.as_bytes());
        w.u8(0);
        w.i64(count);
        w.u8(1);
    }
    if let Some(kept) = &kept {
        let mut pairs: Vec<_> = kept.iter().collect();
        pairs.sort();
        for (&b, &row) in pairs {
            w.count32(b);
            w.count32(row);
        }
    }
    let rows = WORDS.len() + kept.as_ref().map_or(o.bucket, HashMap::len);
    w.u8(u8::from(o.quantized));
    let input = if o.quantized {
        write_quantized(&mut w, &mut rng, rows, o.dim, o.norms)
    } else {
        write_dense(&mut w, &mut rng, rows, o.dim)
    };
    w.u8(u8::from(o.quantized_output));
    let output = if o.quantized && o.quantized_output {
        write_quantized(&mut w, &mut rng, LABELS.len(), o.dim, o.norms)
    } else {
        write_dense(&mut w, &mut rng, LABELS.len(), o.dim)
    };
    (
        w.0,
        Reference {
            options: o,
            input,
            output,
            kept,
        },
    )
}

fn fnv(bytes: &[u8]) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for &b in bytes {
        h ^= i32::from(b.cast_signed()).cast_unsigned();
        h = h.wrapping_mul(16_777_619);
    }
    h
}

impl Reference {
    fn bucket_row(&self, bucket: usize) -> Option<usize> {
        match &self.kept {
            None => Some(WORDS.len() + bucket),
            Some(kept) => kept.get(&bucket).map(|r| WORDS.len() + r),
        }
    }

    fn rows(&self, text: &str) -> Vec<usize> {
        let o = &self.options;
        let mut rows = Vec::new();
        let mut hashes: Vec<u32> = Vec::new();
        for token in text.split([' ', '\t', '\n', '\x0c', '\r']).filter(|t| !t.is_empty()) {
            let word = WORDS.iter().position(|w| w == &token);
            let label = LABELS.iter().any(|(l, _)| l == &token);
            if label || (word.is_none() && token.starts_with("__label__")) {
                continue;
            }
            rows.extend(word);
            if token != EOS && o.maxn > 0 {
                let chars: Vec<char> = format!("<{token}>").chars().collect();
                for i in 0..chars.len() {
                    for n in 1..=usize::try_from(o.maxn).unwrap_or(0) {
                        if i + n > chars.len() {
                            break;
                        }
                        if i32::try_from(n).unwrap() >= o.minn && !(n == 1 && (i == 0 || i + n == chars.len())) {
                            let gram: String = chars[i..i + n].iter().collect();
                            rows.extend(self.bucket_row(fnv(gram.as_bytes()) as usize % o.bucket));
                        }
                    }
                }
            }
            hashes.push(fnv(token.as_bytes()));
            if token == EOS {
                break;
            }
        }
        for i in 0..hashes.len() {
            let mut h = i64::from(hashes[i].cast_signed()).cast_unsigned();
            for &next in &hashes[i + 1..hashes.len().min(i + usize::try_from(o.word_ngrams.max(1)).unwrap())] {
                h = h
                    .wrapping_mul(116_049_371)
                    .wrapping_add(i64::from(next.cast_signed()).cast_unsigned());
                rows.extend(self.bucket_row(usize::try_from(h % u64::try_from(o.bucket).unwrap()).unwrap()));
            }
        }
        if !rows.is_empty() {
            rows.push(0); // `</s>` is word 0 here
        }
        rows
    }

    /// Every label's probability as fastText reports it, highest first.
    fn ranking(&self, text: &str) -> Vec<(f64, usize)> {
        let rows = self.rows(text);
        if rows.is_empty() {
            return Vec::new();
        }
        let dim = self.options.dim;
        let mut hidden = vec![0.0f64; dim];
        for &r in &rows {
            for (h, &w) in hidden.iter_mut().zip(&self.input[r]) {
                *h += f64::from(w);
            }
        }
        let len = f64::from(u32::try_from(rows.len()).unwrap());
        for h in &mut hidden {
            *h /= len;
        }
        let dot = |row: &[f32]| row.iter().zip(&hidden).map(|(&w, h)| f64::from(w) * h).sum::<f64>();
        let mut ranking: Vec<(f64, usize)> = if self.options.loss == 3 {
            let logits: Vec<f64> = self.output.iter().map(|r| dot(r)).collect();
            let max = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let sum: f64 = logits.iter().map(|l| (l - max).exp()).sum();
            logits
                .iter()
                .enumerate()
                .map(|(i, l)| ((l - max).exp() / sum + 1e-5, i))
                .collect()
        } else {
            // Huffman tree over the counts, then every leaf's path product with the 1e-5 floor per step.
            let n = LABELS.len();
            let mut count: Vec<i64> = LABELS
                .iter()
                .map(|l| l.1)
                .chain(std::iter::repeat_n(i64::MAX, n - 1))
                .collect();
            let mut parent = vec![(usize::MAX, false); 2 * n - 1];
            // The leaves not picked yet are `0..leaf`, picked from the highest down.
            let (mut leaf, mut node) = (n, n);
            for i in n..2 * n - 1 {
                let mut pick = [0; 2];
                for p in &mut pick {
                    if leaf > 0 && count[leaf - 1] < count[node] {
                        leaf -= 1;
                        *p = leaf;
                    } else {
                        *p = node;
                        node += 1;
                    }
                }
                count[i] = count[pick[0]] + count[pick[1]];
                parent[pick[0]] = (i, false);
                parent[pick[1]] = (i, true);
            }
            (0..n)
                .map(|label| {
                    let mut log = 0.0;
                    let mut at = label;
                    while parent[at].0 != usize::MAX {
                        let (up, right) = parent[at];
                        let f = 1.0 / (1.0 + (-dot(&self.output[up - n])).exp());
                        log += (if right { f } else { 1.0 - f } + 1e-5).ln();
                        at = up;
                    }
                    (log.exp(), label)
                })
                .collect()
        };
        ranking.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranking
    }
}

fn texts(rng: &mut Lcg) -> Vec<String> {
    let pieces = [
        "the",
        "cat",
        "über",
        "日本",
        "😀",
        "a",
        "</s>",
        "__label__b",
        "__label__zz",
        "xyz",
        "Über",
        "naïve",
        "q",
        "\u{FFFD}",
        "\u{80}",
        "\u{10FFFF}",
        "e\u{301}",
        "abcdefghijklmnop",
    ];
    let spaces = [" ", "  ", "\t", "\n", "\r\n", "\x0c"];
    let mut texts: Vec<String> = (0..300)
        .map(|_| {
            let n = 1 + rng.below(8);
            let mut t = String::new();
            for _ in 0..n {
                t.push_str(pieces[rng.below(pieces.len())]);
                t.push_str(spaces[rng.below(spaces.len())]);
            }
            t
        })
        .collect();
    texts.extend(
        [
            "",
            " ",
            "\n\n",
            "the",
            "the cat",
            "😀😀😀",
            "abcdefghijklmnopqrstuvwxyz",
            "a\x0bb",
            "a\0b",
            "</s>",
            "the </s> cat",
        ]
        .map(str::to_owned),
    );
    texts.push("the cat über 日本 ".repeat(2000));
    texts
}

/// huhlang-model's answer against the reference on `texts`: the same top labels where the reference has a clear
/// margin, and probabilities within 1e-4.
fn check(model: &Model, reference: &Reference, texts: &[String]) {
    let mut compared = 0;
    for text in texts {
        let want = reference.ranking(text);
        let got = model.predict(text, 3);
        if want.is_empty() {
            assert!(got.is_empty(), "{text:?}: {got:?}");
            continue;
        }
        assert_eq!(got.len(), 3, "{text:?}");
        for (rank, p) in got.iter().enumerate() {
            let clear = want[rank].0 - want.get(rank + 1).map_or(0.0, |w| w.0) > 1e-3
                && (rank == 0 || want[rank - 1].0 - want[rank].0 > 1e-3);
            if clear {
                assert_eq!(p.label, want[rank].1, "{text:?} rank {rank}: {got:?} against {want:?}");
                compared += 1;
            }
            let reference_p = want.iter().find(|w| w.1 == p.label).unwrap().0;
            assert!(
                (f64::from(p.probability) - reference_p).abs() < 1e-4,
                "{text:?}: {got:?} against {want:?}"
            );
        }
    }
    assert!(compared > texts.len(), "too few clear rankings to compare: {compared}");
}

fn every_kind() -> Vec<(&'static str, Options)> {
    vec![
        ("softmax", SOFTMAX),
        (
            "softmax, no n-grams",
            Options {
                minn: 0,
                maxn: 0,
                word_ngrams: 1,
                ..SOFTMAX
            },
        ),
        (
            "softmax, word n-grams of 3",
            Options {
                word_ngrams: 3,
                dim: 17,
                ..SOFTMAX
            },
        ),
        ("hierarchical", Options { loss: 1, ..SOFTMAX }),
        (
            "hierarchical, dim 37",
            Options {
                loss: 1,
                dim: 37,
                ..SOFTMAX
            },
        ),
        (
            "quantized",
            Options {
                quantized: true,
                ..SOFTMAX
            },
        ),
        (
            "quantized with norms, pruned",
            Options {
                quantized: true,
                norms: true,
                prune: Prune::Thirds,
                dim: 7,
                ..SOFTMAX
            },
        ),
        (
            "quantized, all n-grams pruned",
            Options {
                quantized: true,
                prune: Prune::All,
                ..SOFTMAX
            },
        ),
        (
            "quantized output",
            Options {
                quantized: true,
                norms: true,
                quantized_output: true,
                ..SOFTMAX
            },
        ),
        (
            "quantized hierarchical",
            Options {
                loss: 1,
                quantized: true,
                norms: true,
                prune: Prune::Thirds,
                ..SOFTMAX
            },
        ),
    ]
}

#[test]
fn every_model_kind_agrees_with_the_reference() {
    for (i, (name, options)) in every_kind().into_iter().enumerate() {
        let (bytes, reference) = build(options, 7 + i as u64);
        let model = Model::from_bytes(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(model.labels().len(), LABELS.len(), "{name}");
        assert_eq!(
            model.loss(),
            if options.loss == 3 {
                Loss::Softmax
            } else {
                Loss::HierarchicalSoftmax
            }
        );
        check(&model, &reference, &texts(&mut Lcg(i as u64)));
    }
}

#[test]
fn among_ranks_as_the_filtered_full_answer() {
    for (i, (name, options)) in every_kind().into_iter().enumerate() {
        let (bytes, _) = build(options, 40 + i as u64);
        let model = Model::from_bytes(&bytes).unwrap();
        let among = model
            .among(&["__label__g", "__label__b", "__label__d", "__label__b"])
            .unwrap();
        assert_eq!(among.labels(), [1, 3, 6]);
        for text in texts(&mut Lcg(99)) {
            let full: Vec<Prediction> = model
                .predict(&text, LABELS.len())
                .into_iter()
                .filter(|p| among.labels().contains(&p.label))
                .collect();
            let got = among.predict(&text, 3);
            if model.predict(&text, 1).is_empty() {
                assert_eq!(got, []);
                continue;
            }
            assert_eq!(got.len(), 3, "{name}, {text:?}");
            // The full answer drops hierarchical leaves under fastText's floor; compare with what it kept.
            if let Some(first) = full.first()
                && (full.len() == 1 || first.probability - full[1].probability > 1e-5)
            {
                assert_eq!(got[0].label, first.label, "{name}, {text:?}");
            }
            assert!(got.iter().all(|p| among.labels().contains(&p.label)));
            let sum: f32 = got.iter().map(|p| p.probability).sum();
            assert!((sum - 1.0).abs() < 1e-3, "{name}, {text:?}: probabilities sum to {sum}");
        }
    }
}

#[test]
fn among_refuses_unknown_and_empty_label_lists() {
    let (bytes, _) = build(SOFTMAX, 1);
    let model = Model::from_bytes(&bytes).unwrap();
    assert_eq!(
        model.among(&["__label__nope"]).unwrap_err(),
        LabelError::Unknown("__label__nope".to_owned())
    );
    assert_eq!(model.among::<&str>(&[]).unwrap_err(), LabelError::Empty);
}

#[test]
fn k_is_clamped_and_zero_gives_nothing() {
    let (bytes, _) = build(SOFTMAX, 2);
    let model = Model::from_bytes(&bytes).unwrap();
    assert_eq!(model.predict("the cat", 0), []);
    assert_eq!(model.predict("the cat", 100).len(), LABELS.len());
}

#[test]
fn every_truncation_and_extension_of_a_model_is_an_error() {
    for (name, options) in every_kind() {
        let (bytes, _) = build(Options { bucket: 7, ..options }, 3);
        assert!(Model::from_bytes(&bytes).is_ok(), "{name}");
        for len in 0..bytes.len() {
            assert!(
                Model::from_bytes(&bytes[..len]).is_err(),
                "{name}: {len} bytes read as a model"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Model::from_bytes(&longer).is_err(), "{name}");
    }
}

/// Every byte of every kind of model set in turn to a few values: loading either fails or gives a model that
/// predicts without panicking. Reaches the counts, shapes, codes and pruned pairs that a cut file does not.
#[test]
fn a_damaged_byte_anywhere_never_panics() {
    let probes = ["the cat", "über 日本 😀", "xyz a q", "__label__b the"];
    let damage = |name: &str, options: Options| {
        let (bytes, _) = build(Options { bucket: 7, ..options }, 8);
        for at in 0..bytes.len() {
            for value in [0x00, 0x7F, 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                let run = std::panic::catch_unwind(|| {
                    let Ok(model) = Model::from_bytes(&damaged) else {
                        return;
                    };
                    for text in probes {
                        let _ = model.predict(text, 3);
                        if let Ok(among) = model.among(&["__label__a", "__label__c"]) {
                            let _ = among.predict(text, 2);
                        }
                    }
                });
                assert!(run.is_ok(), "{name}: byte {at} set to {value:#04x} panics");
            }
        }
    };
    // Four loads per byte of every kind of model: one thread per kind shares them over the cores.
    std::thread::scope(|scope| {
        for (name, options) in every_kind() {
            scope.spawn(move || damage(name, options));
        }
    });
}

#[test]
fn damaged_headers_are_errors() {
    let (bytes, _) = build(SOFTMAX, 4);
    let with = |at: usize, value: i32| {
        let mut b = bytes.clone();
        b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        Model::from_bytes(&b)
    };
    let malformed = |part| move |result: Result<Model, LoadError>| matches!(result, Err(LoadError::Malformed { part: p, .. }) if p == part);
    let settings = malformed("the settings");
    assert_eq!(with(0, 1).unwrap_err(), LoadError::NotFastText);
    assert_eq!(with(4, 13).unwrap_err(), LoadError::NewerVersion(13));
    assert!(settings(with(8, 0)), "dim 0");
    assert!(settings(with(8, -6)), "negative dim");
    assert_eq!(
        with(8 + 6 * 4, 2).unwrap_err(),
        LoadError::UnsupportedLoss(2),
        "negative sampling"
    );
    assert_eq!(
        with(8 + 6 * 4, 4).unwrap_err(),
        LoadError::UnsupportedLoss(4),
        "one-vs-all"
    );
    assert_eq!(with(8 + 7 * 4, 1).unwrap_err(), LoadError::NotSupervised);
    assert!(
        malformed("the input matrix")(with(8 + 8 * 4, 1_000_000)),
        "more buckets than input rows"
    );
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(Model::from_bytes(&longer).unwrap_err(), LoadError::TrailingBytes);
    assert_eq!(
        Model::from_bytes(&bytes[..9]).unwrap_err(),
        LoadError::Truncated("the settings")
    );
    let (hs_quantized_output, _) = build(
        Options {
            loss: 1,
            quantized: true,
            quantized_output: true,
            ..SOFTMAX
        },
        5,
    );
    assert_eq!(
        Model::from_bytes(&hs_quantized_output).unwrap_err(),
        LoadError::QuantizedHierarchicalSoftmax
    );
}

#[test]
fn many_threads_share_one_model() {
    fn shared<T: Send + Sync>() {}
    shared::<Model>();
    let (bytes, _) = build(SOFTMAX, 6);
    let model = Model::from_bytes(&bytes).unwrap();
    let texts = texts(&mut Lcg(5));
    let alone: Vec<_> = texts.iter().map(|t| model.predict(t, 2)).collect();
    let together: Vec<Vec<_>> = std::thread::scope(|s| {
        let handles: Vec<_> = texts
            .chunks(50)
            .map(|chunk| s.spawn(|| chunk.iter().map(|t| model.predict(t, 2)).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(alone, together);
}
