//! UTS #39 held to a second reading: skeletons, confusable names, scripts, restriction levels and
//! the restricted characters, over every short text of a chosen alphabet and over random ones.
//! The reading is written from the standard and `ucd/`, and shares nothing with the library.

mod support;

use std::collections::{BTreeMap, BTreeSet};

use ltr8_unicode_identifier::{
    Base, IdentifierProfile, RestrictionLevel, Script, Unicode, UnicodeVersion,
};
use support::{Random, VERSIONS, chars, confusables, extensions, flagged, long_names, valued};
use unicode_normalization::UnicodeNormalization;

/// One version, read a second time.
struct Reference {
    index: usize,
    confusables: BTreeMap<char, String>,
    extensions: BTreeMap<usize, Vec<String>>,
    scripts: Vec<String>,
    ignorable: Vec<bool>,
    allowed: Vec<bool>,
}

const RECOMMENDED: [&str; 28] = [
    "Arabic",
    "Armenian",
    "Bengali",
    "Cyrillic",
    "Devanagari",
    "Ethiopic",
    "Georgian",
    "Greek",
    "Gujarati",
    "Gurmukhi",
    "Hangul",
    "Han",
    "Hebrew",
    "Hiragana",
    "Katakana",
    "Kannada",
    "Khmer",
    "Lao",
    "Latin",
    "Malayalam",
    "Myanmar",
    "Oriya",
    "Sinhala",
    "Tamil",
    "Telugu",
    "Thaana",
    "Thai",
    "Tibetan",
];

impl Reference {
    fn of(index: usize) -> Reference {
        let version = VERSIONS[index];
        Reference {
            index,
            confusables: confusables(version),
            extensions: extensions(version),
            scripts: valued("18.0.0", "Scripts.txt", "Unknown", &long_names("sc")),
            ignorable: flagged(
                "18.0.0",
                "DerivedCoreProperties.txt",
                "Default_Ignorable_Code_Point",
            ),
            allowed: flagged(version, "IdentifierStatus.txt", "Allowed"),
        }
    }

    fn skeleton(&self, text: &str) -> String {
        let mut text: String = text.nfd().collect();
        if self.index >= 1 {
            text.retain(|c| !self.ignorable[c as usize]);
        }
        let mapped: String = text
            .chars()
            .flat_map(|c| match self.confusables.get(&c) {
                Some(target) => target.chars().collect::<Vec<_>>(),
                None => vec![c],
            })
            .collect();
        mapped.nfd().collect()
    }

    /// The augmented script set of a character, `None` for every script.
    fn augmented(&self, c: char) -> Option<BTreeSet<String>> {
        let mut set: BTreeSet<String> = match self.extensions.get(&(c as usize)) {
            Some(set) => set.iter().cloned().collect(),
            None => BTreeSet::from([self.scripts[c as usize].clone()]),
        };
        if set.contains("Common") || set.contains("Inherited") {
            return None;
        }
        let has = |name: &str| set.contains(name);
        let (han, hira_kana, hangul, bopo, latin) = (
            has("Han"),
            has("Hiragana") || has("Katakana"),
            has("Hangul"),
            has("Bopomofo"),
            has("Latin"),
        );
        if han {
            set.extend(["Hanb", "Jpan", "Kore"].map(String::from));
            if self.index >= 4 {
                set.insert("Hntl".into());
            }
        }
        if hira_kana {
            set.insert("Jpan".into());
        }
        if hangul {
            set.insert("Kore".into());
        }
        if bopo {
            set.insert("Hanb".into());
        }
        if latin && self.index >= 4 {
            set.insert("Hntl".into());
        }
        Some(set)
    }

    fn level(&self, text: &str) -> RestrictionLevel {
        if text.chars().all(|c| (c as u32) < 0x80) {
            return RestrictionLevel::AsciiOnly;
        }
        let sets: Vec<BTreeSet<String>> = text.chars().filter_map(|c| self.augmented(c)).collect();
        let meet = |sets: &[&BTreeSet<String>]| -> Option<BTreeSet<String>> {
            let mut iter = sets.iter();
            let first = (*iter.next()?).clone();
            Some(iter.fold(first, |so_far, set| {
                so_far.intersection(set).cloned().collect()
            }))
        };
        let all: Vec<&BTreeSet<String>> = sets.iter().collect();
        if meet(&all).is_none_or(|set| !set.is_empty()) {
            return RestrictionLevel::SingleScript;
        }
        let rest: Vec<&BTreeSet<String>> = sets.iter().filter(|s| !s.contains("Latin")).collect();
        let rest = meet(&rest).unwrap_or_default();
        if ["Jpan", "Hanb", "Kore"]
            .iter()
            .any(|name| rest.contains(*name))
        {
            return RestrictionLevel::HighlyRestrictive;
        }
        let recommended =
            |name: &str| RECOMMENDED.contains(&name) || (name == "Bopomofo" && self.index <= 2);
        if rest.iter().any(|name| {
            recommended(name) && !["Latin", "Cyrillic", "Greek"].contains(&name.as_str())
        }) {
            RestrictionLevel::ModeratelyRestrictive
        } else {
            RestrictionLevel::MinimallyRestrictive
        }
    }

