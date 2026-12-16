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

/// The greatest `max_length` a parser can be made with, in code points: eight times the default.
const UPPER_BOUND: usize = 2048;

/// The input ceiling, in code points of the text as it is given, before its form: no option sets
/// or moves it, and it is no multiple of `max_length`.
const INPUT_CEILING: usize = 8192;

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
/// 3. The text is put in the profile's form, once. Nothing is refused here.
/// 4. The value's length in code points against `min_length`, then against `max_length`.
/// 5. The value is judged as [`IdentifierProfile::violation`] judges a text, from the left.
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
    /// or octets that may be no UTF-8. An index counts bytes from the start of the slice given.
    ///
    /// # Errors
    ///
    /// [`IdentifierParserError::Limit`] for a text over the input ceiling,
    /// [`IdentifierParserError::Constraint`] for the value's length, and
    /// [`IdentifierParserError::Syntax`] for anything else. A byte that is part of no UTF-8
    /// character is refused as `NotStartCharacter` at 0 and as `NotIdentifierCharacter` after
    /// that, at the byte, and the refusal has no value.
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
                return Err(IdentifierParserError::Syntax {
                    rule,
                    index,
                    value: None,
                });
            }
        };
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
                index,
                // The value is kept where the form made it, and the index is into it.
                value: match value {
                    Cow::Owned(value) => Some(value),
                    Cow::Borrowed(_) => None,
                },
            }),
        }
    }
}
