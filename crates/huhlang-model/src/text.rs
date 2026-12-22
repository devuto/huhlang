//! From a text to the rows of the input matrix it averages, as the `fasttext` crate (0.8.1) computes them for
//! `predict`: whitespace tokens, each one's word row and letter n-grams, word n-grams, and `</s>` at the end.

/// The end-of-sentence token. fastText's file reader turns a newline into it; at prediction it is appended to
/// every text, and a text that holds it stops there.
pub(crate) const EOS: &[u8] = b"</s>";
/// A token with this prefix is a label, not a word: fastText leaves it out of the input.
const LABEL_PREFIX: &[u8] = b"__label__";
/// fastText's hash: 32-bit FNV-1a over the bytes read as signed (`int8_t`), so a byte of 0x80 or more is
/// sign-extended before the xor.
const FNV_OFFSET: u32 = 2_166_136_261;
const FNV_PRIME: u32 = 16_777_619;
/// The multiplier of fastText's rolling hash for word n-grams.
const WORD_NGRAM_PRIME: u64 = 116_049_371;

#[inline]
fn fnv_step(h: u32, byte: u8) -> u32 {
    (h ^ i32::from(byte.cast_signed()).cast_unsigned()).wrapping_mul(FNV_PRIME)
}

/// fastText's hash of a token or letter n-gram.
pub(crate) fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(FNV_OFFSET, |h, &b| fnv_step(h, b))
}

/// The whitespace the `fasttext` crate splits a text on at prediction (`char::is_ascii_whitespace`): space,
/// tab, newline, form feed and carriage return. fastText's C++ reader also splits on vertical tab and NUL, and
/// stops at the first newline; the crate does neither, and huh? follows the crate.
#[inline]
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r')
}

#[inline]
fn is_continuation(b: u8) -> bool {
    b & 0xC0 == 0x80
}

/// How letter and word n-grams map to input rows after a quantized model dropped some of them.
#[derive(Debug)]
pub(crate) enum Pruned {
    /// Not pruned: n-gram bucket `b` is row `nwords + b`.
    No,
    /// Every n-gram was dropped.
    All,
    /// Bucket `b` is row `nwords + map[b]`, or dropped when absent.
    Map(BucketMap),
}

/// Bucket counts up to this get a direct table (4 bytes per bucket); above it, an open-addressing one. fastText's
/// default of 2 million buckets is 8 MB as a table; a file can claim up to 2^31 buckets, which only the probe
/// table can hold.
const DIRECT_BUCKETS: u32 = 1 << 24;

/// Marks a dropped bucket in a direct table and an empty slot in a probe table. Buckets and rows come from the
/// file's `int32_t`s, which are below 2^31, so no real one is this.
const NONE: u32 = u32::MAX;

/// A map from an n-gram bucket to its row among the kept ones. A model keeps about 200,000 of them, and every
/// n-gram of every text looks one up, so this avoids std's `SipHash`. For the usual bucket counts it is a direct
/// table: one load per n-gram instead of a hash, a probe and a compare, and half the memory of the probe table.
#[derive(Debug)]
pub(crate) enum BucketMap {
    /// The row of every bucket below the model's bucket count, or [`NONE`] for a dropped one.
    Direct(Vec<u32>),
    /// (bucket, row) pairs; a bucket of [`NONE`] marks an empty slot.
    Probed { slots: Vec<(u32, u32)>, mask: usize },
}

impl BucketMap {
    /// The map for `pairs`, where every lookup is below `buckets`. A pair at or above it can never be looked up.
    pub(crate) fn new(pairs: &[(u32, u32)], buckets: u32) -> Self {
        // A direct table only when the kept pairs fill a fair share of it, so a small file that claims many
        // buckets cannot make huh? allocate megabytes for nothing.
        if buckets <= DIRECT_BUCKETS && buckets as usize <= pairs.len().saturating_mul(16).max(1024) {
            let mut rows = vec![NONE; buckets as usize];
            for &(bucket, row) in pairs {
                // A repeated bucket keeps its last row, as the crate's HashMap insert does.
                if let Some(slot) = rows.get_mut(bucket as usize) {
                    *slot = row;
                }
            }
            return BucketMap::Direct(rows);
        }
        let capacity = (pairs.len() * 2).next_power_of_two().max(2);
        let mut slots = vec![(NONE, 0); capacity];
        let mask = capacity - 1;
        for &(bucket, row) in pairs {
            let slot = Self::probe(&slots, mask, bucket);
            slots[slot] = (bucket, row);
        }
        BucketMap::Probed { slots, mask }
    }