    fn restricted(&self, text: &str, profile: &IdentifierProfile) -> Option<(usize, char)> {
        text.char_indices().find(|&(_, c)| {
            c != '\u{200C}' && c != '\u{200D}' && !self.allowed[c as usize] && !profile.adds(c)
        })
    }
}

/// The characters that the short texts are made of: confusables of each kind, the scripts that
/// make levels differ, marks, joiners, default ignorables, and ones that the files do not list.
const ALPHABET: &str = "aAbo\u{3b1}\u{3bf}\u{43e}\u{430}\u{5d0}\u{627}\u{905}\u{e01}\u{4e00}\u{3042}\u{30a2}\
\u{ac00}\u{3105}\u{0301}\u{0323}\u{200C}\u{200D}\u{ad}\u{2065}\u{ff0d}0_-\u{2d}\u{fe0f}\u{f900}\u{1f600}\
\u{0131}\u{2160}\u{ff21}\u{1d400}\u{fdfa}\u{1c4}\u{3a9}\u{2126}\u{e9}\u{338}";

fn all_versions() -> Vec<(Unicode, Reference)> {
    UnicodeVersion::ALL
        .iter()
        .enumerate()
        .map(|(index, version)| (Unicode::of(*version), Reference::of(index)))
        .collect()
}

fn alphabet_texts(longest: usize) -> Vec<String> {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let mut texts = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..longest {
        let mut next = Vec::new();
        for text in &layer {
            for &c in &alphabet {
                next.push(format!("{text}{c}"));
            }
        }
        texts.extend(next.iter().cloned());
        layer = next;
    }
    texts
}

