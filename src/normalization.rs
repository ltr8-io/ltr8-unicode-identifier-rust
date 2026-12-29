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
    ///
    /// It takes no heap where the form's quick check settles the text: under `Nfc` and `Nfkc`,
    /// where the quick check of the whole text answers Yes or No; under `NfkcCasefold`, where
    /// NFKC's quick check answers Yes and no character folds; under `Nfd`, `Nfkd`, `None` and
    /// `AsciiCasefold`, always. So a text of ASCII takes none. Any other text may take the heap,
    /// since the form is then compared with the dependency's, which keeps four characters on the
    /// stack: `q` and five U+0301 allocate twice under NFC, and `q`, U+0301 and U+1F82 once. When
    /// it does is the dependency's, and is not promised.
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
            Normalization::NfkcCasefold => {
                is_its_own_fold_quick(text) || text.chars().eq(folded(text))
            }
        }
    }

    fn make(self, text: &str) -> String {
        match self {
            Normalization::None => String::from(text),
            Normalization::AsciiCasefold => text.to_ascii_lowercase(),
            Normalization::Nfc => kept(text.chars().nfc()),
            Normalization::Nfd => kept(text.chars().nfd()),
            Normalization::Nfkc => kept(text.chars().nfkc()),
            Normalization::Nfkd => kept(text.chars().nfkd()),
            Normalization::NfkcCasefold => kept(folded(text)),
        }
    }
}

/// The characters, in a string that holds no more than their size. A string collected from an
/// iterator grows by doubling and may keep up to twice what it needs, and a value is kept: in a
/// refusal, in a scope, by a caller. The iterator is run once and the string is shrunk.
pub(crate) fn kept(chars: impl Iterator<Item = char>) -> String {
    let mut text: String = chars.collect();
    text.shrink_to_fit();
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

/// Whether the quick check of NFKC says yes and `NFKC_CF` maps every character to itself, which
/// makes the text its own fold: the mapping then changes no character of its NFD, and the NFC of
/// that is the text, which is in NFKC. Settling it so spares the fold, whose buffers take the heap
/// for a run of more than four marks. Where it says no, the fold is asked.
fn is_its_own_fold_quick(text: &str) -> bool {
    is_nfkc_quick(text.chars()) == IsNormalized::Yes
        && text.chars().all(|c| tables::nfkc_cf(c as u32).is_none())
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

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::{folded, is_its_own_fold_quick};

    /// The quick answer is yes only of a text that is its own fold: of every code point alone, of
    /// each after a letter, and of random texts of letters, marks of each order and characters
    /// that the fold maps.
    #[test]
    fn the_quick_answer_of_the_fold_is_yes_only_of_its_own_fold() {
        let own_fold = |text: &str| text.chars().eq(folded(text));
        let mut settled = 0;
        for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
            for text in [String::from(c), alloc::format!("a{c}")] {
                if is_its_own_fold_quick(&text) {
                    settled += 1;
                    assert!(own_fold(&text), "U+{:04X}", c as u32);
                }
            }
        }
        assert!(settled > 1_000_000, "{settled}");
        let pieces = [
            "a",
            "q",
            "A",
            "\u{e9}",
            "\u{c9}",
            "\u{301}",
            "\u{316}",
            "\u{327}",
            "\u{344}",
            "\u{345}",
            "\u{5b0}",
            "\u{e48}",
            "\u{ad}",
            "\u{1100}",
            "\u{1161}",
            "\u{ac00}",
            "\u{fdfa}",
            "\u{ff21}",
            "\u{1e9e}",
            "\u{3b9}",
            "\u{10400}",
            "\u{0f73}",
            "\u{0f71}",
        ];
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let (mut yes, mut no) = (0, 0);
        for _ in 0..200_000 {
            let length = 1 + (next() % 12) as usize;
            let text: String = (0..length)
                .map(|_| pieces[(next() % pieces.len() as u64) as usize])
                .collect();
            if is_its_own_fold_quick(&text) {
                yes += 1;
                assert!(own_fold(&text), "{text:?}");
            } else {
                no += 1;
            }
        }
        assert!(yes > 1000 && no > 1000, "{yes} {no}");
    }
}