    /// The slot holding `bucket`, or the empty slot where it would go.
    #[inline]
    fn probe(slots: &[(u32, u32)], mask: usize, bucket: u32) -> usize {
        let mut slot = bucket.wrapping_mul(0x9E37_79B9) as usize & mask;
        while slots[slot].0 != NONE && slots[slot].0 != bucket {
            slot = (slot + 1) & mask;
        }
        slot
    }

    #[inline]
    fn get(&self, bucket: u32) -> Option<u32> {
        match self {
            BucketMap::Direct(rows) => rows.get(bucket as usize).copied().filter(|&row| row != NONE),
            BucketMap::Probed { slots, mask } => {
                let (key, row) = slots[Self::probe(slots, *mask, bucket)];
                (key == bucket).then_some(row)
            }
        }
    }
}

/// The model settings the dictionary needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    /// The shortest and longest letter n-grams, in characters; no letter n-grams when `maxn` is 0 or less.
    pub(crate) minn: i32,
    pub(crate) maxn: i32,
    /// The number of n-gram buckets; 0 means no n-grams at all.
    pub(crate) bucket: u32,
    /// The longest word n-gram, in tokens; below 2 means none.
    pub(crate) word_ngrams: usize,
}

/// The model's vocabulary and the settings that turn a text into input rows.
#[derive(Debug)]
pub(crate) struct Dictionary {
    /// Every entry's bytes, one after another: words first, then labels.
    bytes: Vec<u8>,
    /// Where each entry ends in `bytes`.
    ends: Vec<usize>,
    /// Open-addressing table from a token's hash to its entry; `u32::MAX` marks an empty slot.
    table: Vec<u32>,
    mask: usize,
    nwords: u32,
    /// The word `</s>`, appended to every text that has a row.
    eos: Option<u32>,
    settings: Settings,
    pruned: Pruned,
}

/// Reusable buffers for one prediction.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    pub(crate) rows: Vec<u32>,
    hashes: Vec<i32>,
    word: Vec<u8>,
}

impl Scratch {
    /// Empties the buffers and gives back memory beyond `keep` items each.
    pub(crate) fn trim(&mut self, keep: usize) {
        self.rows.clear();
        self.rows.shrink_to(keep);
        self.hashes.clear();
        self.hashes.shrink_to(keep);
        self.word.clear();
        self.word.shrink_to(keep);
    }
}

impl Dictionary {
    pub(crate) fn new(entries: &[&[u8]], nwords: u32, settings: Settings, pruned: Pruned) -> Self {
        let mut bytes = Vec::with_capacity(entries.iter().map(|e| e.len()).sum());
        let mut ends = Vec::with_capacity(entries.len());
        for entry in entries {
            bytes.extend_from_slice(entry);
            ends.push(bytes.len());
        }
        let capacity = (entries.len() * 2).next_power_of_two().max(2);
        let mut dictionary = Dictionary {
            bytes,
            ends,
            table: vec![u32::MAX; capacity],
            mask: capacity - 1,
            nwords,
            eos: None,
            settings,
            pruned,
        };
        // The loader refuses more entries than an `i32` counts, so every id fits.
        for (id, entry) in (0u32..).zip(entries) {
            let slot = dictionary.slot(entry, hash(entry));
            // A repeated entry is found under its last index, as in the crate's table.
            dictionary.table[slot] = id;
        }
        // Only a word `</s>` is appended. The crate appends the entry whatever its kind, but a label named
        // `</s>` exists only in a hand-made file, where the crate then reads past its words.
        dictionary.eos = dictionary.find(EOS, hash(EOS)).filter(|&id| id < nwords);
        dictionary
    }

