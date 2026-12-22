//! Reading a fastText model file (format version 12, as fastText 0.9 and the `fasttext` crate write it) from
//! bytes. Every count and index is checked against the bytes and the other parts, so a damaged or hostile
//! file gives an error, never a panic or a huge allocation, and every index a prediction uses is in range.

use crate::LoadError::{self, Malformed, Truncated};
use crate::matrix::{CENTROIDS, Input, Interleaved, Quantized, Quantizer};
use crate::output::{Output, Tree};
use crate::text::{BucketMap, Dictionary, Pruned, Settings};
use crate::{Loss, Model};

const MAGIC: i32 = 793_712_314;
pub(crate) const NEWEST_VERSION: i32 = 12;
/// fastText's codes for the parts of a model this crate reads.
const LOSS_HIERARCHICAL: i32 = 1;
const LOSS_SOFTMAX: i32 = 3;
const MODEL_SUPERVISED: i32 = 3;
const ENTRY_WORD: u8 = 0;
const ENTRY_LABEL: u8 = 1;

/// The model file from its start, read in order.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn take(&mut self, n: usize, part: &'static str) -> Result<&'a [u8], LoadError> {
        let taken = self
            .bytes
            .get(self.at..self.at.saturating_add(n))
            .ok_or(Truncated(part))?;
        self.at += n;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self, part: &'static str) -> Result<[u8; N], LoadError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N, part)?);
        Ok(out)
    }

    fn i32(&mut self, part: &'static str) -> Result<i32, LoadError> {
        Ok(i32::from_le_bytes(self.array(part)?))
    }

    fn i64(&mut self, part: &'static str) -> Result<i64, LoadError> {
        Ok(i64::from_le_bytes(self.array(part)?))
    }

    fn u8(&mut self, part: &'static str) -> Result<u8, LoadError> {
        Ok(self.array::<1>(part)?[0])
    }

    fn bool(&mut self, part: &'static str) -> Result<bool, LoadError> {
        Ok(self.u8(part)? != 0)
    }

    /// A count, which must not be negative (nor too large for this machine).
    fn count(&mut self, part: &'static str) -> Result<usize, LoadError> {
        let value = self.i64(part)?;
        usize::try_from(value).map_err(|_| negative(part))
    }

    /// A count stored as an `i32`.
    fn count32(&mut self, part: &'static str) -> Result<usize, LoadError> {
        let value = self.i32(part)?;
        usize::try_from(value).map_err(|_| negative(part))
    }

    /// `n` little-endian floats, refused before allocating when the file is too short for them.
    fn f32s(&mut self, n: usize, part: &'static str) -> Result<Vec<f32>, LoadError> {
        let len = n.checked_mul(4).ok_or(Truncated(part))?;
        let bytes = self.take(len, part)?;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect())
    }

    /// A NUL-terminated string.
    fn word(&mut self) -> Result<&'a [u8], LoadError> {
        let rest = &self.bytes[self.at..];
        let len = rest.iter().position(|&b| b == 0).ok_or(Truncated("the dictionary"))?;
        self.at += len + 1;
        Ok(&rest[..len])
    }
}

fn negative(part: &'static str) -> LoadError {
    Malformed {
        part,
        problem: "holds a negative or oversized count",
    }
}

fn other_dimension(part: &'static str) -> LoadError {
    Malformed {
        part,
        problem: "has rows of another length than the model's dimension",
    }
}

/// The settings at the start of the file that the prediction needs.
struct Header {
    dim: usize,
    loss: Loss,
    settings: Settings,
}

fn header(r: &mut Reader) -> Result<Header, LoadError> {
    if r.i32("the header")? != MAGIC {
        return Err(LoadError::NotFastText);
    }
    let version = r.i32("the header")?;
    if version > NEWEST_VERSION {
        return Err(LoadError::NewerVersion(version));
    }
    let mut args = [0i32; 12];
    for a in &mut args {
        *a = r.i32("the settings")?;
    }
    r.take(8, "the settings")?; // the sampling threshold t, a double, used only in training
    let [
        dim,
        _ws,
        _epoch,
        _min_count,
        _neg,
        word_ngrams,
        loss,
        model,
        bucket,
        minn,
        mut maxn,
        _lr_update,
    ] = args;
    if model != MODEL_SUPERVISED {
        return Err(LoadError::NotSupervised);
    }
    // fastText's own rule: supervised models of format 11 had no letter n-grams.
    if version == 11 {
        maxn = 0;
    }
    let loss = match loss {
        LOSS_SOFTMAX => Loss::Softmax,
        LOSS_HIERARCHICAL => Loss::HierarchicalSoftmax,
        other => return Err(LoadError::UnsupportedLoss(other)),
    };
    let (Ok(dim), Ok(bucket)) = (usize::try_from(dim), u32::try_from(bucket)) else {
        return Err(negative("the settings"));
    };
    if dim == 0 {
        return Err(Malformed {
            part: "the settings",
            problem: "give the model's vectors a length of 0",
        });
    }
    Ok(Header {
        dim,
        loss,
        settings: Settings {
            minn,
            maxn,
            bucket,
            // fastText reads any count below 2 as "no word n-grams".
            word_ngrams: usize::try_from(word_ngrams).unwrap_or(0),
        },
    })
}

