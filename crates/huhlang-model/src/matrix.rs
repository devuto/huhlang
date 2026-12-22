//! The model's matrices and the arithmetic on them, in the same order of operations as the `fasttext` crate
//! (0.8.1) on Apple silicon, so the answers are equal to the bit and not only close.

/// Centroids per sub-quantizer: one byte of code each.
pub(crate) const CENTROIDS: usize = 256;

/// A product quantizer: a row is cut into `nsubq` pieces of `dsub` numbers (the last one `lastdsub`), and each
/// piece is stored as the index of its nearest centroid.
#[derive(Debug)]
pub(crate) struct Quantizer {
    pub(crate) nsubq: usize,
    pub(crate) dsub: usize,
    pub(crate) lastdsub: usize,
    pub(crate) centroids: Vec<f32>,
}

impl Quantizer {
    #[inline]
    fn centroid(&self, m: usize, code: u8) -> &[f32] {
        let d = if m == self.nsubq - 1 { self.lastdsub } else { self.dsub };
        let start = m * CENTROIDS * self.dsub + usize::from(code) * d;
        &self.centroids[start..start + d]
    }

    /// `x · row`, the row given by its codes, summed in order.
    #[inline]
    fn dot_code(&self, x: &[f32], codes: &[u8]) -> f32 {
        let mut sum = 0.0f32;
        for (m, &code) in codes.iter().enumerate() {
            for (&x, &c) in x[m * self.dsub..].iter().zip(self.centroid(m, code)) {
                sum += x * c;
            }
        }
        sum
    }
}

/// A product-quantized matrix (fastText's `QuantMatrix`), with each row's norm quantized too when `norms` is
/// set (fastText's `qnorm`).
#[derive(Debug)]
pub(crate) struct Quantized {
    pub(crate) rows: usize,
    pub(crate) codes: Vec<u8>,
    pub(crate) pq: Quantizer,
    /// Per row the code of its norm, and the 256 norm centroids.
    pub(crate) norms: Option<(Vec<u8>, Vec<f32>)>,
}

impl Quantized {
    #[inline]
    fn codes(&self, row: usize) -> &[u8] {
        &self.codes[row * self.pq.nsubq..(row + 1) * self.pq.nsubq]
    }

    #[inline]
    fn norm(&self, row: usize) -> f32 {
        self.norms
            .as_ref()
            .map_or(1.0, |(codes, centroids)| centroids[usize::from(codes[row])])
    }

    /// Row `row` times `x`, as fastText's `QuantMatrix::dotRow`.
    pub(crate) fn dot_row(&self, x: &[f32], row: usize) -> f32 {
        self.pq.dot_code(x, self.codes(row)) * self.norm(row)
    }
}

/// The input matrix: one row per word and per kept n-gram bucket.
#[derive(Debug)]
pub(crate) enum Input {
    Dense { dim: usize, data: Vec<f32> },
    Quantized(Quantized),
}

impl Input {
    pub(crate) fn rows(&self) -> usize {
        match self {
            Input::Dense { dim, data } => data.len() / dim,
            Input::Quantized(q) => q.rows,
        }
    }