    fn entry(&self, id: u32) -> &[u8] {
        let id = id as usize;
        let start = if id == 0 { 0 } else { self.ends[id - 1] };
        &self.bytes[start..self.ends[id]]
    }

    #[inline]
    fn slot(&self, token: &[u8], h: u32) -> usize {
        let mut slot = h as usize & self.mask;
        while self.table[slot] != u32::MAX && self.entry(self.table[slot]) != token {
            slot = (slot + 1) & self.mask;
        }
        slot
    }

    #[inline]
    fn find(&self, token: &[u8], h: u32) -> Option<u32> {
        let id = self.table[self.slot(token, h)];
        (id != u32::MAX).then_some(id)
    }

    /// Adds the row of n-gram bucket `bucket`, unless the model dropped it. A bucket and a kept row are each
    /// below 2^31, as is `nwords`, so their sum fits.
    #[inline]
    fn push_bucket(&self, rows: &mut Vec<u32>, bucket: u32) {
        match &self.pruned {
            Pruned::No => rows.push(self.nwords + bucket),
            Pruned::All => {}
            Pruned::Map(map) => {
                if let Some(row) = map.get(bucket) {
                    rows.push(self.nwords + row);
                }
            }
        }
    }

    /// The letter n-grams of `token` between `<` and `>`: every run of `minn` to `maxn` characters (UTF-8
    /// sequences, not bytes), except a lone `<` or `>`.
    fn push_char_ngrams(&self, rows: &mut Vec<u32>, token: &[u8], word: &mut Vec<u8>) {
        let Settings { minn, maxn, bucket, .. } = self.settings;
        if maxn <= 0 || bucket == 0 {
            return;
        }
        word.clear();
        word.push(b'<');
        word.extend_from_slice(token);
        word.push(b'>');
        let len = word.len();
        for i in 0..len {
            if is_continuation(word[i]) {
                continue;
            }
            let mut h = FNV_OFFSET;
            let mut j = i;
            let mut n = 1;
            while j < len && n <= maxn {
                h = fnv_step(h, word[j]);
                j += 1;
                while j < len && is_continuation(word[j]) {
                    h = fnv_step(h, word[j]);
                    j += 1;
                }
                if n >= minn && !(n == 1 && (i == 0 || j == len)) {
                    self.push_bucket(rows, h % bucket);
                }
                n += 1;
            }
        }
    }

    /// Word n-grams: for each token, the rolling hash of it and the next `word_ngrams - 1` tokens, over each
    /// token hash sign-extended to 64 bits (fastText keeps them as `int32_t`).
    fn push_word_ngrams(&self, rows: &mut Vec<u32>, hashes: &[i32]) {
        let Settings {
            bucket, word_ngrams, ..
        } = self.settings;
        if bucket == 0 || word_ngrams <= 1 {
            return;
        }
        for i in 0..hashes.len() {
            let mut h = i64::from(hashes[i]).cast_unsigned();
            for &next in &hashes[i + 1..hashes.len().min(i + word_ngrams)] {
                h = h
                    .wrapping_mul(WORD_NGRAM_PRIME)
                    .wrapping_add(i64::from(next).cast_unsigned());
                // The remainder is below `bucket`, a u32, so it always fits.
                if let Ok(b) = u32::try_from(h % u64::from(bucket)) {
                    self.push_bucket(rows, b);
                }
            }
        }
    }

