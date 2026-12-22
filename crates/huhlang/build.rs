//! Compiles the writing systems of `data/scripts.json` into static tables for the letter census
//! (`script_counts`), so nothing is loaded or parsed when it starts.
//!
//! `data/scripts.json` lists each writing system with its code point ranges: a script (`Latin`) or, where a script
//! is one language, that language's code (`kor`), as franc 7.2.0 (franc-all) names them.

use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::Value;

fn main() {
    let path = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"))
        .join("data/scripts.json");
    println!("cargo::rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let scripts: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));

    // Writing systems, in the file's order; a bit each in the per-code-point masks.
    let script_list: Vec<(&str, &Vec<Value>)> = arr(&scripts)
        .iter()
        .map(|e| (e[0].as_str().expect("script name"), arr(&e[1])))
        .collect();
    let names: Vec<&str> = script_list.iter().map(|(name, _)| *name).collect();
    assert!(names.len() <= 64, "a code point mask holds 64 writing systems");

    let mut out = String::new();
    writeln!(out, "pub(crate) const SCRIPTS: [&str; {}] = {names:?};", names.len()).unwrap();

    // Code point ranges with the mask of writing systems each belongs to, disjoint and sorted.
    let mut bounds: Vec<u32> = Vec::new();
    for (_, ranges) in &script_list {
        for range in *ranges {
            bounds.push(u32_of(&range[0]));
            bounds.push(u32_of(&range[1]) + 1);
        }
    }
    bounds.sort_unstable();
    bounds.dedup();
    // Every range boundary is in `bounds`, so each window lies wholly inside or outside each source range.
    let mut ranges: Vec<(u32, u32, u64)> = Vec::new();
    for pair in bounds.windows(2) {
        let (lo, hi) = (pair[0], pair[1] - 1);
        let mut mask = 0u64;
        for (index, (_, list)) in script_list.iter().enumerate() {
            if list.iter().any(|r| u32_of(&r[0]) <= lo && hi <= u32_of(&r[1])) {
                mask |= 1 << index;
            }
        }
        if mask == 0 {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if last.1 + 1 == lo && last.2 == mask => last.1 = hi,
            _ => ranges.push((lo, hi, mask)),
        }
    }
    let ascii: Vec<u64> = (0..128u32)
        .map(|c| ranges.iter().find(|r| r.0 <= c && c <= r.1).map_or(0, |r| r.2))
        .collect();
    writeln!(out, "pub(crate) const ASCII_MASKS: [u64; 128] = {ascii:?};").unwrap();
    writeln!(
        out,
        "pub(crate) const RANGES: [(u32, u32, u64); {}] = {ranges:?};",
        ranges.len()
    )
    .unwrap();

    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("tables.rs");
    std::fs::write(dest, out).expect("write tables.rs");
}

fn arr(value: &Value) -> &Vec<Value> {
    value.as_array().expect("a JSON array")
}

fn u32_of(value: &Value) -> u32 {
    u32::try_from(value.as_u64().expect("a code point")).expect("code point fits u32")
}
