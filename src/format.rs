//! A format of identifiers: made once from a profile and the lengths it admits, and then reading
//! a text in one call, or writing one. It puts the text in the profile's form, judges what that
//! makes, and answers it: the identifier.

use alloc::borrow::Cow;

use ltr8_unicode_units::{
    is_longer_than_code_points, is_longer_than_code_points_bytes, is_shorter_than_code_points,
    utf8_index,
};

use crate::error::{Constraint, IdentifierParserError, Limit, ParserBuildError, Rule};
use crate::profile::IdentifierProfile;
use crate::properties::{general_category, is_default_ignorable};
use crate::sink::Sink;
use crate::tables::GeneralCategory;
use crate::written::written_index;

/// The greatest `max_length` a format can be made with, in code points: eight times the default.
const UPPER_BOUND: u64 = 2048;

/// The input ceiling, in code points of the text as it is given, before its form: no option sets
/// or moves it, and it is no multiple of `max_length`.
const INPUT_CEILING: usize = 8192;

/// The most marks in a row that a text may hold, counted as it is written. UAX #15's Stream-Safe
/// Text Format has the same figure, and it bounds what the form's reordering costs.
const MARKS_IN_A_ROW: usize = 30;

/// The `max_length` of a format that has none set.
const DEFAULT_MAX_LENGTH: u64 = 256;

/// What a format is made with: a profile, and a least and a greatest length in code points. A
/// setter that is called twice keeps the second.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct IdentifierFormatBuilder {
    profile: IdentifierProfile,
    min_length: Option<u64>,
    max_length: Option<u64>,
}

impl IdentifierFormatBuilder {
    /// The profile read and written: UAX #31's default identifier in NFC, until one is given.
    pub fn profile(mut self, profile: IdentifierProfile) -> Self {
        self.profile = profile;
        self
    }

    /// The least length of the value, after the form, in code points: 0 by default, which is every
    /// length.
    pub fn min_length(mut self, code_points: u64) -> Self {
        self.min_length = Some(code_points);
        self
    }

    /// The greatest length of the value, after the form, in code points: 256 by default, and 2,048
    /// at most. There is no figure that says there is no limit.
    pub fn max_length(mut self, code_points: u64) -> Self {
        self.max_length = Some(code_points);
        self
    }

    /// The format.
    ///
    /// # Errors
    ///
    /// [`ParserBuildError`], where `max_length` is below 1 or above 2,048, or where `min_length` is
    /// above `max_length`, set or by default.
    pub fn build(self) -> Result<IdentifierFormat, ParserBuildError> {
        let max_length = self.max_length.unwrap_or(DEFAULT_MAX_LENGTH);
        let min_length = self.min_length.unwrap_or(0);
        if !(1..=UPPER_BOUND).contains(&max_length) {
            return Err(ParserBuildError::MaxLengthOutOfRange);
        }
        if min_length > max_length {
            return Err(ParserBuildError::MinLengthAboveMaxLength);
        }
        Ok(IdentifierFormat {
            profile: self.profile,
            min_length,
            max_length,
        })
    }
}

/// Reads a text to the identifier it is, or refuses it; and writes a text that it reads.
///
/// [`IdentifierFormat::default`] is the format of no option set: UAX #31's default identifier in
/// NFC, of 0 to 256 code points. [`IdentifierFormat::builder`] makes one with options.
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
/// points under a profile in NFC, and a format of that profile reads it. A caller that compares or
/// keeps a name keeps the value.
///
/// A format is immutable and keeps nothing of what it read. It holds its profile, whose sets are on
/// the heap, so it is `Clone` and not `Copy`, and is made at run time. Two formats are equal where
/// their profiles and their lengths in force are.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IdentifierFormat {
    profile: IdentifierProfile,
    min_length: u64,
    max_length: u64,
}

/// Why a text is refused, made into the library's error only by a read or a write that answers
/// one: a refusal of length is counted then, and not by a quiet read.
enum Fault {
    Syntax(Rule, usize),
    /// The bound broken, and the value's length in code points where the read counts it.
    Length(Constraint, u64),
    Limit(Limit, usize),
}

