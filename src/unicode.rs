//! UTS #39 of one version of Unicode: which characters an identifier may hold, the skeleton that
//! two look-alike texts share, and the restriction level a text meets.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use core::str::FromStr;

use unicode_normalization::UnicodeNormalization;

use crate::error::{ParseVersionError, Rule, Violation};
use crate::profile::IdentifierProfile;
use crate::properties::{self, ZWJ, ZWNJ};
use crate::scope::{Collision, ConfusableScope};
use crate::tables::{self, Script};

/// A version of Unicode that the library carries the tables of UTS #39 for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum UnicodeVersion {
    /// Unicode 15.0.
    V15_0,
    /// Unicode 15.1.
    V15_1,
    /// Unicode 16.0.
    V16_0,
    /// Unicode 17.0.
    V17_0,
    /// Unicode 18.0.
    V18_0,
}

impl UnicodeVersion {
    /// Every version carried, the oldest first.
    pub const ALL: &'static [UnicodeVersion] = &[
        UnicodeVersion::V15_0,
        UnicodeVersion::V15_1,
        UnicodeVersion::V16_0,
        UnicodeVersion::V17_0,
        UnicodeVersion::V18_0,
    ];

    /// The version's text: `16.0`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            UnicodeVersion::V15_0 => "15.0",
            UnicodeVersion::V15_1 => "15.1",
            UnicodeVersion::V16_0 => "16.0",
            UnicodeVersion::V17_0 => "17.0",
            UnicodeVersion::V18_0 => "18.0",
        }
    }

    /// The place of the version among those carried, from 0 for the oldest.
    const fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for UnicodeVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.text())
    }
}

impl FromStr for UnicodeVersion {
    type Err = ParseVersionError;

    /// A version from its text, `16.0`, and from no other spelling.
    fn from_str(text: &str) -> Result<UnicodeVersion, ParseVersionError> {
        UnicodeVersion::ALL
            .iter()
            .copied()
            .find(|version| version.text() == text)
            .ok_or(ParseVersionError {})
    }
}

/// A restriction level of UTS #39 section 5.2, the tightest first. A level orders by that: a
/// tighter one is less.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum RestrictionLevel {
    /// Every character is below U+0080.
    AsciiOnly,
    /// Some script is in every character's set.
    SingleScript,
    /// Single script, or covered by Latin with Han and Hiragana and Katakana, or Bopomofo, or
    /// Hangul.
    HighlyRestrictive,
    /// Highly restrictive, or Latin with any one other Recommended script, but Cyrillic and Greek.
    ModeratelyRestrictive,
    /// Any mixture of scripts.
    MinimallyRestrictive,
    /// Characters outside the identifier profile are allowed too.
    Unrestricted,
}

impl RestrictionLevel {
    /// The levels in order, the tightest first.
    pub const ALL: &'static [RestrictionLevel] = &[
        RestrictionLevel::AsciiOnly,
        RestrictionLevel::SingleScript,
        RestrictionLevel::HighlyRestrictive,
        RestrictionLevel::ModeratelyRestrictive,
        RestrictionLevel::MinimallyRestrictive,
        RestrictionLevel::Unrestricted,
    ];

    /// Whether the level restricts the scripts of a text: every level but the last two.
    #[must_use]
    pub const fn restricts_scripts(self) -> bool {
        !matches!(
            self,
            RestrictionLevel::MinimallyRestrictive | RestrictionLevel::Unrestricted
        )
    }

    /// Whether the level restricts the characters of a text: every level but the last.
    #[must_use]
    pub const fn restricts_characters(self) -> bool {
        !matches!(self, RestrictionLevel::Unrestricted)
    }
}

/// The scripts a code point's set holds, as bits: the scripts the data names, and after them the
/// four that UTS #39 adds to a set.
#[derive(Clone, Copy, Default)]
struct Bits([u64; 4]);

const HANB: usize = tables::SCRIPT_COUNT;
const HNTL: usize = tables::SCRIPT_COUNT + 1;
const JPAN: usize = tables::SCRIPT_COUNT + 2;
const KORE: usize = tables::SCRIPT_COUNT + 3;

