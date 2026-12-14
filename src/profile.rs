//! An identifier profile: the sets that say which characters start an identifier, continue it and
//! join it, and the form it is kept in. UAX #31's D1: `Start Continue* (Medial Continue+)*`.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::error::{IncoherentProfile, Rule, Violation};
use crate::joiner::joiner_permitted;
use crate::normalization::Normalization;
use crate::properties::{self, ZWJ, ZWNJ};
use crate::tables::GeneralCategory;

/// Which characters a profile's Start or Continue begins from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Base {
    /// `XID_Start` and `XID_Continue`.
    Xid,
    /// `ID_Start` and `ID_Continue`.
    Id,
    /// The members of `XID` below U+0080: the letters, and for Continue the digits and `_` too.
    Ascii,
    /// No character.
    None,
}

impl Base {
    fn starts(self, c: char) -> bool {
        match self {
            Base::Xid => properties::is_xid_start(c),
            Base::Id => properties::is_id_start(c),
            Base::Ascii => c.is_ascii() && properties::is_xid_start(c),
            Base::None => false,
        }
    }

    fn continues(self, c: char) -> bool {
        match self {
            Base::Xid => properties::is_xid_continue(c),
            Base::Id => properties::is_id_continue(c),
            Base::Ascii => c.is_ascii() && properties::is_xid_continue(c),
            Base::None => false,
        }
    }
}

/// What an identifier is: a base for Start and one for Continue, additions to each, the medial
/// characters, the exclusions and a form.
///
/// ```text
/// identifier := Start Continue* (Medial Continue+)*
/// Start      := (the Start base ∪ its additions) − the exclusions
/// Continue   := (the Continue base ∪ its additions) − the exclusions
/// Medial     := the medial characters
/// ```
///
/// The default profile is `Xid`, `Xid`, four empty sets and `Nfc`. A profile is made by
/// [`IdentifierProfile::builder`], which refuses one that admits nothing or is ambiguous. Two
/// profiles are equal where their sets and forms are, whatever order and repetitions the sets
/// were given in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct IdentifierProfile {
    start_base: Base,
    continue_base: Base,
    start_add: Box<[char]>,
    continue_add: Box<[char]>,
    medial: Box<[char]>,
    exclude: Box<[char]>,
    normalization: Normalization,
}

impl Default for IdentifierProfile {
    fn default() -> Self {
        IdentifierProfile {
            start_base: Base::Xid,
            continue_base: Base::Xid,
            start_add: Box::default(),
            continue_add: Box::default(),
            medial: Box::default(),
            exclude: Box::default(),
            normalization: Normalization::Nfc,
        }
    }
}

/// What a profile is declared by. A setter that is called twice keeps the second, and `build` says
/// what is wrong where the profile is incoherent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentifierProfileBuilder {
    profile: IdentifierProfile,
}

/// A set given as a text: its characters in the order of their code points, each once.
fn set(text: &str) -> Box<[char]> {
    let mut chars: Vec<char> = text.chars().collect();
    chars.sort_unstable();
    chars.dedup();
    chars.into_boxed_slice()
}

impl IdentifierProfileBuilder {
    /// The base of Start.
    #[must_use]
    pub fn start_base(mut self, base: Base) -> Self {
        self.profile.start_base = base;
        self
    }

    /// The base of Continue.
    #[must_use]
    pub fn continue_base(mut self, base: Base) -> Self {
        self.profile.continue_base = base;
        self
    }

    /// The characters added to Start, as a text: order and repetitions mean nothing.
    #[must_use]
    pub fn start_add(mut self, chars: &str) -> Self {
        self.profile.start_add = set(chars);
        self
    }

    /// The characters added to Continue.
    #[must_use]
    pub fn continue_add(mut self, chars: &str) -> Self {
        self.profile.continue_add = set(chars);
        self
    }

    /// The medial characters.
    #[must_use]
    pub fn medial(mut self, chars: &str) -> Self {
        self.profile.medial = set(chars);
        self
    }

    /// The characters taken out of Start and Continue, and not out of the medial characters.
    #[must_use]
    pub fn exclude(mut self, chars: &str) -> Self {
        self.profile.exclude = set(chars);
        self
    }

    /// The form that an identifier of the profile is in.
    #[must_use]
    pub fn normalization(mut self, form: Normalization) -> Self {
        self.profile.normalization = form;
        self
    }

    /// The profile, or everything that is wrong with it.
    ///
    /// # Errors
    ///
    /// [`IncoherentProfile`], where no character is Start, where a medial character is Start or
    /// Continue, or where an addition cannot be seen: a default ignorable code point, a control or a
    /// `White_Space` other than U+0020.
    pub fn build(self) -> Result<IdentifierProfile, IncoherentProfile> {
        let violations = self.profile.incoherence();
        if violations.is_empty() {
            Ok(self.profile)
        } else {
            Err(IncoherentProfile::new(violations))
        }
    }
}

impl IdentifierProfile {
    /// A builder, which starts from the default profile.
    #[must_use]
    pub fn builder() -> IdentifierProfileBuilder {
        IdentifierProfileBuilder {
            profile: IdentifierProfile::default(),
        }
    }

    /// The base of Start.
    #[must_use]
    pub fn start_base(&self) -> Base {
        self.start_base
    }

    /// The base of Continue.
    #[must_use]
    pub fn continue_base(&self) -> Base {
        self.continue_base
    }

    /// The characters added to Start, in the order of their code points.
    #[must_use]
    pub fn start_add(&self) -> &[char] {
        &self.start_add
    }

    /// The characters added to Continue, in the order of their code points.
    #[must_use]
    pub fn continue_add(&self) -> &[char] {
        &self.continue_add
    }

