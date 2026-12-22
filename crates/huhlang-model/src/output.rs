//! From the averaged input (the hidden vector) to the top labels: softmax over every label, or a walk down
//! the label tree of a hierarchical softmax, each as the `fasttext` crate (0.8.1) does it.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use crate::LoadError;
use crate::matrix::{Interleaved, Quantized, dot_like_neon};

/// fastText's log with its 1e-5 floor; a probability it reports is `exp` of a sum of these.
#[inline]
fn std_log(x: f32) -> f32 {
    (x + 1e-5).ln()
}

/// An `f32` ordered as the crate's `OrdF32`: by `partial_cmp`, NaN equal to everything.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Score(f32);

impl Eq for Score {}

impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Score {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

fn descending(a: &(f32, usize), b: &(f32, usize)) -> Ordering {
    b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal)
}

/// Softmax in place: `exp(x - max)`, summed in order, times `1 / sum`.
fn softmax(values: &mut [f32]) {
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0f32;
    for v in values.iter_mut() {
        *v = (*v - max).exp();
        sum += *v;
    }
    if sum > 0.0 {
        let scale = 1.0 / sum;
        for v in values.iter_mut() {
            *v *= scale;
        }
    }
}

/// The `k` highest probabilities as (probability, index), highest first. The same heap as the crate's
/// `find_k_best`, so even exact ties come out in its order.
fn k_best(k: usize, probabilities: &[f32]) -> Vec<(f32, usize)> {
    let mut heap: BinaryHeap<Reverse<(Score, usize)>> = BinaryHeap::with_capacity(k + 1);
    for (i, &p) in probabilities.iter().enumerate() {
        if p < 0.0 {
            continue;
        }
        if heap.len() == k && heap.peek().is_some_and(|Reverse((low, _))| p < low.0) {
            continue;
        }
        heap.push(Reverse((Score(p), i)));
        if heap.len() > k {
            heap.pop();
        }
    }
    let mut best: Vec<(f32, usize)> = heap.into_iter().map(|Reverse((p, i))| (std_log(p.0), i)).collect();
    best.sort_by(descending);
    best.into_iter().map(|(log, i)| (log.exp(), i)).collect()
}

/// The tree of a hierarchical softmax: Huffman-coded by the labels' training counts, with one output row per
/// inner node giving the odds of going right. Nodes `0..labels` are the labels (the leaves); the inner nodes
/// follow, each after both of its children, and the last is the root.
#[derive(Debug)]
pub(crate) struct Tree {
    labels: usize,
    dim: usize,
    /// Per node its left and right child; `None` for a leaf.
    children: Vec<Option<[usize; 2]>>,
    weights: Vec<f32>,
}

impl Tree {
    /// fastText's Huffman build over `counts` (one per label, in label order), with `weights` holding at least
    /// one row of `dim` per inner node. Fails when the counts do not give a tree, which only a damaged file can
    /// cause.
    pub(crate) fn new(counts: &[i64], dim: usize, weights: Vec<f32>) -> Result<Self, LoadError> {
        let labels = counts.len();
        let size = 2 * labels - 1;
        let mut children = vec![None; size];
        let mut count: Vec<i64> = vec![1_000_000_000_000_000; size];
        count[..labels].copy_from_slice(counts);
        // The leaves not picked yet are `0..leaf`, picked from the highest down; inner nodes from `next` up.
        let (mut leaf, mut next) = (labels, labels);
        for i in labels..size {
            let mut pick = [0usize; 2];
            for p in &mut pick {
                if leaf > 0 && count[leaf - 1] < count[next] {
                    leaf -= 1;
                    *p = leaf;
                } else {
                    *p = next;
                    next += 1;
                }
            }
            // Children always come before their parent in a well-formed tree; this also rules out a cycle.
            if pick.iter().any(|&p| p >= i) {
                return Err(LoadError::Malformed {
                    part: "the dictionary",
                    problem: "has label counts that do not form a tree",
                });
            }
            children[i] = Some(pick);
            // Wrapping, as the crate's plain `+` does in a release build; only counts near i64::MAX get there.
            count[i] = count[pick[0]].wrapping_add(count[pick[1]]);
        }
        Ok(Tree {
            labels,
            dim,
            children,
            weights,
        })
    }

    /// The probability of going right at inner node `node`.
    #[inline]
    fn right_odds(&self, node: usize, hidden: &[f32]) -> f32 {
        let row = node - self.labels;
        let x = dot_like_neon(&self.weights[row * self.dim..(row + 1) * self.dim], hidden);
        1.0 / (1.0 + (-x).exp())
    }

    fn root(&self) -> usize {
        self.children.len() - 1
    }