    /// The mean of `rows` (never empty) into `hidden`: the sum in the order given, then times `1 / len`, as
    /// the crate does (its reciprocal is an `f32`, fastText's C++ a `double`).
    /// `norms` is a buffer for the rows' norms of a quantized matrix.
    pub(crate) fn average(&self, rows: &[u32], hidden: &mut [f32], norms: &mut Vec<f32>) {
        match self {
            Input::Dense { dim, data } => {
                let row = |r: u32| &data[r as usize * dim..(r as usize + 1) * dim];
                hidden.copy_from_slice(row(rows[0]));
                for &r in &rows[1..] {
                    for (h, &w) in hidden.iter_mut().zip(row(r)) {
                        *h += w;
                    }
                }
            }
            Input::Quantized(q) => {
                // Piece by piece instead of row by row: each number still gets the rows' terms in the same
                // order, so the sums are the crate's to the bit, but a piece's sums stay in registers.
                norms.clear();
                norms.extend(rows.iter().map(|&r| q.norm(r as usize)));
                let alphas = &*norms;
                let pq = &q.pq;
                for m in 0..pq.nsubq {
                    let d = if m == pq.nsubq - 1 { pq.lastdsub } else { pq.dsub };
                    let base = m * CENTROIDS * pq.dsub;
                    let centroid = |r: u32| {
                        let start = base + usize::from(q.codes[r as usize * pq.nsubq + m]) * d;
                        &pq.centroids[start..start + d]
                    };
                    let piece = &mut hidden[m * pq.dsub..m * pq.dsub + d];
                    if let [x0, x1] = piece {
                        // fastText's default piece of two numbers.
                        let (mut s0, mut s1) = (0.0f32, 0.0f32);
                        for (&r, &alpha) in rows.iter().zip(alphas) {
                            let c = centroid(r);
                            s0 += alpha * c[0];
                            s1 += alpha * c[1];
                        }
                        (*x0, *x1) = (s0, s1);
                    } else {
                        piece.fill(0.0);
                        for (&r, &alpha) in rows.iter().zip(alphas) {
                            for (x, &c) in piece.iter_mut().zip(centroid(r)) {
                                *x += alpha * c;
                            }
                        }
                    }
                }
            }
        }
        let scale = 1.0 / count_f32(rows.len());
        for h in hidden.iter_mut() {
            *h *= scale;
        }
    }
}

/// A count as the nearest `f32`, as the crate divides by it.
#[expect(
    clippy::cast_precision_loss,
    reason = "the crate rounds the count to f32 before dividing, so huh? must too to give its answers to the bit"
)]
pub(crate) fn count_f32(n: usize) -> f32 {
    n as f32
}

/// Rows of a dense matrix are dotted with a vector this many at a time: four 4-lane registers of sums, so four
/// independent chains of adds hide each add's latency (two registers, at 8, left the loop waiting on them).
const LANES: usize = 16;

/// A dense matrix stored `LANES` rows at a time, column by column, so that the dot products of `LANES` rows
/// run side by side in vector registers while each row's sum keeps the plain left-to-right order of the
/// crate's `iter().sum()`. Rows past the end of the last group are zero and never read out.
#[derive(Debug)]
pub(crate) struct Interleaved {
    rows: usize,
    dim: usize,
    data: Vec<f32>,
}

impl Interleaved {
    /// Where number `j` of row `i` is stored.
    #[inline]
    fn at(dim: usize, i: usize, j: usize) -> usize {
        (i / LANES) * LANES * dim + j * LANES + i % LANES
    }

    /// From a row-major matrix of rows `dim` long.
    pub(crate) fn new(dim: usize, matrix: &[f32]) -> Self {
        let rows = matrix.len() / dim;
        let mut data = vec![0.0; rows.div_ceil(LANES) * LANES * dim];
        for (i, row) in matrix.chunks_exact(dim).enumerate() {
            for (j, &w) in row.iter().enumerate() {
                data[Self::at(dim, i, j)] = w;
            }
        }
        Interleaved { rows, dim, data }
    }

    /// A matrix of the given rows of this one, in that order.
    pub(crate) fn pick(&self, rows: &[usize]) -> Self {
        let dim = self.dim;
        let mut data = vec![0.0; rows.len().div_ceil(LANES) * LANES * dim];
        for (i, &r) in rows.iter().enumerate() {
            for j in 0..dim {
                data[Self::at(dim, i, j)] = self.data[Self::at(dim, r, j)];
            }
        }
        Interleaved {
            rows: rows.len(),
            dim,
            data,
        }
    }

    /// `out[i] = row i · x` for every row.
    pub(crate) fn dot_rows(&self, x: &[f32], out: &mut Vec<f32>) {
        out.clear();
        for group in self.data.chunks_exact(self.dim * LANES) {
            let (columns, _) = group.as_chunks::<LANES>();
            // -0.0, the start of std's float `Sum`, so even a zero row matches the crate.
            let mut sums = [-0.0f32; LANES];
            for (column, &x) in columns.iter().zip(x) {
                for (sum, &w) in sums.iter_mut().zip(column) {
                    *sum += w * x;
                }
            }
            out.extend_from_slice(&sums);
        }
        out.truncate(self.rows);
    }
}

