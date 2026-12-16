//! A parser of identifiers: made once from a profile and the lengths it admits, and then reading
//! a text in one call. It puts the text in the profile's form, judges what that makes, and answers
//! it: the identifier.

use alloc::borrow::Cow;

use ltr8_unicode_units::{
    is_longer_than_code_points, is_longer_than_code_points_bytes, is_shorter_than_code_points,
    utf8_index,
};

use crate::error::{Constraint, IdentifierParserError, Limit, ParserBuildError, Rule};
use crate::profile::IdentifierProfile;
use crate::properties::{general_category, is_default_ignorable};
use crate::tables::GeneralCategory;
use crate::written::written_index;

/// The greatest `max_length` a parser can be made with, in code points: eight times the default.
const UPPER_BOUND: usize = 2048;

/// The input ceiling, in code points of the text as it is given, before its form: no option sets
/// or moves it, and it is no multiple of `max_length`.
const INPUT_CEILING: usize = 8192;

/// The most marks in a row that a text may hold, counted as it is written. UAX #15's Stream-Safe
/// Text Format has the same figure, and it bounds what the form's reordering costs.
const MARKS_IN_A_ROW: usize = 30;

/// The `max_length` of a parser that has none set.
const DEFAULT_MAX_LENGTH: usize = 256;

/// What a parser is made with: a profile, and a least and a greatest length in code points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentifierParserBuilder {
    profile: IdentifierProfile,
    min_length: usize,
    max_length: usize,
}

impl IdentifierParserBuilder {
    /// The least length of the value, after the form, in code points: 0 by default, which is every
    /// length.
    #[must_use]
    pub fn min_length(mut self, code_points: usize) -> Self {
        self.min_length = code_points;
        self
    }

    /// The greatest length of the value, after the form, in code points: 256 by default, and 2,048
    /// at most. There is no figure that says there is no limit.
    #[must_use]
    pub fn max_length(mut self, code_points: usize) -> Self {
        self.max_length = code_points;
        self
    }

    /// The parser.
    ///
    /// # Errors
    ///
    /// [`ParserBuildError`], where `max_length` is below 1 or above 2,048, or where `min_length` is
    /// above `max_length`, set or by default.
    pub fn build(self) -> Result<IdentifierParser, ParserBuildError> {
        if self.max_length < 1 || self.max_length > UPPER_BOUND {
            return Err(ParserBuildError::MaxLengthOutOfRange);
        }
        if self.min_length > self.max_length {
            return Err(ParserBuildError::MinLengthAboveMaxLength);
        }
        Ok(IdentifierParser {
            profile: self.profile,
            min_length: self.min_length,
            max_length: self.max_length,
        })
    }
}

/// Reads a text to the identifier it is, or refuses it.
///
/// A text is judged in this order, and is refused for the first thing that refuses it:
///
/// 1. The text's length in code points against the input ceiling of 8,192, before anything else is
///    asked of it. A text over it is a [`Limit`], and no option moves it. Each maximal subpart of
///    octets that are no UTF-8 counts one (section 3.9 of the Unicode Standard).
///    ltr8-unicode-units reads no octet of a text that its size settles, and no more of another
///    than the count needs.
/// 2. A byte that is part of no UTF-8 character, the first of them.
/// 3. More than 30 marks in a row, counted in the text as it is written. It is a [`Limit`] too, no
///    option moves it and no form, and it holds under `None` and `AsciiCasefold` as under the rest.
/// 4. The text is put in the profile's form, once. Nothing is refused here.
/// 5. The value's length in code points against `min_length`, then against `max_length`.
/// 6. The value is judged as [`IdentifierProfile::violation`] judges a text, from the left.
///
/// A text that reads is not always an identifier as it stands: `violation` refuses `É` in two code
/// points under a profile in NFC, and a parser of that profile reads it. A caller that compares or
/// keeps a name keeps the value.
///
/// A parser is immutable and keeps nothing of what it read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IdentifierParser {
    profile: IdentifierProfile,
    min_length: usize,
    max_length: usize,
}

impl IdentifierParser {
    /// A builder of a parser of the profile, with the default lengths.
    #[must_use]
    pub fn builder(profile: IdentifierProfile) -> IdentifierParserBuilder {
        IdentifierParserBuilder {
            profile,
            min_length: 0,
            max_length: DEFAULT_MAX_LENGTH,
        }
    }

    /// The profile the parser reads.
    #[must_use]
    pub fn profile(&self) -> &IdentifierProfile {
        &self.profile
    }

    /// The least length of the value, after the form, in code points.
    #[must_use]
    pub fn min_length(&self) -> usize {
        self.min_length
    }

    /// The greatest length of the value, after the form, in code points.
    #[must_use]
    pub fn max_length(&self) -> usize {
        self.max_length
    }

