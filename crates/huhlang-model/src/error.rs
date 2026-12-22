//! Why a model could not be read, or a list of labels not used.

use std::fmt;

/// Why [`Model::from_bytes`](crate::Model::from_bytes) refused the bytes. A damaged or hostile file gives one of
/// these, never a panic or a huge allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoadError {
    /// The bytes do not start with fastText's magic number.
    NotFastText,
    /// The file's format version is newer than the newest this crate reads.
    NewerVersion(i32),
    /// The model is not a supervised (classification) model.
    NotSupervised,
    /// The model's loss is neither softmax nor hierarchical softmax; the value is fastText's code for it.
    UnsupportedLoss(i32),
    /// The output matrix is quantized while the loss is a hierarchical softmax, a pair fastText does not write.
    QuantizedHierarchicalSoftmax,
    /// The file ends inside this part of the model.
    Truncated(&'static str),
    /// This part of the model disagrees with the bytes or with the other parts.
    Malformed {
        /// The part, such as "the dictionary".
        part: &'static str,
        /// What is wrong with it.
        problem: &'static str,
    },
    /// Bytes follow the end of the model.
    TrailingBytes,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotFastText => f.write_str("not a fastText model (wrong magic number)"),
            LoadError::NewerVersion(version) => {
                write!(
                    f,
                    "fastText format version {version} is newer than {}",
                    crate::load::NEWEST_VERSION
                )
            }
            LoadError::NotSupervised => f.write_str("not a supervised (classification) model"),
            LoadError::UnsupportedLoss(code) => {
                write!(
                    f,
                    "loss {code} is not supported (only softmax and hierarchical softmax)"
                )
            }
            LoadError::QuantizedHierarchicalSoftmax => {
                f.write_str("a quantized output matrix with hierarchical softmax is not supported")
            }
            LoadError::Truncated(part) => write!(f, "the file ends inside {part}"),
            LoadError::Malformed { part, problem } => write!(f, "{part} {problem}"),
            LoadError::TrailingBytes => f.write_str("bytes follow the end of the model"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Why [`Model::among`](crate::Model::among) refused a list of labels.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LabelError {
    /// The model has no label of this name.
    Unknown(String),
    /// The list is empty.
    Empty,
}

impl fmt::Display for LabelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LabelError::Unknown(name) => write!(f, "the model has no label {name:?}"),
            LabelError::Empty => f.write_str("no labels given"),
        }
    }
}

impl std::error::Error for LabelError {}
