//! Language identification with huh?'s model, compiled into the binary, and the letters of a text per writing
//! system.
//!
//! [`Model`] is a fastText-style classifier trained only on explicitly licensed text. [`ATTRIBUTION`] is the notice its training sources ask for, which ships with
//! it. [`script_counts`] counts letters per writing system, which is exact on any length of text.
//!
//! How huh? reads a message is here too, for any model `huhlang-model` reads: [`prose`] takes out code, links,
//! addresses and markdown, [`writing`] tells text written only in Han, kana or Hangul, and a [`Reader`] answers
//! with both on top of the model. [`Model`] answers through a [`Reader`] over the compiled-in model.
//!
//! ```
//! use huhlang::Model;
//!
//! assert_eq!(Model::new().detect("The quick brown fox jumps over the lazy dog"), "eng");
//! ```

mod code;
mod inner;
mod markers;
mod model;
mod proglang;
mod prose;
mod reader;
#[cfg(test)]
mod runs;
mod script;
mod spans;
pub mod sure;
mod tables;

pub use code::DataKind;
pub use markers::{LEAN_SURE, marker_languages};
pub use model::{ATTRIBUTION, IGNORED_FIRST_FLOOR, Model, UNDETERMINED, UnknownLanguages};
pub use proglang::name as programming_language;
pub use prose::prose;
pub use reader::{HAN_LANGUAGES, HANGUL_LANGUAGE, KANA_LANGUAGE, Reader, Writing, writing};
pub use script::{ScriptCount, script_counts};
pub use spans::{COMMENT_CHARS, CodeText, NAME_WORDS, SWITCH_COST, Span, SpanKind};
pub use sure::{Answer, MIN_LETTERS, UNSURE_BELOW};
