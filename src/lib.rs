//! Unicode identifiers and their security: UAX #31's identifier characters and profiles, UAX #15's
//! normalization forms, and UTS #39's skeletons, restriction levels and joiner contexts.
//!
//! The crate is `#![no_std]` and needs `alloc`, where a text is made, and so does its dependency
//! ltr8-unicode-units, which counts a parser's lengths in code points.
//!
//! # What may grow
//!
//! The enums of rules, constraints, limits, forms, bases, levels and versions are
//! `#[non_exhaustive]`, and so are the structs and the variants of the errors: a `match` outside
//! the crate has an arm for what a later version adds, and a value is made by the library and not
//! by a literal. Each of these does not compile:
//!
//! ```
//! use ltr8_unicode_identifier::Rule;
//! fn name(rule: Rule) -> u8 {
//!     match rule {
//!         Rule::Empty => 0,
//!         Rule::NotNormalized => 1,
//!         Rule::NotStartCharacter => 2,
//!         Rule::JoinerOutOfContext => 3,
//!         Rule::MedialAfterMedial => 4,
//!         Rule::NotIdentifierCharacter => 5,
//!         Rule::MedialAtEnd => 6,
//!         Rule::RestrictedCharacter => 7,
//!         Rule::EmptyStartSet => 8,
//!         Rule::MedialAlsoStartOrContinue => 9,
//!         Rule::InvisibleAddition => 10,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::Rule;
//! fn name(rule: Rule) -> u8 {
//!     match rule {
//!         Rule::Empty => 0,
//!         Rule::NotNormalized => 1,
//!         Rule::NotStartCharacter => 2,
//!         Rule::JoinerOutOfContext => 3,
//!         Rule::MedialAfterMedial => 4,
//!         Rule::NotIdentifierCharacter => 5,
//!         Rule::MedialAtEnd => 6,
//!         Rule::RestrictedCharacter => 7,
//!         Rule::EmptyStartSet => 8,
//!         Rule::MedialAlsoStartOrContinue => 9,
//!         Rule::InvisibleAddition => 10,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::{Rule, Violation};
//! fn f(violation: Violation) -> (Rule, Option<usize>, Option<char>) {
//!     let Violation { rule, index, code_point, .. } = violation;
//!     (rule, index, code_point)
//! }
//! ```
//!
//! ```compile_fail,E0639
//! use ltr8_unicode_identifier::{Rule, Violation};
//! let _ = Violation { rule: Rule::Empty, index: None, code_point: None };
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::{IdentifierParserError, Rule};
//! fn f(error: IdentifierParserError) -> Option<(Rule, usize, Option<String>)> {
//!     match error {
//!         IdentifierParserError::Syntax { rule, index, value, .. } => Some((rule, index, value)),
//!         _ => None,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0639
//! use ltr8_unicode_identifier::{IdentifierParserError, Rule};
//! let _ = IdentifierParserError::Syntax { rule: Rule::Empty, index: 0, value: None };
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::Constraint;
//! fn name(constraint: Constraint) -> u8 {
//!     match constraint {
//!         Constraint::MinLength => 0,
//!         Constraint::MaxLength => 1,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::Constraint;
//! fn name(constraint: Constraint) -> u8 {
//!     match constraint {
//!         Constraint::MinLength => 0,
//!         Constraint::MaxLength => 1,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::Limit;
//! fn name(limit: Limit) -> u8 {
//!     match limit {
//!         Limit::InputLength => 0,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::Limit;
//! fn name(limit: Limit) -> u8 {
//!     match limit {
//!         Limit::InputLength => 0,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::{IdentifierParserError, Limit};
//! fn f(error: IdentifierParserError) -> Option<(Limit, i64, usize)> {
//!     match error {
//!         IdentifierParserError::Limit { limit, bound, index, .. } => Some((limit, bound, index)),
//!         _ => None,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0639
//! use ltr8_unicode_identifier::{IdentifierParserError, Limit};
//! let _ = IdentifierParserError::Limit { limit: Limit::InputLength, bound: 8192, index: 0 };
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::IdentifierParserError;
//! fn kind(error: IdentifierParserError) -> u8 {
//!     match error {
//!         IdentifierParserError::Syntax { .. } => 0,
//!         IdentifierParserError::Constraint { .. } => 1,
//!         IdentifierParserError::Limit { .. } => 2,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::IdentifierParserError;
//! fn kind(error: IdentifierParserError) -> u8 {
//!     match error {
//!         IdentifierParserError::Syntax { .. } => 0,
//!         IdentifierParserError::Constraint { .. } => 1,
//!         IdentifierParserError::Limit { .. } => 2,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::Normalization;
//! fn name(form: Normalization) -> u8 {
//!     match form {
//!         Normalization::None => 0,
//!         Normalization::Nfc => 1,
//!         Normalization::Nfd => 2,
//!         Normalization::Nfkc => 3,
//!         Normalization::Nfkd => 4,
//!         Normalization::NfkcCasefold => 5,
//!         Normalization::AsciiCasefold => 6,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::Normalization;
//! fn name(form: Normalization) -> u8 {
//!     match form {
//!         Normalization::None => 0,
//!         Normalization::Nfc => 1,
//!         Normalization::Nfd => 2,
//!         Normalization::Nfkc => 3,
//!         Normalization::Nfkd => 4,
//!         Normalization::NfkcCasefold => 5,
//!         Normalization::AsciiCasefold => 6,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::Base;
//! fn f(base: Base) -> u8 {
//!     match base {
//!         Base::Xid => 0,
//!         Base::Id => 1,
//!         Base::Ascii => 2,
//!         Base::None => 3,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::Base;
//! fn f(base: Base) -> u8 {
//!     match base {
//!         Base::Xid => 0,
//!         Base::Id => 1,
//!         Base::Ascii => 2,
//!         Base::None => 3,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::RestrictionLevel;
//! fn f(level: RestrictionLevel) -> u8 {
//!     match level {
//!         RestrictionLevel::AsciiOnly => 0,
//!         RestrictionLevel::SingleScript => 1,
//!         RestrictionLevel::HighlyRestrictive => 2,
//!         RestrictionLevel::ModeratelyRestrictive => 3,
//!         RestrictionLevel::MinimallyRestrictive => 4,
//!         RestrictionLevel::Unrestricted => 5,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::RestrictionLevel;
//! fn f(level: RestrictionLevel) -> u8 {
//!     match level {
//!         RestrictionLevel::AsciiOnly => 0,
//!         RestrictionLevel::SingleScript => 1,
//!         RestrictionLevel::HighlyRestrictive => 2,
//!         RestrictionLevel::ModeratelyRestrictive => 3,
//!         RestrictionLevel::MinimallyRestrictive => 4,
//!         RestrictionLevel::Unrestricted => 5,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::UnicodeVersion;
//! fn f(version: UnicodeVersion) -> u8 {
//!     match version {
//!         UnicodeVersion::V15_0 => 0,
//!         UnicodeVersion::V15_1 => 1,
//!         UnicodeVersion::V16_0 => 2,
//!         UnicodeVersion::V17_0 => 3,
//!         UnicodeVersion::V18_0 => 4,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::UnicodeVersion;
//! fn f(version: UnicodeVersion) -> u8 {
//!     match version {
//!         UnicodeVersion::V15_0 => 0,
//!         UnicodeVersion::V15_1 => 1,
//!         UnicodeVersion::V16_0 => 2,
//!         UnicodeVersion::V17_0 => 3,
//!         UnicodeVersion::V18_0 => 4,
//!     }
//! }
//! ```
//!
//! ```
//! use ltr8_unicode_identifier::ParserBuildError;
//! fn f(error: ParserBuildError) -> u8 {
//!     match error {
//!         ParserBuildError::MaxLengthOutOfRange => 0,
//!         ParserBuildError::MinLengthAboveMaxLength => 1,
//!         _ => 99,
//!     }
//! }
//! ```
//!
//! ```compile_fail,E0004
//! use ltr8_unicode_identifier::ParserBuildError;
//! fn f(error: ParserBuildError) -> u8 {
//!     match error {
//!         ParserBuildError::MaxLengthOutOfRange => 0,
//!         ParserBuildError::MinLengthAboveMaxLength => 1,
//!     }
//! }
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

// The unit tests use what the standard library has.
#[cfg(test)]
extern crate std;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}

mod error;
mod joiner;
mod lookup;
mod normalization;
mod parser;
mod profile;
mod properties;
mod scope;
#[rustfmt::skip]
mod tables;
mod unicode;

pub use error::{
    Constraint, IdentifierParserError, IncoherentProfile, Limit, ParseScriptError,
    ParseVersionError, ParserBuildError, Rule, Violation,
};
pub use joiner::joiner_permitted;
pub use normalization::Normalization;
pub use parser::{IdentifierParser, IdentifierParserBuilder};
pub use profile::{Base, IdentifierProfile, IdentifierProfileBuilder};
pub use properties::{
    ZWJ, ZWNJ, bidi_class, general_category, is_default_ignorable, is_id_continue, is_id_start,
    is_pattern_whitespace, is_virama, is_whitespace, is_xid_continue, is_xid_start, joining_type,
};
pub use scope::{Collision, ConfusableScope};
pub use tables::{BidiClass, GeneralCategory, JoiningType, Script};
pub use unicode::{RestrictionLevel, Unicode, UnicodeVersion};
