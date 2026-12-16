//! Where, in a text a form changed, the character written starts whose form holds the value's
//! character at an index: the last code point boundary whose prefix's form is a prefix of the
//! value that stops at or before the index. A form puts a text in order in segments that are put
//! in order apart, so such a boundary ends a segment; between two is a run the form composes or
//! reorders as one, which is answered by its start, and a character the form deletes is passed
//! over.
//!
//! The boundaries are bisected by the length of their prefix's form, so that a text of n code
//! points is put in its form O(log n) times and not n: the scan of every prefix takes most of a
//! second over the longest text in `NfkcCasefold`, and a refusal is something anyone who sends a
//! name can ask for. Two properties of the forms make the bisection exact, and the tests hold both
//! over every form:
//!
//! - a boundary whose prefix's form is the value's ends a segment, so the form of every longer
//!   prefix begins with it; and
//! - a prefix's form is never more than [`SHRINK`] bytes longer than the form of a longer prefix
//!   that is the value's.
//!
//! The length is not monotone: `L` and U+0304 are two characters in NFC, and with U+0323 after them
//! one, U+1E38, U+0323 being reordered before U+0304 and each composing. So a bisection that stops
//! at a boundary whose prefix's form is too long has proved only the boundaries [`SHRINK`] bytes
//! further on not to be the answer.

use alloc::vec::Vec;

use crate::normalization::Normalization;

/// The most a prefix's form shrinks once more of the text is read, in bytes: the tests measure it
/// over every form. Four leaves room for a chain of compositions that wait on a mark reordered
/// before another.
pub(crate) const SHRINK: usize = 4;

/// The length of a prefix's form that is not yet measured.
const UNMEASURED: usize = usize::MAX;

/// The byte of `text` where the character written starts whose form, in `form`, is `value`'s at
/// byte `value_index`. A byte of `text` that no character starts is never the answer.
pub(crate) fn written_index(
    text: &str,
    form: Normalization,
    value: &str,
    value_index: usize,
) -> usize {
    Written::new(text, form, value).last(value_index)
}

struct Written<'a> {
    text: &'a str,
    form: Normalization,
    value: &'a str,
    /// The code point boundaries of the text, from 0 to its length.
    at: Vec<usize>,
    /// The length of each boundary's prefix's form, or `UNMEASURED`.
    length: Vec<usize>,
    /// How much of each boundary's prefix's form is the value's, from its start.
    agree: Vec<usize>,
}

impl<'a> Written<'a> {
    fn new(text: &'a str, form: Normalization, value: &'a str) -> Self {
        let mut at: Vec<usize> = Vec::with_capacity(text.len() + 1);
        at.push(0);
        at.extend(text.char_indices().skip(1).map(|(index, _)| index));
        if !text.is_empty() {
            at.push(text.len());
        }
        let mut length = alloc::vec![UNMEASURED; at.len()];
        length[0] = 0;
        let agree = alloc::vec![0; at.len()];
        Written {
            text,
            form,
            value,
            at,
            length,
            agree,
        }
    }

    /// Each round bisects the boundaries below `below` for the last whose prefix's form is short
    /// enough to be the answer, and judges it. Where its form is not the value's, the answer's form
    /// is a prefix of its own, which bounds the answer's length by how much of it agrees. Every
    /// round lowers `below`, and the first boundary, whose form is empty, is always one.
    fn last(&mut self, value_index: usize) -> usize {
        let mut below = self.at.len();
        let mut most = value_index;
        // A boundary that is the value's, with a form no longer than `most`: the answer is no
        // earlier.
        let mut known = 0;
        loop {
            let mut lo = known;
            let mut hi = below;
            while hi - lo > 1 {
                let mid = (lo + hi) >> 1;
                if self.measured(mid) > most + SHRINK {
                    hi = mid;
                } else {
                    lo = mid;
                    if self.length[mid] <= most && self.agree[mid] == self.length[mid] {
                        known = mid;
                    }
                }
            }
            self.measured(lo);
            if self.agree[lo] == self.length[lo] {
                if self.length[lo] <= most {
                    return self.at[lo];
                }
            } else {
                most = most.min(self.agree[lo]);
                if self.length[known] > most {
                    known = 0;
                }
            }
            below = lo;
        }
    }

    /// The length of boundary `k`'s prefix's form, putting the prefix in it the first time it is
    /// asked.
    fn measured(&mut self, k: usize) -> usize {
        if self.length[k] == UNMEASURED {
            let prefix = self.form.apply(&self.text[..self.at[k]]);
            let shared = prefix
                .bytes()
                .zip(self.value.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            self.length[k] = prefix.len();
            self.agree[k] = shared;
        }
        self.length[k]
    }
}

#[cfg(test)]
mod tests {
    use super::SHRINK;

    /// `tests/written_index.rs` measures the shrink of every form against this figure, which it
    /// holds as its own: the two are one.
    #[test]
    fn the_shrink_is_the_figure_the_tests_measure_against() {
        assert_eq!(SHRINK, 4);
    }
}