/// The dictionary: its entries (words first, then labels), each label's training count, and which n-gram
/// buckets a pruned model kept.
struct Vocabulary<'a> {
    entries: Vec<&'a [u8]>,
    nwords: u32,
    label_counts: Vec<i64>,
    pruned: Pruned,
    /// The input rows the n-grams can reach after the words.
    ngram_rows: usize,
}

fn vocabulary<'a>(r: &mut Reader<'a>, buckets: u32) -> Result<Vocabulary<'a>, LoadError> {
    const PART: &str = "the dictionary";
    let size = r.count32(PART)?;
    let nwords = r.i32(PART)?;
    let nlabels = r.count32(PART)?;
    r.i64(PART)?; // tokens seen in training
    let prune_size = r.i64(PART)?;
    let nwords = u32::try_from(nwords).map_err(|_| negative(PART))?;
    // An entry takes at least 10 bytes (its NUL, count and type), so a larger count cannot be real.
    if (nwords as usize).checked_add(nlabels) != Some(size) || nlabels == 0 || size > r.left() / 10 {
        return Err(Malformed {
            part: PART,
            problem: "has counts that disagree, or no labels",
        });
    }
    let mut entries: Vec<&[u8]> = Vec::with_capacity(size);
    let mut label_counts: Vec<i64> = Vec::with_capacity(nlabels);
    for i in 0..size {
        entries.push(r.word()?);
        let count = r.i64(PART)?;
        let kind = r.u8(PART)?;
        // fastText writes words first, then labels; the crate relies on that too.
        match (kind, i < nwords as usize) {
            (ENTRY_WORD, true) => {}
            (ENTRY_LABEL, false) => label_counts.push(count),
            _ => {
                return Err(Malformed {
                    part: PART,
                    problem: "has an entry out of place (words come before labels)",
                });
            }
        }
    }
    // The crate refuses an entry that is not UTF-8, and so does huh?: what one accepts, the other does.
    if entries.iter().any(|e| std::str::from_utf8(e).is_err()) {
        return Err(Malformed {
            part: PART,
            problem: "has an entry that is not UTF-8",
        });
    }
    let (pruned, ngram_rows) = match prune_size {
        ..0 => (Pruned::No, buckets as usize),
        0 => (Pruned::All, 0),
        n => {
            const PAIRS: &str = "the pruned n-grams";
            let n = usize::try_from(n).map_err(|_| Truncated(PAIRS))?;
            if n > r.left() / 8 {
                return Err(Truncated(PAIRS));
            }
            let mut pairs = Vec::with_capacity(n);
            for _ in 0..n {
                let bucket = u32::try_from(r.i32(PAIRS)?).map_err(|_| negative(PAIRS))?;
                let row = u32::try_from(r.i32(PAIRS)?).map_err(|_| negative(PAIRS))?;
                pairs.push((bucket, row));
            }
            let kept_rows = pairs.iter().map(|&(_, row)| row as usize + 1).max().unwrap_or(0);
            (Pruned::Map(BucketMap::new(&pairs, buckets)), kept_rows)
        }
    };
    Ok(Vocabulary {
        entries,
        nwords,
        label_counts,
        pruned,
        ngram_rows,
    })
}

fn dense(r: &mut Reader, dim: usize, part: &'static str) -> Result<Vec<f32>, LoadError> {
    let rows = r.count(part)?;
    if r.count(part)? != dim {
        return Err(other_dimension(part));
    }
    r.f32s(rows.checked_mul(dim).ok_or(Truncated(part))?, part)
}

fn quantizer(r: &mut Reader, part: &'static str) -> Result<Quantizer, LoadError> {
    let (dim, nsubq, dsub, lastdsub) = (r.count32(part)?, r.count32(part)?, r.count32(part)?, r.count32(part)?);
    let covered = (nsubq.max(1) - 1)
        .checked_mul(dsub)
        .and_then(|d| d.checked_add(lastdsub));
    if nsubq == 0 || dsub == 0 || lastdsub == 0 || covered != Some(dim) {
        return Err(Malformed {
            part,
            problem: "has a quantizer whose pieces do not cover a row",
        });
    }
    let centroids = r.f32s(dim.checked_mul(CENTROIDS).ok_or(Truncated(part))?, part)?;
    Ok(Quantizer {
        nsubq,
        dsub,
        lastdsub,
        centroids,
    })
}