impl Bits {
    fn set(&mut self, at: usize) {
        self.0[at / 64] |= 1 << (at % 64);
    }

    fn has(&self, at: usize) -> bool {
        (self.0[at / 64] >> (at % 64)) & 1 == 1
    }

    fn and(&self, other: &Bits) -> Bits {
        Bits(core::array::from_fn(|i| self.0[i] & other.0[i]))
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|word| *word == 0)
    }
}

/// A character's augmented script set: every script, or those that it holds.
enum Augmented {
    All,
    Of(Bits),
}

/// The scripts of UAX #31's Table 5, Recommended, by the first version that does not have them.
fn recommended(script: Script, version: UnicodeVersion) -> bool {
    use Script::*;
    match script {
        Arabic | Armenian | Bengali | Cyrillic | Devanagari | Ethiopic | Georgian | Greek
        | Gujarati | Gurmukhi | Hangul | Han | Hebrew | Hiragana | Katakana | Kannada | Khmer
        | Lao | Latin | Malayalam | Myanmar | Oriya | Sinhala | Tamil | Telugu | Thaana | Thai
        | Tibetan => true,
        Bopomofo => version <= UnicodeVersion::V16_0,
        _ => false,
    }
}

/// The scripts of every Script value, to hand out a set of one as a slice.
static EVERY_SCRIPT: [Script; tables::SCRIPT_COUNT] = Script::ALL;

/// The tables of UTS #39 of one version of Unicode, and the rules of that version.
///
/// A `Unicode` answers `Identifier_Status`, `Script_Extensions`, the skeleton and the restriction
/// level from the files of its version. The properties of a character that the rules read beside
/// them, the default ignorables and the scripts among them, are the library's own, of the newest
/// version, as in the free functions of the crate. Forcing a version changes UTS #39's tables and
/// rules and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Unicode {
    version: UnicodeVersion,
}

impl Unicode {
    /// The newest version carried, which is the version of the library's other tables, and so the
    /// one that is its host's.
    #[must_use]
    pub const fn latest() -> Unicode {
        Unicode {
            version: UnicodeVersion::V18_0,
        }
    }

    /// One version, whatever the host is.
    #[must_use]
    pub const fn of(version: UnicodeVersion) -> Unicode {
        Unicode { version }
    }

    /// The version.
    #[must_use]
    pub const fn version(&self) -> UnicodeVersion {
        self.version
    }

    /// Whether the code point has `Identifier_Status=Allowed`.
    #[must_use]
    pub fn is_identifier_allowed(&self, c: char) -> bool {
        let cp = c as u32;
        match self.version {
            UnicodeVersion::V15_0 => tables::identifier_status_0(cp),
            UnicodeVersion::V15_1 => tables::identifier_status_1(cp),
            UnicodeVersion::V16_0 => tables::identifier_status_2(cp),
            UnicodeVersion::V17_0 => tables::identifier_status_3(cp),
            UnicodeVersion::V18_0 => tables::identifier_status_4(cp),
        }
    }

