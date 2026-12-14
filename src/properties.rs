//! The properties of a code point, read from the tables generated from the newest version of
//! Unicode that the hub holds. Rust's standard library answers none of them, so the library is its
//! own host, and judges by that version on every compiler.

use core::fmt;
use core::str::FromStr;

use crate::error::ParseScriptError;
use crate::tables::{self, BidiClass, GeneralCategory, JoiningType, Script};

/// The version of Unicode that every property here is of: 18.0.0, as the tables are generated.
pub const UNICODE_VERSION: (u8, u8, u8) = tables::UNICODE_VERSION;

/// U+200C ZERO WIDTH NON-JOINER.
pub const ZWNJ: char = '\u{200C}';

/// U+200D ZERO WIDTH JOINER.
pub const ZWJ: char = '\u{200D}';

/// Whether the code point has `XID_Start`.
#[must_use]
pub fn is_xid_start(c: char) -> bool {
    tables::xid_start(c as u32)
}

/// Whether the code point has `XID_Continue`. U+005F is one and is no `XID_Start`.
#[must_use]
pub fn is_xid_continue(c: char) -> bool {
    tables::xid_continue(c as u32)
}

/// Whether the code point has `ID_Start`.
#[must_use]
pub fn is_id_start(c: char) -> bool {
    tables::id_start(c as u32)
}

/// Whether the code point has `ID_Continue`.
#[must_use]
pub fn is_id_continue(c: char) -> bool {
    tables::id_continue(c as u32)
}

/// Whether the code point has `Default_Ignorable_Code_Point`. Unassigned code points are among
/// them, by the property's design.
#[must_use]
pub fn is_default_ignorable(c: char) -> bool {
    tables::default_ignorable(c as u32)
}

/// Whether the code point has `White_Space`.
#[must_use]
pub fn is_whitespace(c: char) -> bool {
    tables::white_space(c as u32)
}

/// Whether the code point has `Pattern_White_Space`.
#[must_use]
pub fn is_pattern_whitespace(c: char) -> bool {
    tables::pattern_white_space(c as u32)
}

/// Whether the code point's `Canonical_Combining_Class` is 9, Virama.
#[must_use]
pub fn is_virama(c: char) -> bool {
    tables::combining_class(c as u32) == 9
}

/// The code point's `Canonical_Combining_Class`.
#[inline]
pub(crate) fn combining_class(c: char) -> u8 {
    tables::combining_class(c as u32)
}

/// Whether the code point's `Indic_Syllabic_Category` is `Vowel_Dependent`.
#[inline]
pub(crate) fn is_vowel_dependent(c: char) -> bool {
    tables::vowel_dependent(c as u32)
}

/// The code point's `Joining_Type`. One that `ArabicShaping.txt` does not list is Transparent
/// where its category is Mn, Me or Cf, and Non_Joining otherwise.
#[must_use]
pub fn joining_type(c: char) -> JoiningType {
    JoiningType::ALL[usize::from(tables::joining_type(c as u32))]
}

/// The code point's `General_Category`: `Unassigned` where the version of Unicode has none.
#[must_use]
pub fn general_category(c: char) -> GeneralCategory {
    GeneralCategory::ALL[usize::from(tables::general_category(c as u32))]
}

/// The code point's `Bidi_Class`: the file's default, which is not always `LeftToRight`, where
/// the version has none for it.
#[must_use]
pub fn bidi_class(c: char) -> BidiClass {
    BidiClass::ALL[usize::from(tables::bidi_class(c as u32))]
}

impl Script {
    /// The script of a code point, `Unknown` where `Scripts.txt` lists none.
    #[must_use]
    pub fn of(c: char) -> Script {
        Script::ALL[usize::from(tables::script(c as u32))]
    }

    /// The script's long name in Unicode's `PropertyValueAliases.txt`: `Old_Italic`.
    #[must_use]
    pub fn name(self) -> &'static str {
        tables::SCRIPT_NAMES[self.index()]
    }

    /// The number of the script among them, the order of the enum.
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.name())
    }
}

impl FromStr for Script {
    type Err = ParseScriptError;

    /// A script from its long name, as `name` writes it. The name's case is the name's.
    fn from_str(name: &str) -> Result<Script, ParseScriptError> {
        tables::SCRIPT_NAMES
            .iter()
            .position(|known| *known == name)
            .map(|at| Script::ALL[at])
            .ok_or(ParseScriptError {})
    }
}