    /// The crate's depth-first search for the `k` best leaves, left before right, skipping a branch once it
    /// cannot beat the k-th leaf found or falls below fastText's floor. A stack instead of recursion, so a
    /// deep tree cannot overflow it; the order of visits is the same.
    fn k_best(&self, k: usize, hidden: &[f32]) -> Vec<(f32, usize)> {
        let floor = std_log(0.0);
        let mut best: Vec<(f32, usize)> = Vec::with_capacity(k + 1);
        let mut stack = vec![(self.root(), 0.0f32)];
        while let Some((node, score)) = stack.pop() {
            if score < floor || (best.len() == k && best.last().is_some_and(|last| score < last.0)) {
                continue;
            }
            match self.children[node] {
                None => {
                    let at = best.iter().position(|&(s, _)| s < score).unwrap_or(best.len());
                    best.insert(at, (score, node));
                    best.truncate(k);
                }
                Some([left, right]) => {
                    let f = self.right_odds(node, hidden);
                    stack.push((right, score + std_log(f)));
                    stack.push((left, score + std_log(1.0 - f)));
                }
            }
        }
        best.sort_by(descending);
        best.into_iter().map(|(log, i)| (log.exp(), i)).collect()
    }

    /// Per node, whether a leaf below it (or it) is one of `labels`.
    fn reaches(&self, labels: &[usize]) -> Vec<bool> {
        let mut reaches = vec![false; self.children.len()];
        for &l in labels {
            reaches[l] = true;
        }
        // Children come before parents.
        for i in self.labels..self.children.len() {
            if let Some([left, right]) = self.children[i] {
                reaches[i] = reaches[left] || reaches[right];
            }
        }
        reaches
    }

    /// Every allowed leaf's score, in the order the crate's search would meet them.
    fn allowed_scores(&self, reaches: &[bool], hidden: &[f32]) -> Vec<(f32, usize)> {
        let mut leaves = Vec::new();
        let mut stack = vec![(self.root(), 0.0f32)];
        while let Some((node, score)) = stack.pop() {
            if !reaches[node] {
                continue;
            }
            match self.children[node] {
                None => leaves.push((score, node)),
                Some([left, right]) => {
                    let f = self.right_odds(node, hidden);
                    stack.push((right, score + std_log(f)));
                    stack.push((left, score + std_log(1.0 - f)));
                }
            }
        }
        leaves
    }
}

/// The output layer.
#[derive(Debug)]
pub(crate) enum Output {
    Softmax(Interleaved),
    QuantizedSoftmax(Quantized),
    Hierarchical(Tree),
}

/// The output layer cut down to some labels, borrowing from its model's.
#[derive(Debug)]
pub(crate) enum Restricted<'m> {
    /// The allowed labels' rows of the output matrix, in the order of the allowed labels.
    Softmax(Interleaved),
    /// A quantized output reads the allowed labels' rows in place.
    QuantizedSoftmax(&'m Quantized),
    /// The tree, and per tree node whether an allowed label is below it.
    Hierarchical { tree: &'m Tree, reaches: Vec<bool> },
}

impl Output {
    /// The `k` (at least 1) most probable labels as (probability, label), highest first.
    pub(crate) fn k_best(&self, k: usize, hidden: &[f32], scores: &mut Vec<f32>) -> Vec<(f32, usize)> {
        match self {
            Output::Softmax(rows) => {
                rows.dot_rows(hidden, scores);
                softmax(scores);
                k_best(k, scores)
            }
            Output::QuantizedSoftmax(q) => {
                scores.clear();
                scores.extend((0..q.rows).map(|row| q.dot_row(hidden, row)));
                softmax(scores);
                k_best(k, scores)
            }
            Output::Hierarchical(tree) => tree.k_best(k, hidden),
        }
    }

    /// The output layer for `labels` alone (sorted, distinct, at least one).
    pub(crate) fn restrict(&self, labels: &[usize]) -> Restricted<'_> {
        match self {
            Output::Softmax(rows) => Restricted::Softmax(rows.pick(labels)),
            Output::QuantizedSoftmax(q) => Restricted::QuantizedSoftmax(q),
            Output::Hierarchical(tree) => Restricted::Hierarchical {
                tree,
                reaches: tree.reaches(labels),
            },
        }
    }
}

impl Restricted<'_> {
    /// The `k` most probable of the allowed `labels` (those this was made for), with probabilities over the
    /// allowed labels alone.
    pub(crate) fn k_best(
        &self,
        labels: &[usize],
        k: usize,
        hidden: &[f32],
        scores: &mut Vec<f32>,
    ) -> Vec<(f32, usize)> {
        // A softmax ranks the allowed labels by their place in `labels`; the answer names the model's labels.
        let relabel = |best: Vec<(f32, usize)>| best.into_iter().map(|(p, i)| (p, labels[i])).collect();
        match self {
            Restricted::Softmax(rows) => {
                rows.dot_rows(hidden, scores);
                softmax(scores);
                relabel(k_best(k, scores))
            }
            Restricted::QuantizedSoftmax(q) => {
                scores.clear();
                scores.extend(labels.iter().map(|&row| q.dot_row(hidden, row)));
                softmax(scores);
                relabel(k_best(k, scores))
            }
            Restricted::Hierarchical { tree, reaches } => {
                // The tree's leaves are the model's labels already.
                let mut leaves = tree.allowed_scores(reaches, hidden);
                leaves.sort_by(descending);
                let top = leaves.first().map_or(0.0, |l| l.0);
                let sum: f32 = leaves.iter().map(|(s, _)| (s - top).exp()).sum();
                leaves.truncate(k);
                leaves.into_iter().map(|(s, l)| ((s - top).exp() / sum, l)).collect()
            }
        }
    }
}