    /// The identifier the text is: what the profile's form makes of it, which is the text itself,
    /// borrowed, where it is in the form already.
    ///
    /// The text is anything that gives its bytes, which are read as UTF-8: a `str`, a `String`,
    /// or octets that may be no UTF-8. An index counts bytes from the start of the slice given,
    /// and is always into it: where the form changed the text, a refusal's index is the start of
    /// the character written whose form holds the character refused, and the start of a run that
    /// the form composes or reorders as one.
    ///
    /// # Errors
    ///
    /// [`IdentifierParserError::Limit`] for a text over the input ceiling or with more than 30
    /// marks in a row, [`IdentifierParserError::Constraint`] for the value's length, and
    /// [`IdentifierParserError::Syntax`] for anything else. A byte that is part of no UTF-8
    /// character is refused as `NotStartCharacter` at 0 and as `NotIdentifierCharacter` after
    /// that, at the byte.
    pub fn parse<'a, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'a T,
    ) -> Result<Cow<'a, str>, IdentifierParserError> {
        let octets = text.as_ref();
        if is_longer_than_code_points_bytes(octets, INPUT_CEILING) {
            return Err(IdentifierParserError::Limit {
                limit: Limit::InputLength,
                bound: INPUT_CEILING as i64,
                // The 8,193rd code point starts where the 8,192nd ends.
                index: utf8_index(octets, INPUT_CEILING).unwrap_or(octets.len()),
            });
        }
        let text = match core::str::from_utf8(octets) {
            Ok(text) => text,
            Err(fault) => {
                let index = fault.valid_up_to();
                let rule = if index == 0 {
                    Rule::NotStartCharacter
                } else {
                    Rule::NotIdentifierCharacter
                };
                return Err(IdentifierParserError::Syntax { rule, index });
            }
        };
        if let Some(index) = run_of_marks_over_the_limit(text) {
            return Err(IdentifierParserError::Limit {
                limit: Limit::MarksInARow,
                bound: MARKS_IN_A_ROW as i64,
                index,
            });
        }
        let value = self.profile.normalization().apply(text);
        if is_shorter_than_code_points(&value, self.min_length) {
            return Err(IdentifierParserError::Constraint {
                constraint: Constraint::MinLength,
                bound: Some(self.min_length),
            });
        }
        if is_longer_than_code_points(&value, self.max_length) {
            return Err(IdentifierParserError::Constraint {
                constraint: Constraint::MaxLength,
                bound: Some(self.max_length),
            });
        }
        let refusal = if value.is_empty() {
            Some((Rule::Empty, 0))
        } else {
            self.profile
                .judge(&value)
                .map(|violation| (violation.rule, violation.index.unwrap_or(0)))
        };
        match refusal {
            None => Ok(value),
            Some((rule, index)) => Err(IdentifierParserError::Syntax {
                rule,
                // The index is into the value, which the caller never sees: it is mapped to the
                // text, unless the form left the text as it was, or nothing is left of it.
                index: if rule == Rule::Empty || *value == *text {
                    index
                } else {
                    written_index(text, self.profile.normalization(), &value, index)
                },
            }),
        }
    }
}

/// Whether a code point is a mark for the limit: `Mn`, `Mc` or `Me`, and U+FF9E and U+FF9F, which
/// are letters by category and which NFKC makes the marks U+3099 and U+309A.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{FF9E}' | '\u{FF9F}')
        || matches!(
            general_category(c),
            GeneralCategory::NonspacingMark
                | GeneralCategory::SpacingMark
                | GeneralCategory::EnclosingMark
        )
}

/// The byte where the first mark starts of the first run of more than 30 marks, where the text has
/// one. A text of ASCII has none: no mark or default ignorable lies below U+00AD, so the scan is
/// skipped for it.
fn run_of_marks_over_the_limit(text: &str) -> Option<usize> {
    if text.is_ascii() {
        return None;
    }
    scan_for_a_run_of_marks(text)
}

/// The scan itself. A default ignorable that is no mark neither counts nor ends a run, since a
/// form that removes it would join the runs on either side. Any other character ends it. One
/// pass, and the count is of the text as written.
fn scan_for_a_run_of_marks(text: &str) -> Option<usize> {
    let (mut run, mut first) = (0, 0);
    for (index, c) in text.char_indices() {
        // Nothing below U+00AD is a mark or a default ignorable: skip the lookups for most text.
        if c < '\u{AD}' {
            run = 0;
        } else if is_mark(c) {
            if run == 0 {
                first = index;
            }
            run += 1;
            if run > MARKS_IN_A_ROW {
                return Some(first);
            }
        } else if !is_default_ignorable(c) {
            run = 0;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::String;

    use super::{run_of_marks_over_the_limit, scan_for_a_run_of_marks};

    /// The skip for a text of ASCII answers what the scan answers, which is no run.
    #[test]
    fn the_skip_for_ascii_is_the_answer_of_the_scan() {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..2000 {
            let length = (next() % 300) as usize;
            let text: String = (0..length).map(|_| (next() % 128) as u8 as char).collect();
            assert!(text.is_ascii());
            assert_eq!(run_of_marks_over_the_limit(&text), None, "{text:?}");
            assert_eq!(scan_for_a_run_of_marks(&text), None, "{text:?}");
        }
        for code in 0..128u8 {
            let text = String::from(code as char).repeat(40);
            assert_eq!(
                run_of_marks_over_the_limit(&text),
                scan_for_a_run_of_marks(&text)
            );
        }
        // A text beyond ASCII is scanned: the skip never hides a run.
        let text = format!("q{}", "\u{301}".repeat(31));
        assert_eq!(run_of_marks_over_the_limit(&text), Some(1));
    }
}
