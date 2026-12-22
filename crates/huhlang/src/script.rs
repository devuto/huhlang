//! Which writing system a character belongs to, and how many characters of a text are in each. The writing
//! systems and their names are franc's (`data/scripts.json`).

use crate::tables::{ASCII_MASKS, RANGES, SCRIPTS};

/// The number of writing systems.
pub(crate) const COUNT: usize = SCRIPTS.len();

/// The writing systems `c` belongs to, one bit per entry of `SCRIPTS`. Most characters belong to one. Han
/// characters belong to `cmn` and `jpn`, as franc counts them.
pub(crate) fn mask(c: char) -> u64 {
    let code = c as u32;
    if code < 128 {
        return ASCII_MASKS[code as usize];
    }
    match RANGES.binary_search_by(|&(lo, hi, _)| {
        if hi < code {
            std::cmp::Ordering::Less
        } else if lo > code {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }) {
        Ok(index) => RANGES[index].2,
        Err(_) => 0,
    }
}

/// Adds each character of `text` to the count of every writing system it belongs to.
pub(crate) fn count_into(text: &str, counts: &mut [u32; COUNT]) {
    for c in text.chars() {
        let mut bits = mask(c);
        while bits != 0 {
            counts[bits.trailing_zeros() as usize] += 1;
            bits &= bits - 1;
        }
    }
}

/// How many characters of a text belong to one writing system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptCount {
    /// The writing system's name: a script (`Latin`, `Cyrillic`) or, where a script is one language,
    /// that language's code (`kor`, `ell`).
    pub script: &'static str,
    /// How many characters of the text are in it.
    pub characters: usize,
}

/// The writing systems the characters of `text` belong to, most characters first, ties in `data/scripts.json`'s
/// order. Unlike a language guess this is exact on any length of text: one Cyrillic word in an English sentence
/// counts.
/// Characters in no writing system (digits, punctuation, spaces, emoji) are not counted.
///
/// ```
/// let counts = huhlang::script_counts("Hello, мир");
/// assert_eq!(counts[0].script, "Latin");
/// assert_eq!(counts[0].characters, 5);
/// assert_eq!(counts[1].script, "Cyrillic");
/// ```
#[must_use]
pub fn script_counts(text: &str) -> Vec<ScriptCount> {
    let mut counts = [0u32; COUNT];
    count_into(text, &mut counts);
    let mut found: Vec<ScriptCount> = counts
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(index, n)| ScriptCount {
            script: SCRIPTS[index],
            characters: *n as usize,
        })
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.characters));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_of(c: char) -> Vec<&'static str> {
        let bits = mask(c);
        (0..COUNT)
            .filter(|i| bits & (1 << i) != 0)
            .map(|i| SCRIPTS[i])
            .collect()
    }

    #[test]
    fn characters_map_to_writing_systems() {
        assert_eq!(name_of('a'), ["Latin"]);
        assert_eq!(name_of('é'), ["Latin"]);
        assert_eq!(name_of('ж'), ["Cyrillic"]);
        assert_eq!(name_of('한'), ["kor"]);
        // franc counts Han characters for Japanese as well as for Chinese.
        assert_eq!(name_of('中'), ["cmn", "jpn"]);
        assert_eq!(name_of('こ'), ["jpn"]);
        assert_eq!(name_of('1'), Vec::<&str>::new());
        assert_eq!(name_of('🦊'), Vec::<&str>::new());
    }

    #[test]
    fn counts_name_each_system_once_and_sort_by_size() {
        let counts = script_counts("ab жзи မန");
        assert_eq!(
            counts[0],
            ScriptCount {
                script: "Cyrillic",
                characters: 3
            }
        );
        assert!(counts.iter().any(|c| c.script == "Myanmar"));
        assert!(counts.iter().all(|c| c.script != "mya"));
    }
}