/// `a · b` in the order of the crate's NEON kernel, which its hierarchical softmax uses on Apple silicon: 16
/// numbers at a time into four 4-lane fused multiply-add sums, the sums added pairwise, the lanes added
/// pairwise, then the rest one by one. On other machines the crate uses other kernels, and its answers there
/// may differ from these in the last bit.
pub(crate) fn dot_like_neon(a: &[f32], b: &[f32]) -> f32 {
    let (a16, a_rest) = a.as_chunks::<16>();
    let (b16, b_rest) = b.as_chunks::<16>();
    let mut sums = [[0.0f32; 4]; 4];
    for (a, b) in a16.iter().zip(b16) {
        for (q, sum) in sums.iter_mut().enumerate() {
            for (l, s) in sum.iter_mut().enumerate() {
                // shortcut: without a hardware FMA (x86-64 below the `fma` feature) this is a libm call; build
                // with that feature when huh? ships for x86.
                *s = a[q * 4 + l].mul_add(b[q * 4 + l], *s);
            }
        }
    }
    let lanes: [f32; 4] = std::array::from_fn(|l| (sums[0][l] + sums[1][l]) + (sums[2][l] + sums[3][l]));
    let mut result = (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]);
    for (&a, &b) in a_rest.iter().zip(b_rest) {
        result += a * b;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaved_rows_equal_a_plain_sum() {
        let dim = 5;
        let rows: Vec<Vec<f32>> = (0..11)
            .map(|r| (0..dim).map(|j| count_f32((r * 7 + j * 3) % 13) * 0.37 - 2.0).collect())
            .collect();
        let x: Vec<f32> = (0..dim).map(|j| count_f32(j) * 0.11 - 0.2).collect();
        let m = Interleaved::new(dim, &rows.concat());
        let mut out = Vec::new();
        m.dot_rows(&x, &mut out);
        let want: Vec<f32> = rows
            .iter()
            .map(|r| r.iter().zip(&x).map(|(a, b)| a * b).sum())
            .collect();
        assert_eq!(out, want);
        m.pick(&[10, 0, 3]).dot_rows(&x, &mut out);
        assert_eq!(out, [want[10], want[0], want[3]]);
    }

    #[test]
    fn neon_order_dot_is_close_to_a_plain_sum() {
        for n in [0, 3, 16, 17, 64, 70] {
            let a: Vec<f32> = (0..n).map(|i| (count_f32(i) * 0.7).sin()).collect();
            let b: Vec<f32> = (0..n).map(|i| (count_f32(i) * 1.3).cos()).collect();
            let plain: f64 = a.iter().zip(&b).map(|(x, y)| f64::from(*x) * f64::from(*y)).sum();
            assert!((f64::from(dot_like_neon(&a, &b)) - plain).abs() < 1e-4, "n = {n}");
        }
    }

    #[test]
    fn quantized_rows_decode_their_centroids() {
        // dim 3 in pieces of 2 and 1; centroid c of piece m holds the numbers 10m + c (+0.5 for the second).
        let mut centroids = vec![0.0; 3 * CENTROIDS];
        for c in 0..CENTROIDS {
            centroids[2 * c] = count_f32(c);
            centroids[2 * c + 1] = count_f32(c) + 0.5;
            centroids[2 * CENTROIDS + c] = 10.0 + count_f32(c);
        }
        let q = Quantized {
            rows: 1,
            codes: vec![2, 3],
            pq: Quantizer {
                nsubq: 2,
                dsub: 2,
                lastdsub: 1,
                centroids,
            },
            norms: None,
        };
        let input = Input::Quantized(q);
        let mut hidden = [0.0; 3];
        input.average(&[0, 0], &mut hidden, &mut Vec::new());
        assert_eq!(hidden, [2.0, 2.5, 13.0]);
        let Input::Quantized(q) = &input else { unreachable!() };
        assert_eq!(q.dot_row(&[1.0, 1.0, 1.0], 0), 17.5);
    }
}
