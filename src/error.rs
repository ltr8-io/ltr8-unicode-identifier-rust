//! The refusals: why a text is no identifier, which length a format declines, which limit a text
//! passes, why a profile is incoherent, and why options make no format.
//!
//! No message and no `Debug` holds a text: they have the rule, the index of a byte and a number,
//! and never a character of what was refused, so that a program can log either. One field holds a
//! character, which a caller reads by name: the code point of a [`Violation`].

use alloc::vec::Vec;
use core::fmt;

/// Why a text is no identifier, or why a profile is incoherent. Each is named as in the hub's
/// documents, `NOT_START_CHARACTER` and so on, and is shown so.
///
/// A minor version may add a rule; a caller that matches every rule keeps a default arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Rule {
    /// There is no character, in the text or after its form.
    Empty,
    /// The text is not in the profile's form.
    NotNormalized,
    /// The first character starts no identifier.
    NotStartCharacter,
    /// A U+200C or U+200D that is a continue character stands in no permitted context.
    JoinerOutOfContext,
    /// A medial character follows another.
    MedialAfterMedial,
    /// A later character is neither a continue nor a medial character.
    NotIdentifierCharacter,
    /// The last character is a medial one.
    MedialAtEnd,
    /// A character that UTS #39 restricts and the profile does not add.
    RestrictedCharacter,
    /// No character is a start character of the profile.
    EmptyStartSet,
    /// A medial character is a start or a continue character.
    MedialAlsoStartOrContinue,
    /// A character that cannot be seen is added to the profile.
    InvisibleAddition,
}

impl Rule {
    /// The name the hub's documents give the rule: `NOT_START_CHARACTER`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Rule::Empty => "EMPTY",
            Rule::NotNormalized => "NOT_NORMALIZED",
            Rule::NotStartCharacter => "NOT_START_CHARACTER",
            Rule::JoinerOutOfContext => "JOINER_OUT_OF_CONTEXT",
            Rule::MedialAfterMedial => "MEDIAL_AFTER_MEDIAL",
            Rule::NotIdentifierCharacter => "NOT_IDENTIFIER_CHARACTER",
            Rule::MedialAtEnd => "MEDIAL_AT_END",
            Rule::RestrictedCharacter => "RESTRICTED_CHARACTER",
            Rule::EmptyStartSet => "EMPTY_START_SET",
            Rule::MedialAlsoStartOrContinue => "MEDIAL_ALSO_START_OR_CONTINUE",
            Rule::InvisibleAddition => "INVISIBLE_ADDITION",
        }
    }

    /// What is wrong, in words, for a message.
    const fn words(self) -> &'static str {
        match self {
            Rule::Empty => "no character",
            Rule::NotNormalized => "the text is not in the form of the profile",
            Rule::NotStartCharacter => "a first character that starts no identifier",
            Rule::JoinerOutOfContext => "a joiner in no permitted context",
            Rule::MedialAfterMedial => "a medial character after a medial character",
            Rule::NotIdentifierCharacter => "a character that is no identifier character",
            Rule::MedialAtEnd => "a medial character at the end",
            Rule::RestrictedCharacter => "a character that UTS #39 restricts",
            Rule::EmptyStartSet => "no start character",
            Rule::MedialAlsoStartOrContinue => "a medial character that starts or continues",
            Rule::InvisibleAddition => "an addition that cannot be seen",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

/// What is wrong with a text as an identifier of a profile, or with a profile: a rule, and where.
///
/// The index counts bytes of UTF-8 from the start of the text, and stands before the character.
/// It is `None` for a text with no place to blame (an empty text, one not in its form) and for a
/// profile. The code point is the character at the index, and it is the only part of a text that
/// a violation holds: `Display` and `Debug` leave it out.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Violation {
    /// What is wrong.
    pub rule: Rule,
    /// Where, in bytes, or `None` where there is no place.
    pub index: Option<usize>,
    /// The character there, or `None` where there is none.
    pub code_point: Option<char>,
}

impl Violation {
    pub(crate) const fn new(rule: Rule, index: Option<usize>, code_point: Option<char>) -> Self {
        Violation {
            rule,
            index,
            code_point,
        }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.index {
            Some(index) => write!(f, "{} ({}), at byte {index}", self.rule.words(), self.rule),
            None => write!(f, "{} ({})", self.rule.words(), self.rule),
        }
    }
}

impl fmt::Debug for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The character is left out: a log of a refusal is a log of the text, otherwise.
        f.debug_struct("Violation")
            .field("rule", &self.rule)
            .field("index", &self.index)
            .field("code_point", &self.code_point.map(|_| ".."))
            .finish()
    }
}

/// A profile that admits nothing or is ambiguous, with everything that is wrong with it, in the
/// order of the hub's `docs/answers.md`: the empty start set, then each medial character that
/// starts or continues, then each invisible addition.
#[derive(Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct IncoherentProfile {
    violations: Vec<Violation>,
}

impl IncoherentProfile {
    pub(crate) fn new(violations: Vec<Violation>) -> Self {
        debug_assert!(!violations.is_empty());
        IncoherentProfile { violations }
    }

    /// Everything that is wrong, each with no index.
    #[must_use]
    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }
}

impl fmt::Display for IncoherentProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the profile is incoherent: ")?;
        for (n, violation) in self.violations.iter().enumerate() {
            if n > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{}", violation.rule)?;
        }
        Ok(())
    }
}

impl fmt::Debug for IncoherentProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IncoherentProfile")
            .field("violations", &self.violations)
            .finish()
    }
}

impl core::error::Error for IncoherentProfile {}

/// The option of a format that a value breaks: a length, in code points.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The value is shorter than the format's `min_length`.
    MinLength,
    /// The value is longer than the format's `max_length`.
    MaxLength,
}

