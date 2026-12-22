//! The static tables `build.rs` generates from `data/scripts.json`.

/// Lints are off inside the generated arrays: a stricter lint set (such as `clippy::pedantic`'s
/// `unreadable_literal`) would report every number.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction,
    reason = "generated arrays of numbers; a stricter lint set would report every literal"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/tables.rs"));
}

pub(crate) use generated::{ASCII_MASKS, RANGES, SCRIPTS};