fn quantized(r: &mut Reader, dim: usize, part: &'static str) -> Result<Quantized, LoadError> {
    let has_norms = r.bool(part)?;
    let rows = r.count(part)?;
    let cols = r.count(part)?;
    let code_size = r.count32(part)?;
    if cols != dim {
        return Err(other_dimension(part));
    }
    let codes = r.take(code_size, part)?.to_vec();
    let pq = quantizer(r, part)?;
    if dim.checked_mul(CENTROIDS) != Some(pq.centroids.len()) || rows.checked_mul(pq.nsubq) != Some(code_size) {
        return Err(Malformed {
            part,
            problem: "has codes that do not fit its rows",
        });
    }
    let norms = if has_norms {
        let codes = r.take(rows, part)?.to_vec();
        let npq = quantizer(r, part)?;
        if npq.nsubq != 1 || npq.centroids.len() != CENTROIDS {
            return Err(Malformed {
                part,
                problem: "has a norm quantizer of the wrong shape",
            });
        }
        Some((codes, npq.centroids))
    } else {
        None
    };
    Ok(Quantized { rows, codes, pq, norms })
}

/// The input matrix, which must hold every row the dictionary can reach.
fn input(r: &mut Reader, dim: usize, vocabulary: &Vocabulary) -> Result<(Input, bool), LoadError> {
    const PART: &str = "the input matrix";
    let quantized_input = r.bool(PART)?;
    if !quantized_input && !matches!(vocabulary.pruned, Pruned::No) {
        return Err(Malformed {
            part: PART,
            problem: "is not quantized, which a pruned dictionary needs",
        });
    }
    let input = if quantized_input {
        Input::Quantized(quantized(r, dim, PART)?)
    } else {
        Input::Dense {
            dim,
            data: dense(r, dim, PART)?,
        }
    };
    let reachable = (vocabulary.nwords as usize).checked_add(vocabulary.ngram_rows);
    if reachable.is_none_or(|reachable| input.rows() < reachable) {
        return Err(Malformed {
            part: PART,
            problem: "has fewer rows than the dictionary needs",
        });
    }
    Ok((input, quantized_input))
}

fn output(r: &mut Reader, header: &Header, quantized_input: bool, label_counts: &[i64]) -> Result<Output, LoadError> {
    const PART: &str = "the output matrix";
    const ONE_ROW_PER_LABEL: LoadError = Malformed {
        part: PART,
        problem: "does not have one row per label",
    };
    let dim = header.dim;
    // fastText writes the flag even for a dense input, and reads a quantized output only with a quantized input.
    let quantized_output = r.bool(PART)? && quantized_input;
    match (quantized_output, header.loss) {
        (true, Loss::HierarchicalSoftmax) => Err(LoadError::QuantizedHierarchicalSoftmax),
        (true, Loss::Softmax) => {
            let q = quantized(r, dim, PART)?;
            if q.rows != label_counts.len() {
                return Err(ONE_ROW_PER_LABEL);
            }
            Ok(Output::QuantizedSoftmax(q))
        }
        (false, loss) => {
            let data = dense(r, dim, PART)?;
            if label_counts.len().checked_mul(dim) != Some(data.len()) {
                return Err(ONE_ROW_PER_LABEL);
            }
            Ok(match loss {
                Loss::Softmax => Output::Softmax(Interleaved::new(dim, &data)),
                Loss::HierarchicalSoftmax => Output::Hierarchical(Tree::new(label_counts, dim, data)?),
            })
        }
    }
}

pub(crate) fn model(bytes: &[u8]) -> Result<Model, LoadError> {
    let mut r = Reader { bytes, at: 0 };
    let header = header(&mut r)?;
    let vocabulary = vocabulary(&mut r, header.settings.bucket)?;
    let (input, quantized_input) = input(&mut r, header.dim, &vocabulary)?;
    let output = output(&mut r, &header, quantized_input, &vocabulary.label_counts)?;
    if r.left() != 0 {
        return Err(LoadError::TrailingBytes);
    }
    let labels = vocabulary.entries[vocabulary.nwords as usize..]
        .iter()
        .map(|l| String::from_utf8_lossy(l).into_owned())
        .collect();
    Ok(Model {
        labels,
        dim: header.dim,
        loss: header.loss,
        dictionary: Dictionary::new(
            &vocabulary.entries,
            vocabulary.nwords,
            header.settings,
            vocabulary.pruned,
        ),
        input,
        output,
    })
}