impl Constraint {
    /// The name of the option: `min_length` or `max_length`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Constraint::MinLength => "min_length",
            Constraint::MaxLength => "max_length",
        }
    }
}

impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

/// The limit that a text passes: a bound of the library that no option moves, so that its receiver
/// must store the value another way or read it with another reader.
///
/// A minor version may add a limit; a caller that matches every one keeps a default arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// A text of more than 8,192 code points, counted before the form is put on it. The bound is
    /// 8,192, and the index is where the 8,193rd code point starts.
    InputLength,
    /// A text with more than 30 marks in a row, counted in the text as it is written, before the
    /// form is put on it. The bound is 30, and the index is where the run's first mark starts.
    MarksInARow,
}

impl Limit {
    /// The name the hub's documents give the limit: `INPUT_LENGTH` or `MARKS_IN_A_ROW`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Limit::InputLength => "INPUT_LENGTH",
            Limit::MarksInARow => "MARKS_IN_A_ROW",
        }
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

/// Why a format refuses a text, in a read or in a write.
///
/// A `Syntax` error says that the text is no identifier of the profile, a `Length` error that the
/// format declines the value's length, and a `Limit` error that the text is more than the library
/// reads, which no option moves. None is a kind of another. A caller that wants an error of its
/// own makes it from this one, with `map_err` at the call, where it holds the text.
///
/// **It holds nothing of the text.** `Display` and `Debug` give the rule and the index, the
/// constraint, or the limit, and never a character, so a program can log the error. A `Syntax`
/// index is a byte of the text as the caller gave it, and the start of the character written that
/// the refusal is for, whether or not the profile's form changed the text.
///
/// A minor version may add a kind; a caller that matches every one keeps a default arm.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdentifierParserError {
    /// The text is no identifier of the profile.
    #[non_exhaustive]
    Syntax {
        /// Why.
        rule: Rule,
        /// The byte of the text, as given, where the character refused starts. Where the form
        /// changed the text, it is the start of the character written whose form holds the one
        /// refused, which is the start of a run that the form composes or reorders as one.
        index: usize,
    },
    /// The length of the value is declined.
    #[non_exhaustive]
    Length {
        /// Which length.
        constraint: Constraint,
        /// The value's length, in code points, after the form.
        count: u64,
        /// The figure the length was held to, in code points: `min_length` or `max_length`. It is
        /// the option's figure, and nothing of the text.
        bound: u64,
    },
    /// The text passes a limit that no option moves.
    #[non_exhaustive]
    Limit {
        /// Which limit.
        limit: Limit,
        /// The figure of the limit: 8,192 code points, or 30 marks. It is the library's figure, and
        /// nothing of the text.
        bound: u64,
        /// In bytes from the start of the text: where the 8,193rd code point starts, or where the
        /// run's first mark starts. No form has been put on the text, so it is the caller's own.
        index: usize,
    },
}

impl fmt::Display for IdentifierParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentifierParserError::Syntax { rule, index } => {
                write!(
                    f,
                    "no identifier: {} ({rule}), at byte {index}",
                    rule.words()
                )
            }
            IdentifierParserError::Length {
                constraint,
                count,
                bound,
            } => match constraint {
                Constraint::MinLength => {
                    let points = code_points(*count);
                    write!(f, "{count} {points}, shorter than min_length, {bound}")
                }
                Constraint::MaxLength => {
                    let points = code_points(*count);
                    write!(f, "{count} {points}, longer than max_length, {bound}")
                }
            },
            IdentifierParserError::Limit { limit, index, .. } => match limit {
                Limit::InputLength => write!(
                    f,
                    "more than 8,192 code points ({limit}), the 8,193rd at byte {index}"
                ),
                Limit::MarksInARow => write!(
                    f,
                    "more than 30 marks in a row ({limit}), the run's first at byte {index}"
                ),
            },
        }
    }
}

impl fmt::Debug for IdentifierParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentifierParserError::Syntax { rule, index } => f
                .debug_struct("Syntax")
                .field("rule", rule)
                .field("index", index)
                .finish(),
            IdentifierParserError::Length {
                constraint,
                count,
                bound,
            } => f
                .debug_struct("Length")
                .field("constraint", constraint)
                .field("count", count)
                .field("bound", bound)
                .finish(),
            IdentifierParserError::Limit {
                limit,
                bound,
                index,
            } => f
                .debug_struct("Limit")
                .field("limit", limit)
                .field("bound", bound)
                .field("index", index)
                .finish(),
        }
    }
}

impl core::error::Error for IdentifierParserError {}

/// The unit of a count, in the singular for one.
fn code_points(count: u64) -> &'static str {
    if count == 1 {
        "code point"
    } else {
        "code points"
    }
}

/// Why options make no format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParserBuildError {
    /// `max_length` is below 1 or above 2,048.
    MaxLengthOutOfRange,
    /// `min_length` is above `max_length`, set or by default.
    MinLengthAboveMaxLength,
}

impl fmt::Display for ParserBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ParserBuildError::MaxLengthOutOfRange => "max_length is not from 1 to 2,048",
            ParserBuildError::MinLengthAboveMaxLength => "min_length is above max_length",
        })
    }
}

impl core::error::Error for ParserBuildError {}

/// A text that names no script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ParseScriptError {}

impl fmt::Display for ParseScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no script has that long name")
    }
}

impl core::error::Error for ParseScriptError {}

/// A text that names no version of Unicode that the library carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ParseVersionError {}

impl fmt::Display for ParseVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no such version of Unicode is carried: 15.0, 15.1, 16.0, 17.0 and 18.0 are")
    }
}

impl core::error::Error for ParseVersionError {}
