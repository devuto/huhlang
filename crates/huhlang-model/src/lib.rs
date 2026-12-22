//! Language identification (or any text classification) with a fastText-style supervised model, in safe Rust
//! with no dependencies.
//!
//! [`Model::from_bytes`] reads a model as fastText and the `fasttext` crate save it: `.bin`, or `.ftz` with a
//! product-quantized input matrix (and, for softmax, optionally a quantized output matrix), with a softmax or a
//! hierarchical-softmax output. From bytes, so a model can be compiled into a binary with `include_bytes!`.
//!
//! [`Model::predict`] gives the same labels and probabilities as the `fasttext` crate's `predict` (0.8.1) on
//! the same model and text, to the bit on Apple silicon: the same tokens, the same input rows, the same order
//! of floating-point operations. [`Model::among`] limits the answer to some labels; for a softmax model it then
//! computes only those labels' rows, so it is faster the fewer labels a caller names.
//!
//! A [`Model`] is immutable, `Send` and `Sync`: threads can share one `&Model` for batch work.
//!
//! ```
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../huhlang/data/huhlang.ftz");
//! let model = huhlang_model::Model::from_bytes(&std::fs::read(path)?)?;
//! let best = model.predict("Wie spät ist es?", 3);
//! assert_eq!(model.labels()[best[0].label], "__label__deu");
//!
//! let european = model.among(&["__label__deu", "__label__eng", "__label__fra"])?;
//! assert_eq!(european.predict("Wie spät ist es?", 3).len(), 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! How a text becomes input, as in the crate: it is split on ASCII space, tab, newline, form feed and carriage
//! return; each token adds its own row when it is in the vocabulary and its letter n-grams (`minn` to `maxn`
//! characters of `<token>`) unless the model has none; tokens that start with `__label__` are left out; a
//! `</s>` token ends the text; word n-grams follow; `</s>` is appended. A text with no row at all (empty,
//! whitespace only) gets no prediction. fastText's C++ `predict` differs on three inputs, and huh? follows the
//! crate: C++ reads only up to the first newline, also splits on vertical tab and NUL, and counts the
//! appended `</s>` in word n-grams.

mod error;
mod load;
mod matrix;
mod output;
#[cfg(test)]
mod tests;
mod text;

use std::cell::RefCell;
use std::fmt;

pub use error::{LabelError, LoadError};

use matrix::Input;
use output::{Output, Restricted};
use text::{Dictionary, Scratch};

/// A loaded model.
pub struct Model {
    labels: Vec<String>,
    dim: usize,
    loss: Loss,
    dictionary: Dictionary,
    input: Input,
    output: Output,
}

/// How the model's output turns into probabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// One output row per label, normalised over all labels.
    Softmax,
    /// A binary tree over the labels, one output row per inner node.
    HierarchicalSoftmax,
}

/// One label of an answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prediction {
    /// The label's index in [`Model::labels`].
    pub label: usize,
    /// As fastText reports it: the model's probability plus fastText's floor of 1e-5 (for hierarchical
    /// softmax, per step down the tree).
    pub probability: f32,
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model")
            .field("labels", &self.labels.len())
            .field("dim", &self.dim)
            .field("loss", &self.loss)
            .finish_non_exhaustive()
    }
}