fn random_texts(count: usize, seed: u64) -> Vec<String> {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let every: Vec<char> = chars().map(|(_, c)| c).step_by(97).collect();
    let mut random = Random(seed);
    (0..count)
        .map(|_| {
            let length = random.below(9);
            (0..length)
                .map(|_| {
                    if random.below(4) == 0 {
                        every[random.below(every.len())]
                    } else {
                        alphabet[random.below(alphabet.len())]
                    }
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_skeleton_of_every_character_is_that_of_the_second_reading() {
    for (library, reference) in all_versions() {
        let mut changed = 0;
        for (_, c) in chars() {
            let text = c.to_string();
            let expected = reference.skeleton(&text);
            assert_eq!(
                library.skeleton(&text),
                expected,
                "{:?} U+{:04X}",
                library.version(),
                c as u32
            );
            changed += usize::from(expected != text);
        }
        assert!(changed > 6000, "{:?}: {changed}", library.version());
    }
}

#[test]
fn skeletons_and_confusables_of_short_and_random_texts() {
    let mut texts = alphabet_texts(3);
    texts.extend(random_texts(20_000, 39));
    for (library, reference) in all_versions() {
        for pair in texts.windows(2) {
            let (first, second) = (&pair[0], &pair[1]);
            let skeleton = reference.skeleton(first);
            assert_eq!(
                library.skeleton(first),
                skeleton,
                "{:?} {first:?}",
                library.version()
            );
            let expected = first != second && skeleton == reference.skeleton(second);
            assert_eq!(
                library.confusable(first, second),
                expected,
                "{first:?} {second:?}"
            );
        }
    }
}

#[test]
fn confusables_that_the_documents_name() {
    let latest = Unicode::latest();
    // `docs/answers.md`: a Cyrillic o and a Latin o, and the letter O and the digit zero.
    assert!(latest.confusable("o", "\u{43e}"));
    assert!(latest.confusable("paypal", "p\u{430}ypal"));
    assert!(
        !latest.confusable("a", "a"),
        "a text is not confusable with itself"
    );
    assert!(!latest.confusable("a", "b"));
    assert_eq!(latest.skeleton(""), "");
}

#[test]
fn restriction_levels_of_every_short_text_and_random_ones() {
    let mut texts = alphabet_texts(3);
    texts.extend(random_texts(30_000, 7));
    let mut seen = BTreeSet::new();
    for (library, reference) in all_versions() {
        for text in &texts {
            let level = reference.level(text);
            seen.insert(format!("{level:?}"));
            assert_eq!(
                library.restriction_level(text),
                level,
                "{:?} {text:?}",
                library.version()
            );
            // `admits` is true for the level and every looser one, and false for a tighter one.
            for &asked in RestrictionLevel::ALL {
                assert_eq!(
                    library.admits(asked, text),
                    level <= asked,
                    "{asked:?} {text:?}"
                );
            }
        }
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
}

#[test]
fn a_restricted_character_is_the_first_that_neither_is_allowed_nor_added() {
    let profiles = [
        IdentifierProfile::builder().build().unwrap(),
        IdentifierProfile::builder()
            .continue_base(Base::Ascii)
            .continue_add("\u{0301}\u{ff0d}")
            .build()
            .unwrap(),
        IdentifierProfile::builder()
            .start_add("\u{1f600}")
            .medial("\u{2d}")
            .build()
            .unwrap(),
    ];
    let mut texts = alphabet_texts(2);
    texts.extend(random_texts(5000, 11));
    for (library, reference) in all_versions() {
        for profile in &profiles {
            for text in &texts {
                let expected = reference.restricted(text, profile);
                let found = library
                    .restricted_character(text, profile)
                    .map(|v| (v.index.unwrap(), v.code_point.unwrap()));
                assert_eq!(found, expected, "{:?} {text:?}", library.version());
                let level = if expected.is_some() {
                    RestrictionLevel::Unrestricted
                } else {
                    reference.level(text)
                };
                assert_eq!(library.restriction_level_in(text, profile), level);
                for &asked in RestrictionLevel::ALL {
                    let by_scripts = reference.level(text) <= asked;
                    let wanted = by_scripts
                        && (asked == RestrictionLevel::Unrestricted || expected.is_none());
                    assert_eq!(
                        library.admits_in(asked, text, profile),
                        wanted,
                        "{asked:?} {text:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn combinations_cover_a_text_where_each_character_shares_a_script() {
    let library = Unicode::latest();
    let reference = Reference::of(4);
    let combinations: [&[Script]; 6] = [
        &[],
        &[Script::Latin],
        &[Script::Latin, Script::Cyrillic],
        &[Script::Han],
        &[Script::Hiragana, Script::Katakana],
        &[Script::Greek, Script::Hebrew, Script::Arabic],
    ];
    let mut texts = alphabet_texts(2);
    texts.extend(random_texts(5000, 5));
    for text in &texts {
        for combination in combinations {
            let names: Vec<&str> = combination.iter().map(|s| s.name()).collect();
            let covers = text.chars().all(|c| match reference.augmented(c) {
                None => !names.is_empty(),
                Some(set) => names.iter().any(|name| set.contains(*name)),
            });
            for &asked in RestrictionLevel::ALL {
                let wanted = reference.level(text) <= asked
                    || (asked != RestrictionLevel::AsciiOnly && covers);
                assert_eq!(
                    library.admits_also(asked, text, &[combination]),
                    wanted,
                    "{asked:?} {text:?} {names:?}"
                );
            }
        }
    }
}

#[test]
fn scripts_of_a_text_are_those_of_its_characters_with_the_extensions() {
    let library = Unicode::latest();
    let reference = Reference::of(4);
    let mut texts = alphabet_texts(2);
    texts.extend(random_texts(5000, 3));
    for text in &texts {
        let mut expected: BTreeSet<String> = BTreeSet::new();
        for c in text.chars() {
            let set: Vec<String> = match reference.extensions.get(&(c as usize)) {
                Some(set) => set.clone(),
                None => vec![reference.scripts[c as usize].clone()],
            };
            // The characters whose set holds Common or Inherited are passed over.
            if !set
                .iter()
                .any(|name| name == "Common" || name == "Inherited")
            {
                expected.extend(set);
            }
        }
        let found: BTreeSet<String> = library
            .scripts(text)
            .iter()
            .map(|s| s.name().to_owned())
            .collect();
        assert_eq!(found, expected, "{text:?}");
    }
}

/// Names collide where their skeletons are the same, and the second to be added is reported with
/// the first it collides with.
#[test]
fn the_first_collision_of_a_list_is_the_first_name_whose_skeleton_was_seen() {
    let mut random = Random(99);
    let pool = [
        "o",
        "\u{43e}",
        "0",
        "O",
        "a",
        "\u{430}",
        "ab",
        "a\u{430}b",
        "l",
        "1",
        "I",
        "\u{131}",
        "x",
        "xx",
        "",
    ];
    for (library, reference) in all_versions() {
        for _ in 0..4000 {
            let names: Vec<&str> = (0..random.below(6))
                .map(|_| pool[random.below(pool.len())])
                .collect();
            let mut seen: BTreeMap<String, &str> = BTreeMap::new();
            let mut expected = None;
            for (at, name) in names.iter().enumerate() {
                let skeleton = reference.skeleton(name);
                if let Some(first) = seen.get(&skeleton) {
                    // A repeat of the name that is kept answers nothing.
                    if first == name {
                        continue;
                    }
                    expected = Some((first.to_string(), name.to_string(), at));
                    break;
                }
                seen.insert(skeleton, name);
            }
            let found = library.first_collision(names.iter());
            match (found, expected) {
                (None, None) => {}
                (Some(found), Some((first, second, _))) => {
                    assert_eq!(
                        (found.first.as_str(), found.second.as_str()),
                        (first.as_str(), second.as_str()),
                        "{names:?}"
                    );
                }
                (found, expected) => panic!("{names:?}: {found:?} against {expected:?}"),
            }
        }
    }
}

/// A scope reports a look-alike of a name it holds, never the name itself, and nothing for a name
/// that looks like none.
#[test]
fn a_scope_reports_a_look_alike_and_never_the_name_itself() {
    let unicode = Unicode::latest();
    let mut scope = unicode.confusable_scope();
    assert!(scope.is_empty());
    assert_eq!(scope.add("paypal"), None);
    assert_eq!(scope.len(), 1);
    assert_eq!(scope.look_alike("paypal"), None, "the name itself");
    assert_eq!(scope.look_alike("p\u{430}ypal"), Some("paypal"));
    assert_eq!(scope.look_alike("other"), None);
    assert_eq!(scope.add("paypal"), None, "a repeat of a name kept");
    assert_eq!(scope.len(), 1);
    let collision = scope.add("p\u{430}ypal").expect("a collision");
    assert_eq!(
        (collision.first.as_str(), collision.second.as_str()),
        ("paypal", "p\u{430}ypal")
    );
    assert_eq!(scope.len(), 1, "the name that collides is not kept");
}

/// Every character of a text is read, past the 64th as before it.
#[test]
fn a_text_is_read_to_its_end() {
    let unicode = Unicode::latest();
    let profile = IdentifierProfile::builder().build().unwrap();
    for length in [1, 63, 64, 65, 100, 129, 1000] {
        let latin = "a".repeat(length);
        let greek = format!("{latin}\u{3b1}");
        assert_eq!(
            unicode.scripts(&greek),
            [Script::Greek, Script::Latin],
            "{length}"
        );
        assert_eq!(unicode.scripts(&latin), [Script::Latin]);
        let cyrillic = format!("{latin}\u{43e}");
        assert_eq!(
            unicode.restriction_level(&cyrillic),
            RestrictionLevel::MinimallyRestrictive,
            "{length}"
        );
        let han = format!("{latin}\u{4e00}");
        assert_eq!(
            // Latin and Han share Hntl from 18.0, so the tighter version of the two is asked.
            Unicode::of(UnicodeVersion::V17_0).restriction_level(&han),
            RestrictionLevel::HighlyRestrictive,
            "{length}"
        );
        assert!(!unicode.admits(RestrictionLevel::SingleScript, &cyrillic));
        assert_eq!(
            unicode.restriction_level(&han),
            RestrictionLevel::SingleScript
        );
        let restricted = format!("{latin}\u{2028}");
        assert_eq!(
            unicode
                .restricted_character(&restricted, &profile)
                .map(|v| (v.index, v.code_point)),
            Some((Some(length), Some('\u{2028}'))),
            "{length}"
        );
        assert_eq!(
            unicode.restriction_level_in(&restricted, &profile),
            RestrictionLevel::Unrestricted
        );
        assert_eq!(unicode.skeleton(&cyrillic), format!("{latin}o"), "{length}");
        assert!(unicode.confusable(&cyrillic, &format!("{latin}o")));
    }
}
