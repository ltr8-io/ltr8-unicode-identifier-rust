//! The seven forms of text that a profile can ask for: UAX #15's four, the NFKC_Casefold of D147,
//! and the two that are no normalization, the text as it is and the ASCII fold.

use alloc::borrow::Cow;
use alloc::string::String;
use unicode_normalization::{
    IsNormalized, UnicodeNormalization, is_nfc_quick, is_nfd_quick, is_nfkc_quick, is_nfkd_quick,
};

use crate::tables;

/// A form of text.
///
/// `Nfc`, `Nfd`, `Nfkc` and `Nfkd` are UAX #15's, by the crate `unicode-normalization`, which
/// puts a run of marks of any length in order and composes it as a short one. `NfkcCasefold` is
/// `toNFKC_Casefold(NFD(text))` as D147 compares identifiers: the text in NFD, each character
/// mapped by `NFKC_CF`, then the whole in NFC. `AsciiCasefold` lowers `A` to `Z` and changes
/// nothing else, and `None` leaves the text as it is, so every text is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Normalization {
    /// The text as it is.
    None,
    /// Normalization Form C.
    Nfc,
    /// Normalization Form D.
    Nfd,
    /// Normalization Form KC.
    Nfkc,
    /// Normalization Form KD.
    Nfkd,
    /// `NFKC_Casefold`: the fold that compares identifiers.
    NfkcCasefold,
    /// `A` to `Z` lowered, and nothing else changed.
    AsciiCasefold,
}

impl Normalization {
    /// Every form.
    pub const ALL: &'static [Normalization] = &[
        Normalization::None,
        Normalization::Nfc,
        Normalization::Nfd,
        Normalization::Nfkc,
        Normalization::Nfkd,
        Normalization::NfkcCasefold,
        Normalization::AsciiCasefold,
    ];

    /// The text in the form. It is the text itself, borrowed, where the text is in the form
    /// already, and no other string is made then.
    #[must_use]
    pub fn apply(self, text: &str) -> Cow<'_, str> {
        if self.is_normalized(text) {
            Cow::Borrowed(text)
        } else {
            Cow::Owned(self.make(text))
        }
    }

    /// Whether the text is in the form: the form of it is the same text. An empty text is in every
    /// form.
    #[must_use]
    pub fn is_normalized(self, text: &str) -> bool {
        match self {
            Normalization::None => true,
            Normalization::AsciiCasefold => !text.bytes().any(|byte| byte.is_ascii_uppercase()),
            Normalization::Nfc => settled(is_nfc_quick(text.chars()), || {
                text.chars().eq(text.chars().nfc())
            }),
            Normalization::Nfd => settled(is_nfd_quick(text.chars()), || {
                text.chars().eq(text.chars().nfd())
            }),
            Normalization::Nfkc => settled(is_nfkc_quick(text.chars()), || {
                text.chars().eq(text.chars().nfkc())
            }),
            Normalization::Nfkd => settled(is_nfkd_quick(text.chars()), || {
                text.chars().eq(text.chars().nfkd())
            }),
            Normalization::NfkcCasefold => text.chars().eq(folded(text)),
        }
    }

    fn make(self, text: &str) -> String {
        match self {
            Normalization::None => String::from(text),
            Normalization::AsciiCasefold => text.to_ascii_lowercase(),
            Normalization::Nfc => exact(|| text.chars().nfc()),
            Normalization::Nfd => exact(|| text.chars().nfd()),
            Normalization::Nfkc => exact(|| text.chars().nfkc()),
            Normalization::Nfkd => exact(|| text.chars().nfkd()),
            Normalization::NfkcCasefold => exact(|| folded(text)),
        }
    }
}

/// The characters in one allocation of exactly their size. A string collected from an iterator
/// grows by doubling and keeps up to twice what it needs, and a value is kept: in a refusal, in a
/// scope, by a caller. The iterator is run twice, the first time to measure.
pub(crate) fn exact<I: Iterator<Item = char>>(chars: impl Fn() -> I) -> String {
    let size = chars().map(char::len_utf8).sum();
    let mut text = String::with_capacity(size);
    text.extend(chars());
    text
}

/// What a quick check says, or what the slow one does where the quick one cannot say.
fn settled(quick: IsNormalized, slow: impl FnOnce() -> bool) -> bool {
    match quick {
        IsNormalized::Yes => true,
        IsNormalized::No => false,
        IsNormalized::Maybe => slow(),
    }
}

/// `toNFKC_Casefold(NFD(text))`, a character at a time.
fn folded(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().nfd().flat_map(Mapped::of).nfc()
}

/// What `NFKC_CF` maps a character to: the character, or the characters of its mapping, which are
/// none where the fold removes it.
enum Mapped {
    One(Option<char>),
    Many(core::slice::Iter<'static, char>),
}

impl Mapped {
    fn of(c: char) -> Mapped {
        match tables::nfkc_cf(c as u32) {
            Some(mapping) => Mapped::Many(mapping.iter()),
            None => Mapped::One(Some(c)),
        }
    }
}

impl Iterator for Mapped {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            Mapped::One(one) => one.take(),
            Mapped::Many(many) => many.next().copied(),
        }
    }
}