    /// Fills `scratch.rows` with the input rows of `text`, in the crate's order: per token its word row and
    /// letter n-grams, then the word n-grams, then `</s>`. Leaves it empty when the text has no word (only
    /// whitespace, only labels, or only n-grams the model dropped).
    pub(crate) fn rows(&self, text: &[u8], scratch: &mut Scratch) {
        let Scratch { rows, hashes, word } = scratch;
        rows.clear();
        hashes.clear();
        for token in text.split(|&b| is_space(b)).filter(|t| !t.is_empty()) {
            let h = hash(token);
            let id = self.find(token, h);
            let is_word = match id {
                Some(id) => id < self.nwords,
                None => !token.starts_with(LABEL_PREFIX),
            };
            if is_word {
                if let Some(id) = id {
                    rows.push(id);
                }
                // An in-vocabulary word without letter n-grams (maxn <= 0) has only its own row; `</s>` never
                // has n-grams.
                if token != EOS {
                    self.push_char_ngrams(rows, token, word);
                }
                hashes.push(h.cast_signed());
            }
            if token == EOS {
                break;
            }
        }
        self.push_word_ngrams(rows, hashes);
        if !rows.is_empty() {
            rows.extend(self.eos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(words: &[&str], labels: &[&str], settings: Settings, pruned: Pruned) -> Dictionary {
        let entries: Vec<&[u8]> = words.iter().chain(labels).map(|w| w.as_bytes()).collect();
        Dictionary::new(&entries, u32::try_from(words.len()).unwrap(), settings, pruned)
    }

    const NO_NGRAMS: Settings = Settings {
        minn: 0,
        maxn: 0,
        bucket: 100,
        word_ngrams: 1,
    };

    #[test]
    fn hash_reads_bytes_as_signed() {
        // Values from fastText's C++ `Dictionary::hash`.
        assert_eq!(hash(b""), 2_166_136_261);
        assert_eq!(hash(b"a"), 0xE40C_292C);
        // 0xC3 0xA9 is "é": as int8_t each byte is negative, so its high bits are set before the xor.
        let unsigned = [0xC3u8, 0xA9]
            .iter()
            .fold(FNV_OFFSET, |h, &b| (h ^ u32::from(b)).wrapping_mul(FNV_PRIME));
        assert_ne!(hash("é".as_bytes()), unsigned);
        let signed = (((FNV_OFFSET ^ 0xFFFF_FFC3).wrapping_mul(FNV_PRIME)) ^ 0xFFFF_FFA9).wrapping_mul(FNV_PRIME);
        assert_eq!(hash("é".as_bytes()), signed);
    }

    #[test]
    fn tokens_split_on_the_crates_whitespace_only() {
        let d = dictionary(&["a", "b", "</s>"], &["__label__x"], NO_NGRAMS, Pruned::No);
        let mut s = Scratch::default();
        d.rows(b" a\tb\na\x0cb\ra ", &mut s);
        assert_eq!(s.rows, [0, 1, 0, 1, 0, 2]);
        // Vertical tab and NUL are part of a word for the crate, so "a\x0bb" is one unknown word.
        d.rows(b"a\x0bb", &mut s);
        assert_eq!(s.rows, Vec::<u32>::new());
    }

    #[test]
    fn eos_is_appended_and_a_text_stops_at_it() {
        let d = dictionary(&["a", "b", "</s>"], &["__label__x"], NO_NGRAMS, Pruned::No);
        let mut s = Scratch::default();
        d.rows(b"a </s> b", &mut s);
        assert_eq!(s.rows, [0, 2, 2]);
        // Nothing to average: no row at all, not even `</s>`.
        d.rows(b"   ", &mut s);
        assert_eq!(s.rows, Vec::<u32>::new());
        d.rows(b"", &mut s);
        assert_eq!(s.rows, Vec::<u32>::new());
    }

    #[test]
    fn labels_in_the_text_are_left_out() {
        let d = dictionary(&["a", "</s>"], &["__label__x"], NO_NGRAMS, Pruned::No);
        let mut s = Scratch::default();
        d.rows(b"__label__x a __label__unknown", &mut s);
        assert_eq!(s.rows, [0, 1]);
        d.rows(b"__label__x", &mut s);
        assert_eq!(s.rows, Vec::<u32>::new());
    }

    #[test]
    fn char_ngrams_count_characters_and_skip_lone_bounds() {
        let settings = Settings {
            minn: 1,
            maxn: 2,
            bucket: 1_000_003,
            word_ngrams: 1,
        };
        let d = dictionary(&["</s>"], &["__label__x"], settings, Pruned::No);
        let mut s = Scratch::default();
        d.rows("é".as_bytes(), &mut s);
        // "<é>": the n-grams "<é", "é", "é>" (a lone "<" or ">" is skipped), each a whole UTF-8 character.
        let want: Vec<u32> = ["<é", "é", "é>"]
            .iter()
            .map(|g| 1 + hash(g.as_bytes()) % 1_000_003)
            .chain([0])
            .collect();
        assert_eq!(s.rows, want);
    }

    #[test]
    fn a_word_longer_than_maxn_gets_only_maxn_grams() {
        let settings = Settings {
            minn: 3,
            maxn: 3,
            bucket: 1000,
            word_ngrams: 1,
        };
        let d = dictionary(&["</s>"], &["__label__x"], settings, Pruned::No);
        let mut s = Scratch::default();
        d.rows(b"abcdef", &mut s);
        // "<abcdef>" has 8 characters, so 6 trigrams, plus `</s>`.
        assert_eq!(s.rows.len(), 7);
    }

    #[test]
    fn word_ngrams_sign_extend_token_hashes() {
        let settings = Settings {
            minn: 0,
            maxn: 0,
            bucket: 1_000_000,
            word_ngrams: 2,
        };
        let d = dictionary(&["</s>"], &["__label__x"], settings, Pruned::No);
        let mut s = Scratch::default();
        d.rows(b"a b", &mut s);
        let (first, second) = (hash(b"a").cast_signed(), hash(b"b").cast_signed());
        let h = i64::from(first)
            .cast_unsigned()
            .wrapping_mul(WORD_NGRAM_PRIME)
            .wrapping_add(i64::from(second).cast_unsigned());
        assert!(first < 0, "the test needs a hash with the top bit set");
        assert_eq!(s.rows, [1 + u32::try_from(h % 1_000_000).unwrap(), 0]);
    }

    #[test]
    fn pruned_buckets_map_or_drop() {
        let settings = Settings {
            minn: 0,
            maxn: 0,
            bucket: 1_000_000,
            word_ngrams: 2,
        };
        let h = i64::from(hash(b"x").cast_signed())
            .cast_unsigned()
            .wrapping_mul(WORD_NGRAM_PRIME)
            .wrapping_add(i64::from(hash(b"y").cast_signed()).cast_unsigned());
        let bucket = u32::try_from(h % 1_000_000).unwrap();
        let mut s = Scratch::default();
        // The same answers from a direct table and from a probe table (a bucket count above the direct limit).
        for map in [
            BucketMap::new(&[(bucket, 7)], 1_000_000),
            BucketMap::new(&[(bucket, 7)], u32::MAX),
        ] {
            let d = dictionary(&["</s>"], &["__label__x"], settings, Pruned::Map(map));
            d.rows(b"x y", &mut s);
            assert_eq!(s.rows, [8, 0]);
            // "y x" hashes to another bucket, which was dropped: no row is left, so nothing is predicted.
            d.rows(b"y x", &mut s);
            assert_eq!(s.rows, Vec::<u32>::new());
        }
        let d = dictionary(&["</s>"], &["__label__x"], settings, Pruned::All);
        d.rows(b"x y", &mut s);
        assert_eq!(s.rows, Vec::<u32>::new());
    }

    #[test]
    fn bucket_maps_find_kept_buckets_and_refuse_others() {
        for map in [
            BucketMap::new(&[(5, 7), (9, 2)], 100),
            BucketMap::new(&[(5, 7), (9, 2)], 1 << 30),
        ] {
            assert_eq!((map.get(5), map.get(9), map.get(6)), (Some(7), Some(2), None));
            assert_eq!(map.get(200), None);
        }
        assert!(matches!(BucketMap::new(&[(5, 7)], 100), BucketMap::Direct(_)));
        // A file that claims 2^24 buckets but keeps one gets the small probe table.
        assert!(matches!(BucketMap::new(&[(5, 7)], 1 << 24), BucketMap::Probed { .. }));
    }
}