impl Model {
    /// Reads a model from the bytes of a `.bin` or `.ftz` file.
    ///
    /// # Errors
    ///
    /// A [`LoadError`], without panicking, for anything that is not a well-formed supervised model with a softmax
    /// or hierarchical-softmax output.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, LoadError> {
        load::model(bytes)
    }

    /// The labels, as written in the model (`__label__eng`).
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// The length of the model's vectors.
    #[must_use]
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Whether the model's output is a softmax or a hierarchical softmax.
    #[must_use]
    pub fn loss(&self) -> Loss {
        self.loss
    }

    /// The `k` most probable labels for `text`, most probable first; empty when `k` is 0 or the text has no
    /// word (empty, or whitespace only).
    #[must_use]
    pub fn predict(&self, text: &str, k: usize) -> Vec<Prediction> {
        if k == 0 {
            return Vec::new();
        }
        let k = k.min(self.labels.len());
        self.with_hidden(text, |hidden, scores| self.output.k_best(k, hidden, scores))
    }

    /// The model limited to `labels` (names as in [`Model::labels`]; repeats are ignored).
    ///
    /// # Errors
    ///
    /// [`LabelError::Empty`] for an empty list, [`LabelError::Unknown`] for a name the model does not have.
    pub fn among<S: AsRef<str>>(&self, labels: &[S]) -> Result<Among<'_>, LabelError> {
        let mut picked = Vec::with_capacity(labels.len());
        for name in labels {
            let name = name.as_ref();
            let index = self.labels.iter().position(|l| l == name);
            picked.push(index.ok_or_else(|| LabelError::Unknown(name.to_owned()))?);
        }
        if picked.is_empty() {
            return Err(LabelError::Empty);
        }
        picked.sort_unstable();
        picked.dedup();
        Ok(Among {
            model: self,
            restricted: self.output.restrict(&picked),
            labels: picked,
        })
    }

    /// Runs `answer` on the mean of the text's input rows (with a buffer for scores) and returns its answer as
    /// predictions; none when the text has no input row. The buffers are this thread's, kept between calls.
    fn with_hidden(
        &self,
        text: &str,
        answer: impl FnOnce(&[f32], &mut Vec<f32>) -> Vec<(f32, usize)>,
    ) -> Vec<Prediction> {
        thread_local! {
            static BUFFERS: RefCell<Buffers> = RefCell::default();
        }
        BUFFERS.with_borrow_mut(|b| {
            self.dictionary.rows(text.as_bytes(), &mut b.text);
            let predictions = if b.text.rows.is_empty() {
                Vec::new()
            } else {
                b.hidden.resize(self.dim, 0.0);
                self.input.average(&b.text.rows, &mut b.hidden, &mut b.norms);
                answer(&b.hidden, &mut b.scores)
                    .into_iter()
                    .map(|(probability, label)| Prediction { label, probability })
                    .collect()
            };
            b.trim();
            predictions
        })
    }
}

/// One thread's buffers for predictions.
#[derive(Debug, Default)]
struct Buffers {
    text: Scratch,
    hidden: Vec<f32>,
    scores: Vec<f32>,
    norms: Vec<f32>,
}

impl Buffers {
    /// shortcut: a buffer that grew past 64 Ki numbers for one long text is shrunk back to that, so a thread
    /// does not hold the most it ever needed; raise it if texts that long become the common case.
    fn trim(&mut self) {
        const KEEP: usize = 64 * 1024;
        self.text.trim(KEEP);
        for buffer in [&mut self.hidden, &mut self.scores, &mut self.norms] {
            buffer.clear();
            buffer.shrink_to(KEEP);
        }
    }
}

/// A model limited to some of its labels, from [`Model::among`].
pub struct Among<'m> {
    model: &'m Model,
    labels: Vec<usize>,
    restricted: Restricted<'m>,
}

impl fmt::Debug for Among<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Among")
            .field("labels", &self.labels)
            .finish_non_exhaustive()
    }
}

impl Among<'_> {
    /// The allowed labels, as indices in [`Model::labels`], in ascending order.
    #[must_use]
    pub fn labels(&self) -> &[usize] {
        &self.labels
    }

    /// The `k` most probable of the allowed labels for `text`, most probable first, ranked by their scores
    /// among themselves. That equals the model's full answer filtered to these labels wherever the full answer
    /// tells them apart; it also ranks them where the full answer cannot: softmax probabilities that are all 0
    /// in `f32`, or hierarchical-softmax labels below fastText's 1e-5 floor, which the full answer drops.
    /// Probabilities are over the allowed labels: they sum to 1 over all of them (for softmax plus fastText's
    /// 1e-5 floor each, as in [`Model::predict`]).
    #[must_use]
    pub fn predict(&self, text: &str, k: usize) -> Vec<Prediction> {
        if k == 0 {
            return Vec::new();
        }
        let k = k.min(self.labels.len());
        self.model.with_hidden(text, |hidden, scores| {
            self.restricted.k_best(&self.labels, k, hidden, scores)
        })
    }
}
