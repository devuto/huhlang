//! How often each of huh?'s optional layers ran, per thread, for the tests that show a layer turned off costs
//! nothing: it is not computed, not only left out of the answer.

use std::cell::Cell;

thread_local! {
    /// The line rule's scoring of a message's lines.
    pub static LINE_RULE: Cell<usize> = const { Cell::new(0) };
    /// Naming a code span's programming language.
    pub static CODE_LANGUAGE: Cell<usize> = const { Cell::new(0) };
    /// Reading a code span's comments, strings and names.
    pub static CODE_TEXT: Cell<usize> = const { Cell::new(0) };
    /// Looking for chat markers in a text.
    pub static MARKERS: Cell<usize> = const { Cell::new(0) };
}

/// Counts one run of a layer.
pub fn count(layer: &'static std::thread::LocalKey<Cell<usize>>) {
    layer.with(|n| n.set(n.get() + 1));
}

/// The runs of a layer so far on this thread.
pub fn of(layer: &'static std::thread::LocalKey<Cell<usize>>) -> usize {
    layer.with(Cell::get)
}