impl Default for IdentifierFormat {
    /// The format of no option set: UAX #31's default identifier in NFC, of 0 to 256 code points.
    fn default() -> Self {
        Self {
            profile: IdentifierProfile::default(),
            min_length: 0,
            max_length: DEFAULT_MAX_LENGTH,
        }
    }
}

impl IdentifierFormat {
    /// A builder of a format: of the default profile and lengths, until they are given.
    pub fn builder() -> IdentifierFormatBuilder {
        IdentifierFormatBuilder {
            profile: IdentifierProfile::default(),
            min_length: None,
            max_length: None,
        }
    }

    /// The profile the format reads.
    #[must_use]
    pub fn profile(&self) -> &IdentifierProfile {
        &self.profile
    }

    /// The least length of the value, after the form, in code points: 0 where it is not set.
    #[must_use]
    pub fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The greatest length of the value, after the form, in code points: 256 where it is not set.
    #[must_use]
    pub fn max_length(&self) -> u64 {
        self.max_length
    }

    /// The identifier the text is: what the profile's form makes of it, which is the text itself,
    /// borrowed, where it is in the form already.
    ///
    /// The text is anything that gives its bytes, which are read as UTF-8: a `str`, a `String`,
    /// or octets that may be no UTF-8. A range of a larger text is a slice of it. An index counts
    /// bytes from the start of the slice given, and is always into it: where the form changed the
    /// text, a refusal's index is the start of the character written whose form holds the
    /// character refused, and the start of a run that the form composes or reorders as one.
    ///
    /// # Errors
    ///
    /// [`IdentifierParserError::Limit`] for a text over the input ceiling or with more than 30
    /// marks in a row, [`IdentifierParserError::Length`] for the value's length, and
    /// [`IdentifierParserError::Syntax`] for anything else. A byte that is part of no UTF-8
    /// character is refused as `NotStartCharacter` at 0 and as `NotIdentifierCharacter` after
    /// that, at the byte.
    pub fn read<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<Cow<'t, str>, IdentifierParserError> {
        self.judge(text.as_ref(), true)
            .map(|(_, value)| value)
            .map_err(|fault| self.error(fault))
    }

    /// As [`read`](Self::read), and `None` in place of an error. It makes no error, and counts
    /// no length for one.
    #[must_use]
    pub fn try_read<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<Cow<'t, str>> {
        self.judge(text.as_ref(), false)
            .ok()
            .map(|(_, value)| value)
    }

    /// The text as given, borrowed, where [`read`](Self::read) reads it: not the value, which the
    /// form may have changed. It is refused as `read` refuses it.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, IdentifierParserError> {
        self.judge(text.as_ref(), true)
            .map(|(text, _)| text)
            .map_err(|fault| self.error(fault))
    }

    /// As [`read_str`](Self::read_str), and `None` in place of an error.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        self.judge(text.as_ref(), false).ok().map(|(text, _)| text)
    }

    /// Reads the text and hands `value` the text as given and the identifier, and answers what it
    /// answers. It is called once, for a text read, and never for one refused.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_value<'t, V, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
        value: impl FnOnce(&'t str, Cow<'t, str>) -> V,
    ) -> Result<V, IdentifierParserError> {
        self.judge(text.as_ref(), true)
            .map(|(text, identifier)| value(text, identifier))
            .map_err(|fault| self.error(fault))
    }

    /// As [`read_value`](Self::read_value), and `None` in place of an error.
    pub fn try_read_value<'t, V, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
        value: impl FnOnce(&'t str, Cow<'t, str>) -> V,
    ) -> Option<V> {
        self.judge(text.as_ref(), false)
            .ok()
            .map(|(text, identifier)| value(text, identifier))
    }

    /// Whether [`read`](Self::read) reads the text. It makes no error, counts no length and maps
    /// no index. It makes the value where the form changes the text, as `read` does. Of a text in
    /// its form it takes no heap where the form's quick check settles the text, as
    /// [`Normalization::is_normalized`](crate::Normalization::is_normalized) says, and may take it
    /// where the quick check leaves the text open.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judge(text.as_ref(), false).is_ok()
    }

    /// Appends `text` to `sink` as given, where [`read_str`](Self::read_str) reads it. An
    /// identifier is a text, so this is the write of a value too, with one exception: an
    /// identifier whose run of marks its form lengthened past 30 is refused `MarksInARow`, as a
    /// read of it is, since the limit is of a text as written. U+FB2C and 15 of U+0344 read under
    /// NFC, to an identifier of 32 marks in a row, which is not written. Any other identifier the
    /// format read is written, and a read of it gives it back.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) of the text, with every index into it. Nothing is appended.
    pub fn write<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), IdentifierParserError> {
        self.judge(text.as_bytes(), true)
            .map_err(|fault| self.error(fault))?;
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the text. It is [`is_valid`](Self::is_valid) of it,
    /// and takes the heap where that does.
    #[must_use]
    pub fn is_writable(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    /// The library's error of a fault.
    fn error(&self, fault: Fault) -> IdentifierParserError {
        match fault {
            Fault::Syntax(rule, index) => IdentifierParserError::Syntax { rule, index },
            Fault::Length(constraint, count) => IdentifierParserError::Length {
                constraint,
                count,
                bound: match constraint {
                    Constraint::MinLength => self.min_length,
                    _ => self.max_length,
                },
            },
            Fault::Limit(limit, index) => IdentifierParserError::Limit {
                limit,
                bound: match limit {
                    Limit::InputLength => INPUT_CEILING as u64,
                    _ => MARKS_IN_A_ROW as u64,
                },
                index,
            },
        }
    }

    /// Judges a text, and answers it as given and its value, or the first fault. `counting` says
    /// whether the read makes an error: only then is a refusal of length's count made, and a
    /// syntax refusal's index mapped from the value to the text.
    fn judge<'t>(
        &self,
        octets: &'t [u8],
        counting: bool,
    ) -> Result<(&'t str, Cow<'t, str>), Fault> {
        if is_longer_than_code_points_bytes(octets, INPUT_CEILING) {
            // The 8,193rd code point starts where the 8,192nd ends.
            let index = utf8_index(octets, INPUT_CEILING).unwrap_or(octets.len());
            return Err(Fault::Limit(Limit::InputLength, index));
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
                return Err(Fault::Syntax(rule, index));
            }
        };
        if let Some(index) = run_of_marks_over_the_limit(text) {
            return Err(Fault::Limit(Limit::MarksInARow, index));
        }
        let value = self.profile.normalization().apply(text);
        let count = || {
            if counting {
                value.chars().count() as u64
            } else {
                0
            }
        };
        // Each length is below 2,048 and fits a `usize` of 16 bits.
        if is_shorter_than_code_points(&value, self.min_length as usize) {
            return Err(Fault::Length(Constraint::MinLength, count()));
        }
        if is_longer_than_code_points(&value, self.max_length as usize) {
            return Err(Fault::Length(Constraint::MaxLength, count()));
        }
        let refusal = if value.is_empty() {
            Some((Rule::Empty, 0))
        } else {
            self.profile
                .judge(&value)
                .map(|violation| (violation.rule, violation.index.unwrap_or(0)))
        };
        match refusal {
            None => Ok((text, value)),
            // A quiet read makes no error, so it maps no index.
            Some((rule, _)) if !counting => Err(Fault::Syntax(rule, 0)),
            Some((rule, index)) => Err(Fault::Syntax(
                rule,
                // The index is into the value, which the caller never sees: it is mapped to the
                // text, unless the form left the text as it was, or nothing is left of it.
                if rule == Rule::Empty || *value == *text {
                    index
                } else {
                    written_index(text, self.profile.normalization(), &value, index)
                },
            )),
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
