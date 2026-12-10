// Disable no_std in doctests on stable Rust.
// See https://github.com/RReverser/cow-utils-rs/pull/1#issuecomment-586973518.
#![cfg_attr(any(not(doctest), feature = "nightly"), no_std)]
#![cfg_attr(feature = "nightly", feature(pattern))]

extern crate alloc as std;

use core::ops::Range;
use std::{borrow::Cow, string::String};
use wide::{u8x32, AlignTo};

/// This trait is a shim for the required functionality
/// normally provided directly by [`std::str::pattern::Pattern`]
/// (which is currently unstable).
///
/// On stable Rust it's implemented on the same standard types as
/// [`std::str::pattern::Pattern`], but on nightly you can enable
/// a `"nightly"` feature and any custom types implementing
/// [`std::str::pattern::Pattern`] will be supported as well.
///
/// Custom implementations of this trait are allowed, too. Indices they
/// return are validated, so, just like with [`str::replace`], a buggy
/// implementation can cause a panic but not undefined behaviour.
pub trait Pattern<'s> {
    /// This will always be [`std::str::MatchIndices<'s,
    /// Self>`](std::str::MatchIndices) but we can't spell it out because it
    /// requires `Self: `[`std::str::pattern::Pattern`] and that trait bound is
    /// currently unstable and can't be written in a stable Rust.
    type MatchIndices: Iterator<Item = (usize, &'s str)>;

    /// A wrapper for [`&str::match_indices`] with a given pattern.
    fn match_indices_in(self, s: &'s str) -> Self::MatchIndices;

    /// Implementation detail of [`CowUtils::cow_replace`] and
    /// [`CowUtils::cow_replacen`], not meant to be called or overridden.
    ///
    /// Slices `s` between matches. The default implementation validates
    /// `range`, as custom implementations of [`Pattern::match_indices_in`]
    /// might return invalid indices. Implementations in this crate override it
    /// to skip the checks when the indices are guaranteed to be valid.
    ///
    /// # Safety
    ///
    /// `range` must span from the end of one match returned by
    /// `Self::match_indices_in(s)` (or `0`) to the start of the next one (or
    /// `s.len()`).
    #[doc(hidden)]
    unsafe fn __slice(s: &'s str, range: Range<usize>) -> &'s str
    where
        Self: Sized,
    {
        &s[range]
    }
}

macro_rules! impl_pattern {
	($ty:ty $(where $($bound:tt)*)?) => {
		impl<'s $(, $($bound)*)?> Pattern<'s> for $ty {
			type MatchIndices = std::str::MatchIndices<'s, Self>;

			fn match_indices_in(self, s: &'s str) -> Self::MatchIndices {
				s.match_indices(self)
			}

			unsafe fn __slice(s: &'s str, range: Range<usize>) -> &'s str {
				// Safety: `range` lies between matches returned by
				// `str::match_indices`, which is backed by a
				// `std::str::pattern::Searcher`, an `unsafe trait` that guarantees
				// returned matches are in order, non-overlapping and lie on char
				// boundaries of `s`. `str::replace` relies on the same guarantee.
				unsafe { s.get_unchecked(range) }
			}
		}
	};
}

#[cfg(not(feature = "nightly"))]
const _: () = {
    impl_pattern!(char);
    impl_pattern!(&str);
    impl_pattern!(&String);
    impl_pattern!(&[char]);
    impl_pattern!(&&str);
    impl_pattern!(F where F: FnMut(char) -> bool);
};

#[cfg(feature = "nightly")]
impl_pattern!(P where P: std::str::pattern::Pattern);

/// Some [`str`] methods perform destructive transformations and so
/// return [`String`] even when no modification is necessary.
///
/// This helper trait provides drop-in variants of such methods, but
/// instead avoids allocations when no modification is necessary.
///
/// For now only implemented for [`&str`](str) and returns
/// [`Cow<str>`](std::borrow::Cow), but in the future might be extended
/// to other types.
pub trait CowUtils<'s> {
    type Output;

    /// Replaces all matches of a pattern with another string.
    fn cow_replace(self, pattern: impl Pattern<'s>, to: &str) -> Self::Output;
    /// Replaces first N matches of a pattern with another string.
    fn cow_replacen(self, from: impl Pattern<'s>, to: &str, count: usize) -> Self::Output;
    /// Returns a copy of this string where each character is mapped to its
    /// ASCII lower case equivalent.
    fn cow_to_ascii_lowercase(self) -> Self::Output;
    /// Returns the lowercase equivalent of this string slice.
    fn cow_to_lowercase(self) -> Self::Output;
    /// Returns a copy of this string where each character is mapped to its
    /// ASCII upper case equivalent.
    fn cow_to_ascii_uppercase(self) -> Self::Output;
    /// Returns the uppercase equivalent of this string slice.
    fn cow_to_uppercase(self) -> Self::Output;
}

/// Replaces first `count` (or all, if `None`) matches of `pattern` in `src`
/// with `to`.
fn cow_replace<'s, P: Pattern<'s>>(
    src: &'s str,
    pattern: P,
    to: &str,
    count: Option<usize>,
) -> Cow<'s, str> {
    fn replace_matches<'s, P: Pattern<'s>, I: Iterator<Item = (usize, &'s str)>>(
        src: &'s str,
        match_indices: I,
        to: &str,
    ) -> Cow<'s, str> {
        let mut result = Cow::default();
        let mut last_end = 0;
        for (index, matched) in match_indices {
            // Safety: the range spans from the end of the previous match (or
            // `0`) to the start of this one.
            result += unsafe { P::__slice(src, last_end..index) };
            if !to.is_empty() {
                result.to_mut().push_str(to);
            }
            last_end = index + matched.len();
        }
        // Safety: the range spans from the end of the last match (or `0`) to
        // `src.len()`.
        result += unsafe { P::__slice(src, last_end..src.len()) };
        result
    }

    let match_indices = pattern.match_indices_in(src);
    match count {
        Some(count) => replace_matches::<P, _>(src, match_indices.take(count), to),
        None => replace_matches::<P, _>(src, match_indices, to),
    }
}

impl<'s> CowUtils<'s> for &'s str {
    type Output = Cow<'s, str>;

    /// This is similar to [`str::replace`](https://doc.rust-lang.org/std/primitive.str.html#method.replace), but returns
    /// a slice of the original string when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("abc".cow_replace("def", "ghi"), Cow::Borrowed("abc"));
    /// assert_matches!("$$str$$".cow_replace("$", ""), Cow::Borrowed("str"));
    /// assert_matches!("aaaaa".cow_replace("a", ""), Cow::Borrowed(""));
    /// assert_matches!("abc".cow_replace("b", "d"), Cow::Owned(s) if s == "adc");
    /// assert_matches!("$a$b$".cow_replace("$", ""), Cow::Owned(s) if s == "ab");
    /// ```
    fn cow_replace(self, pattern: impl Pattern<'s>, to: &str) -> Self::Output {
        cow_replace(self, pattern, to, None)
    }

    /// This is similar to [`str::replacen`](https://doc.rust-lang.org/std/primitive.str.html#method.replacen), but returns
    /// a slice of the original string when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("abc".cow_replacen("def", "ghi", 10), Cow::Borrowed("abc"));
    /// assert_matches!("$$str$$".cow_replacen("$", "", 2), Cow::Borrowed("str$$"));
    /// assert_matches!("$a$b$".cow_replacen("$", "", 1), Cow::Borrowed("a$b$"));
    /// assert_matches!("aaaaa".cow_replacen("a", "", 10), Cow::Borrowed(""));
    /// assert_matches!("aaaaa".cow_replacen("a", "b", 0), Cow::Borrowed("aaaaa"));
    /// assert_matches!("abc".cow_replacen("b", "d", 1), Cow::Owned(s) if s == "adc");
    /// ```
    fn cow_replacen(self, pattern: impl Pattern<'s>, to: &str, count: usize) -> Self::Output {
        cow_replace(self, pattern, to, Some(count))
    }

    /// This is similar to [`str::to_ascii_lowercase`](https://doc.rust-lang.org/std/primitive.str.html#method.to_ascii_lowercase), but returns
    /// original slice when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("abcd123".cow_to_ascii_lowercase(), Cow::Borrowed("abcd123"));
    /// assert_matches!("ὀδυσσεύς".cow_to_ascii_lowercase(), Cow::Borrowed("ὀδυσσεύς"));
    /// assert_matches!("ὈΔΥΣΣΕΎΣ".cow_to_ascii_lowercase(), Cow::Borrowed("ὈΔΥΣΣΕΎΣ"));
    /// assert_matches!("AbCd".cow_to_ascii_lowercase(), Cow::Owned(s) if s == "abcd");
    /// ```
    fn cow_to_ascii_lowercase(self) -> Self::Output {
        match first_change(self, b'A', |_| false) {
            Some((before, _)) => Cow::Owned(convert_after(self, before, str::make_ascii_lowercase)),
            None => Cow::Borrowed(self),
        }
    }

    /// This is similar to [`str::to_lowercase`](https://doc.rust-lang.org/std/primitive.str.html#method.to_lowercase), but returns
    /// original slice when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("abcd123".cow_to_lowercase(), Cow::Borrowed("abcd123"));
    /// assert_matches!("ὀδυσσεύς".cow_to_lowercase(), Cow::Borrowed("ὀδυσσεύς"));
    /// assert_matches!("ὈΔΥΣΣΕΎΣ".cow_to_lowercase(), Cow::Owned(s) if s == "ὀδυσσεύς");
    /// assert_matches!("AbCd".cow_to_lowercase(), Cow::Owned(s) if s == "abcd");
    /// assert_matches!("ᾈ".cow_to_lowercase(), Cow::Owned(s) if s == "ᾀ");
    /// ```
    fn cow_to_lowercase(self) -> Self::Output {
        // Converting only the part after the first change was slower in
        // benchmarks than letting `str::to_lowercase` rescan all of it, and
        // `str::to_lowercase` needs the part before a Σ to tell whether it
        // ends a word anyway.
        match first_change(self, b'A', changes_when_lowercased) {
            Some(_) => Cow::Owned(self.to_lowercase()),
            None => Cow::Borrowed(self),
        }
    }

    /// This is similar to [`str::to_ascii_uppercase`](https://doc.rust-lang.org/std/primitive.str.html#method.to_ascii_uppercase), but returns
    /// original slice when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("ABCD123".cow_to_ascii_uppercase(), Cow::Borrowed("ABCD123"));
    /// assert_matches!("ὈΔΥΣΣΕΎΣ".cow_to_ascii_uppercase(), Cow::Borrowed("ὈΔΥΣΣΕΎΣ"));
    /// assert_matches!("ὀδυσσεύς".cow_to_ascii_uppercase(), Cow::Borrowed("ὀδυσσεύς"));
    /// assert_matches!("AbCd".cow_to_ascii_uppercase(), Cow::Owned(s) if s == "ABCD");
    /// ```
    fn cow_to_ascii_uppercase(self) -> Self::Output {
        match first_change(self, b'a', |_| false) {
            Some((before, _)) => Cow::Owned(convert_after(self, before, str::make_ascii_uppercase)),
            None => Cow::Borrowed(self),
        }
    }

    /// This is similar to [`str::to_uppercase`](https://doc.rust-lang.org/std/primitive.str.html#method.to_uppercase), but returns
    /// original slice when possible:
    /// ```
    /// # use cow_utils::CowUtils;
    /// # use assert_matches::assert_matches;
    /// # use std::borrow::Cow;
    /// assert_matches!("ABCD123".cow_to_uppercase(), Cow::Borrowed("ABCD123"));
    /// assert_matches!("ὈΔΥΣΣΕΎΣ".cow_to_uppercase(), Cow::Borrowed("ὈΔΥΣΣΕΎΣ"));
    /// assert_matches!("ὀδυσσεύς".cow_to_uppercase(), Cow::Owned(s) if s == "ὈΔΥΣΣΕΎΣ");
    /// assert_matches!("AbCd".cow_to_uppercase(), Cow::Owned(s) if s == "ABCD");
    /// assert_matches!("ᾈ".cow_to_uppercase(), Cow::Owned(s) if s == "ἈΙ");
    /// ```
    fn cow_to_uppercase(self) -> Self::Output {
        // Converting only the part after the first change was slower in
        // benchmarks than letting `str::to_uppercase` rescan all of it.
        match first_change(self, b'a', changes_when_uppercased) {
            Some(_) => Cow::Owned(self.to_uppercase()),
            None => Cow::Borrowed(self),
        }
    }
}

/// Copies `s` and converts the copy in place after `before`, a prefix of `s`
/// that needs no changes.
fn convert_after(s: &str, before: &str, convert: impl Fn(&mut str)) -> String {
    let mut output = String::from(s);
    convert(&mut output[before.len()..]);
    output
}

/// Splits `s` before the first char that a case mapping would change.
///
/// The ASCII chars it changes are the 26 letters from `first_ascii`, and
/// `changes` checks the non-ASCII ones.
fn first_change(s: &str, first_ascii: u8, changes: impl Fn(char) -> bool) -> Option<(&str, &str)> {
    // Checks a 32-byte block (one AVX2 register) starting at byte `start`
    // of `s`, with one branch for the common case where all bytes are ASCII
    // and unchanged.
    let check_block = |start: usize, block: u8x32| {
        // Lanes with changing ASCII letters are all ones, and those with
        // non-ASCII bytes have the top bit set, so check top bits of both.
        let ascii_changes = (block - u8x32::splat(first_ascii)).simd_lt(26);
        if !(ascii_changes | block).any() {
            return None;
        }
        let ascii_changes = ascii_changes.to_bitmask();
        // Check each non-ASCII char at its UTF-8 lead byte, but only those
        // before the first changing ASCII char.
        let mut lead_bytes = block.simd_gt(0xBF).to_bitmask();
        if ascii_changes != 0 {
            lead_bytes &= (1 << ascii_changes.trailing_zeros()) - 1;
        }
        while lead_bytes != 0 {
            let split = s.split_at_checked(start + lead_bytes.trailing_zeros() as usize);
            if let Some((_, after)) = split {
                if after.chars().next().is_some_and(&changes) {
                    return split;
                }
            }
            // Clear the lowest set bit.
            lead_bytes &= lead_bytes - 1;
        }
        if ascii_changes != 0 {
            return s.split_at_checked(start + ascii_changes.trailing_zeros() as usize);
        }
        None
    };
    // Pads bytes before and after the aligned blocks with zeros, which are
    // ASCII and unchanged.
    let padded = |bytes: &[u8]| {
        let mut block = [0; 32];
        for (to, from) in block.iter_mut().zip(bytes) {
            *to = *from;
        }
        u8x32::from(block)
    };
    let (head, blocks, tail) = u8x32::simd_align_to(s.as_bytes());
    let tail_start = s.len() - tail.len();
    check_block(0, padded(head))
        .or_else(|| {
            blocks
                .iter()
                .enumerate()
                .find_map(|(i, &block)| check_block(head.len() + i * 32, block))
        })
        .or_else(|| check_block(tail_start, padded(tail)))
}

fn changes_when_lowercased(c: char) -> bool {
    !core::iter::once(c).eq(c.to_lowercase())
}

fn changes_when_uppercased(c: char) -> bool {
    !core::iter::once(c).eq(c.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::CowUtils;
    use proptest::prelude::*;
    use std::{borrow::Cow, string::String};

    /// Strings of a few hundred bytes, mostly of ASCII that no case mapping
    /// changes, so that many 32-byte blocks need no closer look, with some
    /// ASCII, Latin and Greek letters of either case (including Σ, whose
    /// lowercase depends on the chars around it) and other chars in between.
    fn text() -> impl Strategy<Value = String> {
        let c = prop_oneof![
            200 => prop::char::range(' ', '@'),
            3 => prop::char::range('a', 'z'),
            3 => prop::char::range('A', 'Z'),
            2 => prop::char::range('À', 'ɏ'),
            2 => prop::char::range('Α', 'ω'),
            1 => any::<char>(),
        ];
        prop::collection::vec(c, 0..300).prop_map(|chars| chars.into_iter().collect())
    }

    /// Checks a `cow_` method against its `str` counterpart: same result,
    /// borrowed exactly when nothing changes.
    fn check(s: &str, cow: Cow<str>, expected: String) -> Result<(), TestCaseError> {
        prop_assert_eq!(matches!(cow, Cow::Borrowed(_)), expected == s);
        prop_assert_eq!(cow, expected);
        Ok(())
    }

    proptest! {
        #[test]
        fn matches_std(s in text(), start in 0usize..32) {
            // Also start within the string, for every block alignment.
            for s in core::iter::once(&s[..]).chain(s.get(start..)) {
                check(s, s.cow_to_lowercase(), s.to_lowercase())?;
                check(s, s.cow_to_uppercase(), s.to_uppercase())?;
                check(s, s.cow_to_ascii_lowercase(), s.to_ascii_lowercase())?;
                check(s, s.cow_to_ascii_uppercase(), s.to_ascii_uppercase())?;
            }
        }
    }
}
