//! Custom `Pattern` implementations can return arbitrary indices, so they must
//! only ever cause a panic, never undefined behaviour.

use cow_utils::{CowUtils, Pattern};
use std::borrow::Cow;

/// A pattern that returns given matches regardless of the input string.
struct Matches<'s>(&'s [(usize, &'s str)]);

impl<'s> Pattern<'s> for Matches<'s> {
    type MatchIndices = std::iter::Copied<std::slice::Iter<'s, (usize, &'s str)>>;

    fn match_indices_in(self, _s: &'s str) -> Self::MatchIndices {
        self.0.iter().copied()
    }
}

#[test]
fn valid_matches() {
    assert_eq!(
        "abcd".cow_replace(Matches(&[(1, "b"), (2, "c")]), "x"),
        "axxd"
    );
    assert_eq!(
        "abcd".cow_replacen(Matches(&[(1, "b"), (2, "c")]), "x", 1),
        "axcd"
    );
    assert!(matches!(
        "abcd".cow_replace(Matches(&[(0, "a")]), ""),
        Cow::Borrowed("bcd")
    ));
}

#[test]
#[should_panic]
fn start_out_of_bounds() {
    let _ = "abc".cow_replace(Matches(&[(4, "x")]), "z");
}

#[test]
#[should_panic]
fn end_out_of_bounds() {
    let _ = "abc".cow_replace(Matches(&[(2, "xx")]), "z");
}

#[test]
#[should_panic]
fn overlapping() {
    let _ = "abcd".cow_replace(Matches(&[(1, "bc"), (2, "c")]), "z");
}

#[test]
#[should_panic]
fn out_of_order() {
    let _ = "abcd".cow_replacen(Matches(&[(2, "c"), (0, "a")]), "z", 2);
}

#[test]
#[should_panic]
fn start_not_on_char_boundary() {
    let _ = "ὀδ".cow_replace(Matches(&[(1, "")]), "z");
}

#[test]
#[should_panic]
fn end_not_on_char_boundary() {
    let _ = "ὀδ".cow_replace(Matches(&[(0, "x")]), "z");
}

#[test]
#[should_panic]
fn end_overflow() {
    let _ = "abc".cow_replace(Matches(&[(usize::MAX, "x")]), "z");
}