    /// The medial characters, in the order of their code points.
    #[must_use]
    pub fn medial(&self) -> &[char] {
        &self.medial
    }

    /// The characters taken out of Start and Continue, in the order of their code points.
    #[must_use]
    pub fn exclude(&self) -> &[char] {
        &self.exclude
    }

    /// The form that an identifier of the profile is in.
    #[must_use]
    pub fn normalization(&self) -> Normalization {
        self.normalization
    }

    /// Whether the character starts an identifier.
    #[must_use]
    pub fn is_start(&self, c: char) -> bool {
        (self.start_base.starts(c) || self.start_add.binary_search(&c).is_ok())
            && self.exclude.binary_search(&c).is_err()
    }

    /// Whether the character continues an identifier.
    #[must_use]
    pub fn is_continue(&self, c: char) -> bool {
        (self.continue_base.continues(c) || self.continue_add.binary_search(&c).is_ok())
            && self.exclude.binary_search(&c).is_err()
    }

    /// Whether the character is one of the medial characters.
    #[must_use]
    pub fn is_medial(&self, c: char) -> bool {
        self.medial.binary_search(&c).is_ok()
    }

    /// Whether the character starts, continues or joins: it is in any of the three.
    #[must_use]
    pub fn is_identifier_character(&self, c: char) -> bool {
        self.is_start(c) || self.is_continue(c) || self.is_medial(c)
    }

    /// Whether the profile itself adds the character: it is in the Start additions, the Continue
    /// additions or the medial characters, excluded or not.
    #[must_use]
    pub fn adds(&self, c: char) -> bool {
        self.start_add.binary_search(&c).is_ok()
            || self.continue_add.binary_search(&c).is_ok()
            || self.is_medial(c)
    }

    /// Everything that is wrong with the profile, none where it is coherent.
    fn incoherence(&self) -> Vec<Violation> {
        let mut found = Vec::new();
        let starts = (0..=char::MAX as u32)
            .filter_map(char::from_u32)
            .any(|c| self.is_start(c));
        if !starts {
            found.push(Violation::new(Rule::EmptyStartSet, None, None));
        }
        for &c in &*self.medial {
            if self.is_start(c) || self.is_continue(c) {
                found.push(Violation::new(
                    Rule::MedialAlsoStartOrContinue,
                    None,
                    Some(c),
                ));
            }
        }
        for set in [&self.start_add, &self.continue_add, &self.medial] {
            for &c in &**set {
                if is_invisible(c) {
                    found.push(Violation::new(Rule::InvisibleAddition, None, Some(c)));
                }
            }
        }
        found
    }

    /// What is wrong with the text as an identifier of the profile, or none.
    ///
    /// The text is judged whole first and then from the left, and the first thing wrong is the
    /// answer. The index counts bytes. A joiner's context is asked of the text as it is, whatever
    /// the profile's form.
    #[must_use]
    pub fn violation(&self, text: &str) -> Option<Violation> {
        if text.is_empty() {
            return Some(Violation::new(Rule::Empty, None, None));
        }
        if !self.normalization.is_normalized(text) {
            return Some(Violation::new(Rule::NotNormalized, None, None));
        }
        self.judge(text)
    }

    /// The judgement of a text from the left, which a text that is empty or not in its form never
    /// reaches.
    pub(crate) fn judge(&self, text: &str) -> Option<Violation> {
        let mut medial_at: Option<(usize, char)> = None;
        for (n, (index, c)) in text.char_indices().enumerate() {
            let refuse = |rule| Some(Violation::new(rule, Some(index), Some(c)));
            if n == 0 {
                if !self.is_start(c) {
                    return refuse(Rule::NotStartCharacter);
                }
            } else if self.is_medial(c) {
                if medial_at.is_some() {
                    return refuse(Rule::MedialAfterMedial);
                }
                medial_at = Some((index, c));
                continue;
            } else if self.is_continue(c) {
                if (c == ZWNJ || c == ZWJ) && !joiner_permitted(text, index) {
                    return refuse(Rule::JoinerOutOfContext);
                }
            } else {
                return refuse(Rule::NotIdentifierCharacter);
            }
            medial_at = None;
        }
        medial_at.map(|(index, c)| Violation::new(Rule::MedialAtEnd, Some(index), Some(c)))
    }

    /// Where an identifier that starts at the byte `from` of `text` ends: the end of the longest
    /// run from there that has the shape above, or `from` itself where no Start character stands
    /// there. A medial character is part of the run only where a Continue character follows it.
    /// Neither the form nor a joiner's context is asked. The end of the text is an index.
    ///
    /// # Panics
    ///
    /// Where `from` is past the end of the text or inside a character.
    #[must_use]
    pub fn identifier_end(&self, text: &str, from: usize) -> usize {
        let rest = &text[from..];
        let mut chars = rest.char_indices();
        match chars.next() {
            Some((_, c)) if self.is_start(c) => {}
            _ => return from,
        }
        let mut end = from + rest.chars().next().map_or(0, char::len_utf8);
        let mut medial = false;
        for (at, c) in chars {
            let to = from + at + c.len_utf8();
            if self.is_continue(c) {
                end = to;
                medial = false;
            } else if self.is_medial(c) && !medial {
                medial = true;
            } else {
                break;
            }
        }
        end
    }
}

/// Whether a character cannot be seen where it is added: a default ignorable code point, a control,
/// or a space other than U+0020.
fn is_invisible(c: char) -> bool {
    properties::is_default_ignorable(c)
        || properties::general_category(c) == GeneralCategory::Control
        || (properties::is_whitespace(c) && c != ' ')
}