    /// The `Script_Extensions` of a code point: the set that the file of the version lists, or the
    /// character's `Script` alone, which Common, Inherited and Unknown are. In the order of the
    /// scripts.
    #[must_use]
    pub fn script_extensions(&self, c: char) -> &'static [Script] {
        let cp = c as u32;
        let listed = match self.version {
            UnicodeVersion::V15_0 => tables::script_extensions_0(cp),
            UnicodeVersion::V15_1 => tables::script_extensions_1(cp),
            UnicodeVersion::V16_0 => tables::script_extensions_2(cp),
            UnicodeVersion::V17_0 => tables::script_extensions_3(cp),
            UnicodeVersion::V18_0 => tables::script_extensions_4(cp),
        };
        listed.unwrap_or_else(|| {
            let at = usize::from(tables::script(cp));
            &EVERY_SCRIPT[at..=at]
        })
    }

    /// The scripts of a text: the union of the `Script_Extensions` of its characters, without the
    /// characters whose set holds Common or Inherited. In the order of the scripts, each once.
    #[must_use]
    pub fn scripts(&self, text: &str) -> Vec<Script> {
        let mut found = Bits::default();
        for c in text.chars() {
            let set = self.script_extensions(c);
            if set
                .iter()
                .any(|&s| s == Script::Common || s == Script::Inherited)
            {
                continue;
            }
            for &script in set {
                found.set(script.index());
            }
        }
        (0..tables::SCRIPT_COUNT)
            .filter(|&at| found.has(at))
            .map(|at| EVERY_SCRIPT[at])
            .collect()
    }

    /// The skeleton of a text: UTS #39 section 4's `internalSkeleton`. The text in NFD, then from
    /// 15.1 without its default ignorable code points, each character replaced by what
    /// `confusables.txt` of the version maps it to, and the whole in NFD again. Case is not
    /// folded, and nothing is reordered for display.
    #[must_use]
    pub fn skeleton(&self, text: &str) -> String {
        crate::normalization::exact(|| self.skeleton_chars(text))
    }

    fn skeleton_chars<'a>(&self, text: &'a str) -> impl Iterator<Item = char> + 'a {
        let version = self.version.index();
        let drop_ignorable = self.version >= UnicodeVersion::V15_1;
        text.chars()
            .nfd()
            .filter(move |&c| !(drop_ignorable && properties::is_default_ignorable(c)))
            .flat_map(move |c| Prototype::of(version, c))
            .nfd()
    }

    /// Whether two texts are confusable: their skeletons are the same and the texts are not.
    #[must_use]
    pub fn confusable(&self, first: &str, second: &str) -> bool {
        first != second && self.skeleton_chars(first).eq(self.skeleton_chars(second))
    }

    /// A set of names that reports a look-alike of one it holds.
    #[must_use]
    pub fn confusable_scope(&self) -> ConfusableScope {
        ConfusableScope::new(*self)
    }

    /// The first two names of a list that collide: what [`ConfusableScope::add`] first answers, the
    /// names added in order.
    pub fn first_collision<I>(&self, names: I) -> Option<Collision>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let mut scope = self.confusable_scope();
        names.into_iter().find_map(|name| scope.add(name.as_ref()))
    }

    /// The first character of a text that `Identifier_Status` does not allow and that the profile
    /// does not add, as a violation of the rule `RestrictedCharacter` with its index and code
    /// point. U+200C and U+200D are passed over, since a violation of the profile judges them.
    #[must_use]
    pub fn restricted_character(
        &self,
        text: &str,
        profile: &IdentifierProfile,
    ) -> Option<Violation> {
        text.char_indices()
            .find(|&(_, c)| {
                c != ZWNJ && c != ZWJ && !self.is_identifier_allowed(c) && !profile.adds(c)
            })
            .map(|(index, c)| Violation::new(Rule::RestrictedCharacter, Some(index), Some(c)))
    }

    /// The restriction level of a text by its scripts alone, which is never `Unrestricted`.
    #[must_use]
    pub fn restriction_level(&self, text: &str) -> RestrictionLevel {
        if text.is_ascii() {
            return RestrictionLevel::AsciiOnly;
        }
        // The intersection of the sets of every character, and of those that hold no Latin: a
        // `None` is every script, which is what no character has yet narrowed.
        let mut resolved: Option<Bits> = None;
        let mut without_latin: Option<Bits> = None;
        for c in text.chars() {
            let Augmented::Of(set) = self.augmented(c) else {
                continue;
            };
            resolved = Some(resolved.map_or(set, |so_far| so_far.and(&set)));
            if !set.has(Script::Latin.index()) {
                without_latin = Some(without_latin.map_or(set, |so_far| so_far.and(&set)));
            }
        }
        if resolved.is_none_or(|set| !set.is_empty()) {
            return RestrictionLevel::SingleScript;
        }
        let rest = without_latin.unwrap_or_default();
        if rest.has(KORE) || rest.has(HANB) || rest.has(JPAN) {
            return RestrictionLevel::HighlyRestrictive;
        }
        let other = (0..tables::SCRIPT_COUNT).any(|at| {
            let script = EVERY_SCRIPT[at];
            rest.has(at)
                && script != Script::Latin
                && script != Script::Cyrillic
                && script != Script::Greek
                && recommended(script, self.version)
        });
        if other {
            RestrictionLevel::ModeratelyRestrictive
        } else {
            RestrictionLevel::MinimallyRestrictive
        }
    }

    /// The restriction level of a text under a profile: `Unrestricted` where it has a restricted
    /// character under the profile, and otherwise the level by its scripts.
    #[must_use]
    pub fn restriction_level_in(
        &self,
        text: &str,
        profile: &IdentifierProfile,
    ) -> RestrictionLevel {
        if self.restricted_character(text, profile).is_some() {
            RestrictionLevel::Unrestricted
        } else {
            self.restriction_level(text)
        }
    }

    /// Whether the level admits the text: its level is that one or a tighter one. The last two
    /// levels admit every text.
    #[must_use]
    pub fn admits(&self, level: RestrictionLevel, text: &str) -> bool {
        self.restriction_level(text) <= level
    }

    /// As [`admits`](Unicode::admits), or where one of the combinations of scripts covers the text:
    /// each of its characters shares a script with the combination, but those whose set is every
    /// script, which need the combination to hold one. An empty combination covers only a text of
    /// no character. `AsciiOnly` admits ASCII alone, whatever is listed.
    #[must_use]
    pub fn admits_also(&self, level: RestrictionLevel, text: &str, also: &[&[Script]]) -> bool {
        self.admits(level, text)
            || (level != RestrictionLevel::AsciiOnly
                && also
                    .iter()
                    .any(|combination| self.covers(combination, text)))
    }

    /// As [`admits`](Unicode::admits) and, but for `Unrestricted`, where the text has no
    /// restricted character under the profile. It is not asked whether the text is an identifier
    /// of the profile.
    #[must_use]
    pub fn admits_in(
        &self,
        level: RestrictionLevel,
        text: &str,
        profile: &IdentifierProfile,
    ) -> bool {
        self.admits(level, text)
            && (level == RestrictionLevel::Unrestricted
                || self.restricted_character(text, profile).is_none())
    }

    /// Whether the scripts cover every character of the text.
    fn covers(&self, combination: &[Script], text: &str) -> bool {
        text.chars().all(|c| match self.augmented(c) {
            Augmented::All => !combination.is_empty(),
            Augmented::Of(set) => combination.iter().any(|script| set.has(script.index())),
        })
    }

    /// A character's augmented script set, UTS #39 section 5.1: its `Script_Extensions`, with the
    /// writing systems that hold several scripts added, and every script where it holds Common or
    /// Inherited.
    fn augmented(&self, c: char) -> Augmented {
        let set = self.script_extensions(c);
        let mut bits = Bits::default();
        for &script in set {
            if script == Script::Common || script == Script::Inherited {
                return Augmented::All;
            }
            bits.set(script.index());
        }
        // What each rule asks is the set as it was listed.
        let listed = bits;
        let has = |script: Script| listed.has(script.index());
        let hntl = self.version >= UnicodeVersion::V18_0;
        if has(Script::Han) {
            bits.set(HANB);
            bits.set(JPAN);
            bits.set(KORE);
            if hntl {
                bits.set(HNTL);
            }
        }
        if has(Script::Hiragana) || has(Script::Katakana) {
            bits.set(JPAN);
        }
        if has(Script::Hangul) {
            bits.set(KORE);
        }
        if has(Script::Bopomofo) {
            bits.set(HANB);
        }
        if hntl && has(Script::Latin) {
            bits.set(HNTL);
        }
        Augmented::Of(bits)
    }
}

/// What `confusables.txt` maps a character to: the character itself where it lists none.
enum Prototype {
    One(Option<char>),
    Many(core::slice::Iter<'static, char>),
}

impl Prototype {
    fn of(version: usize, c: char) -> Prototype {
        match tables::confusable(version, c as u32) {
            Some(target) => Prototype::Many(target.iter()),
            None => Prototype::One(Some(c)),
        }
    }
}

impl Iterator for Prototype {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            Prototype::One(one) => one.take(),
            Prototype::Many(many) => many.next().copied(),
        }
    }
}
