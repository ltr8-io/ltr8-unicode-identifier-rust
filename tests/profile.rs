//! A profile's judgement of a text, the end of an identifier, and a joiner's context, held to a
//! second reading written from `docs/answers.md` and UTS #39 section 3.1.1.1. The contexts are
//! read by trying every split, as a regular expression backtracks, where the library walks once.

mod support;

use std::collections::BTreeSet;

use ltr8_unicode_identifier::{
    Base, IdentifierProfile, Normalization, Rule, is_xid_continue, is_xid_start, joiner_permitted,
};
use support::{Joining, Random, chars, joining};
use unicode_normalization::UnicodeNormalization;

const ZWNJ: char = '\u{200C}';
const ZWJ: char = '\u{200D}';

struct Reading {
    data: Joining,
}

impl Reading {
    fn new() -> Reading {
        Reading { data: joining() }
    }

    fn letter(&self, c: char) -> bool {
        self.data.category[c as usize].ends_with("_Letter")
    }
    fn mark(&self, c: char) -> bool {
        self.data.category[c as usize] == "Nonspacing_Mark"
    }
    fn mark1(&self, c: char) -> bool {
        self.mark(c) && self.data.class[c as usize] != 0
    }
    fn virama(&self, c: char) -> bool {
        self.data.class[c as usize] == 9
    }
    fn transparent(&self, c: char) -> bool {
        self.data.joining[c as usize] == "Transparent"
    }
    fn left(&self, c: char) -> bool {
        ["Dual_Joining", "Left_Joining"].contains(&self.data.joining[c as usize].as_str())
    }
    fn right(&self, c: char) -> bool {
        ["Dual_Joining", "Right_Joining"].contains(&self.data.joining[c as usize].as_str())
    }

    /// Whether the characters of a match are of one script, Common and Inherited aside.
    fn one_script(&self, matched: &[char]) -> bool {
        let scripts: BTreeSet<&str> = matched
            .iter()
            .map(|&c| self.data.script[c as usize].as_str())
            .filter(|s| *s != "Common" && *s != "Inherited")
            .collect();
        scripts.len() <= 1
    }

    /// The joiner at `at`, tried against each context by every split of the characters beside it.
    fn permitted(&self, chars: &[char], at: usize) -> bool {
        let joiner = chars[at];
        let before = &chars[..at];
        let after = &chars[at + 1..];
        if joiner != ZWNJ && joiner != ZWJ {
            return false;
        }
        // The runs of transparent characters beside the joiner, each length tried.
        if joiner == ZWNJ {
            for t1 in 0..=before.len() {
                if !before[before.len() - t1..]
                    .iter()
                    .all(|&c| self.transparent(c))
                {
                    break;
                }
                let Some(&lj) = before.len().checked_sub(t1 + 1).map(|n| &before[n]) else {
                    continue;
                };
                if !self.left(lj) {
                    continue;
                }
                for t2 in 0..=after.len() {
                    if !after[..t2].iter().all(|&c| self.transparent(c)) {
                        break;
                    }
                    let Some(&rj) = after.get(t2) else { continue };
                    if !self.right(rj) {
                        continue;
                    }
                    let mut matched = vec![lj];
                    matched.extend(&before[before.len() - t1..]);
                    matched.push(joiner);
                    matched.extend(&after[..=t2]);
                    if self.one_script(&matched) {
                        return true;
                    }
                }
            }
        }
        // The conjunct: $L $M* $V $M1* joiner, and for a ZWNJ $M1* $L.
        for m1 in 0..=before.len() {
            if !before[before.len() - m1..].iter().all(|&c| self.mark1(c)) {
                break;
            }
            let Some(v) = before.len().checked_sub(m1 + 1) else {
                continue;
            };
            if !self.virama(before[v]) {
                continue;
            }
            for m in 0..=v {
                if !before[v - m..v].iter().all(|&c| self.mark(c)) {
                    break;
                }
                let Some(l) = v.checked_sub(m + 1) else {
                    continue;
                };
                if !self.letter(before[l]) {
                    continue;
                }
                let head = &before[l..];
                if joiner == ZWJ {
                    let next_ok = after
                        .first()
                        .is_none_or(|&c| !self.data.dependent[c as usize]);
                    if next_ok && self.one_script(&[head, &[joiner]].concat()) {
                        return true;
                    }
                    continue;
                }
                for a in 0..=after.len() {
                    if !after[..a].iter().all(|&c| self.mark1(c)) {
                        break;
                    }
                    let Some(&letter) = after.get(a) else {
                        continue;
                    };
                    if !self.letter(letter) {
                        continue;
                    }
                    let matched = [head, &[joiner], &after[..=a]].concat();
                    if self.one_script(&matched) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// The characters of the short texts: joiners, the letters and marks that make the contexts, from
/// scripts that differ, and the characters a profile treats in its own ways.
const ALPHABET: &str = "a\u{3b1}\u{43e}\u{628}\u{627}\u{64e}\u{645}\u{200C}\u{200D}\u{915}\u{937}\u{94d}\
\u{93c}\u{93e}\u{9b8}\u{9cd}\u{11f41}\u{11f33}\u{301}\u{5b0}\u{1f}-_0\u{ad}\u{2d}\u{ff0d}\u{e9}\u{1f600}";

fn texts(longest: usize, random: usize, seed: u64) -> Vec<String> {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let mut found = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..longest {
        let mut next = Vec::new();
        for text in &layer {
            for &c in &alphabet {
                next.push(format!("{text}{c}"));
            }
        }
        found.extend(next.iter().cloned());
        layer = next;
    }
    let mut generator = Random(seed);
    for _ in 0..random {
        let length = 1 + generator.below(10);
        found.push(
            (0..length)
                .map(|_| alphabet[generator.below(alphabet.len())])
                .collect(),
        );
    }
    found
}

#[test]
fn a_joiner_is_permitted_where_a_context_matches_after_every_split() {
    let reading = Reading::new();
    let mut permitted = 0;
    let mut refused = 0;
    for text in texts(4, 30_000, 1) {
        // The caller's to see to: a text in NFC.
        let nfc: String = text.nfc().collect();
        let chars: Vec<char> = nfc.chars().collect();
        for (n, c) in nfc.char_indices() {
            let expected = reading.permitted(&chars, nfc[..n].chars().count());
            assert_eq!(joiner_permitted(&nfc, n), expected, "{nfc:?} at {n}");
            if c == ZWNJ || c == ZWJ {
                if expected {
                    permitted += 1
                } else {
                    refused += 1
                }
            }
        }
    }
    assert!(
        permitted > 500 && refused > 500,
        "{permitted} permitted, {refused} refused"
    );
}

/// The contexts as the standard gives them: the index is of the joiner, in bytes.
#[test]
fn the_contexts_of_the_standard_hold() {
    let at = |text: &str| text.find(['\u{200C}', '\u{200D}']).expect("a joiner");
    let permitted = |text: &str| joiner_permitted(text, at(text));
    // A1: Arabic beh, ZWNJ, meem: a dual joining letter on each side.
    assert!(permitted("\u{628}\u{200C}\u{645}"));
    // A transparent mark between them makes no difference.
    assert!(permitted("\u{628}\u{64e}\u{200C}\u{64e}\u{645}"));
    // Latin letters join nothing.
    assert!(!permitted("a\u{200C}b"));
    // A2 and B: Devanagari ka, virama, joiner.
    assert!(permitted("\u{915}\u{94d}\u{200D}"));
    assert!(permitted("\u{915}\u{94d}\u{200C}\u{937}"));
    assert!(
        !permitted("\u{915}\u{94d}\u{200D}\u{93e}"),
        "a dependent vowel follows"
    );
    // The letter and the virama are of two scripts.
    assert!(!permitted("\u{915}\u{9cd}\u{200D}"));
    // Any other character at the index is not permitted.
    assert!(!joiner_permitted("\u{915}\u{94d}", 0));
}

#[test]
#[should_panic(expected = "no character of the text")]
fn an_index_at_the_end_of_the_text_is_the_callers_error() {
    let _ = joiner_permitted("a", 1);
}

#[test]
#[should_panic(expected = "no character of the text")]
fn an_index_inside_a_character_is_the_callers_error() {
    let _ = joiner_permitted("\u{e9}", 1);
}

/// A profile made of the pieces that differ in what they refuse.
fn profiles() -> Vec<IdentifierProfile> {
    let make = |build: fn(
        ltr8_unicode_identifier::IdentifierProfileBuilder,
    ) -> ltr8_unicode_identifier::IdentifierProfileBuilder| {
        build(IdentifierProfile::builder()).build().unwrap()
    };
    vec![
        make(|b| b),
        make(|b| b.normalization(Normalization::None)),
        make(|b| b.normalization(Normalization::Nfd)),
        make(|b| b.normalization(Normalization::NfkcCasefold)),
        make(|b| {
            b.normalization(Normalization::AsciiCasefold)
                .continue_base(Base::Ascii)
        }),
        make(|b| b.medial("-\u{ff0d}")),
        make(|b| {
            b.medial("-")
                .continue_add("-")
                .start_base(Base::Id)
                .continue_base(Base::Id)
                .exclude("-")
                .normalization(Normalization::None)
        }),
        make(|b| b.start_add("_\u{1f600}").exclude("a")),
        make(|b| {
            b.start_base(Base::Ascii)
                .continue_base(Base::None)
                .continue_add("0")
        }),
        make(|b| {
            b.start_base(Base::None)
                .start_add("a\u{628}")
                .continue_base(Base::None)
                .continue_add("a0\u{628}")
                .medial("_")
        }),
        make(|b| b.exclude("\u{200C}").normalization(Normalization::Nfkc)),
    ]
}

fn form(profile: &IdentifierProfile, text: &str) -> String {
    match profile.normalization() {
        Normalization::None => text.to_owned(),
        Normalization::Nfc => text.nfc().collect(),
        Normalization::Nfd => text.nfd().collect(),
        Normalization::Nfkc => text.nfkc().collect(),
        Normalization::Nfkd => text.nfkd().collect(),
        Normalization::AsciiCasefold => text.to_ascii_lowercase(),
        Normalization::NfkcCasefold => {
            let folded: String = text.nfd().flat_map(fold).collect();
            folded.nfc().collect()
        }
        other => panic!("{other:?}"),
    }
}

/// NFKC_CF of one character by the second reading of `DerivedNormalizationProps.txt`.
fn fold(c: char) -> Vec<char> {
    use std::sync::OnceLock;
    static MAP: OnceLock<std::collections::BTreeMap<u32, String>> = OnceLock::new();
    let map = MAP.get_or_init(support::nfkc_cf);
    match map.get(&(c as u32)) {
        Some(target) => target.chars().collect(),
        None => vec![c],
    }
}

struct Judged {
    rule: Rule,
    index: Option<usize>,
}

fn reference_violation(
    reading: &Reading,
    profile: &IdentifierProfile,
    text: &str,
) -> Option<Judged> {
    let whole = |rule| Some(Judged { rule, index: None });
    if text.is_empty() {
        return whole(Rule::Empty);
    }
    if form(profile, text) != text {
        return whole(Rule::NotNormalized);
    }
    let all: Vec<(usize, char)> = text.char_indices().collect();
    let plain: Vec<char> = text.chars().collect();
    let mut previous_medial = false;
    for (n, &(index, c)) in all.iter().enumerate() {
        let start = |c| profile.is_start(c);
        let continues = |c| profile.is_continue(c);
        let medial = |c| profile.is_medial(c);
        let judged = |rule| {
            Some(Judged {
                rule,
                index: Some(index),
            })
        };
        if n == 0 {
            if !start(c) {
                return judged(Rule::NotStartCharacter);
            }
            previous_medial = false;
            continue;
        }
        if medial(c) {
            if previous_medial {
                return judged(Rule::MedialAfterMedial);
            }
            previous_medial = true;
            continue;
        }
        if !continues(c) {
            return judged(Rule::NotIdentifierCharacter);
        }
        if (c == ZWNJ || c == ZWJ) && !reading.permitted(&plain, n) {
            return judged(Rule::JoinerOutOfContext);
        }
        previous_medial = false;
    }
    if previous_medial {
        let &(index, _) = all.last().unwrap();
        return Some(Judged {
            rule: Rule::MedialAtEnd,
            index: Some(index),
        });
    }
    None
}

#[test]
fn a_profile_judges_a_text_as_the_second_reading_does() {
    let reading = Reading::new();
    let mut verdicts: BTreeSet<&str> = BTreeSet::new();
    let mut accepted = 0;
    let texts = texts(3, 20_000, 2);
    for (n, profile) in profiles().iter().enumerate() {
        for text in &texts {
            let expected = reference_violation(&reading, profile, text);
            let found = profile.violation(text);
            match (&found, &expected) {
                (None, None) => accepted += 1,
                (Some(found), Some(expected)) => {
                    assert_eq!(
                        (found.rule, found.index),
                        (expected.rule, expected.index),
                        "profile {n} {text:?}"
                    );
                    verdicts.insert(found.rule.name());
                }
                _ => panic!(
                    "profile {n} {text:?}: {found:?} against {:?}",
                    expected.map(|e| e.rule)
                ),
            }
            if let (Some(found), Some(index)) = (&found, expected.as_ref().and_then(|e| e.index)) {
                assert_eq!(found.code_point, text[index..].chars().next());
            }
        }
    }
    assert!(accepted > 1000, "{accepted}");
    assert_eq!(
        verdicts,
        BTreeSet::from([
            "EMPTY",
            "JOINER_OUT_OF_CONTEXT",
            "MEDIAL_AFTER_MEDIAL",
            "MEDIAL_AT_END",
            "NOT_IDENTIFIER_CHARACTER",
            "NOT_NORMALIZED",
            "NOT_START_CHARACTER"
        ])
    );
}

#[test]
fn the_end_of_an_identifier_is_the_end_of_the_longest_run_of_its_shape() {
    let profiles = profiles();
    for (n, profile) in profiles.iter().enumerate() {
        for text in texts(3, 5000, 3) {
            for (from, _) in text
                .char_indices()
                .chain(std::iter::once((text.len(), ' ')))
            {
                let rest: Vec<(usize, char)> = text[from..].char_indices().collect();
                let expected = match rest.first() {
                    Some(&(_, c)) if profile.is_start(c) => {
                        // The longest prefix with the shape: try each end, longest first.
                        let mut best = from + c.len_utf8();
                        for end in (1..=rest.len()).rev() {
                            let run: Vec<char> = rest[..end].iter().map(|&(_, c)| c).collect();
                            if shaped(profile, &run) {
                                best =
                                    from + rest.get(end).map_or(text.len() - from, |&(at, _)| at);
                                break;
                            }
                        }
                        best
                    }
                    _ => from,
                };
                assert_eq!(
                    profile.identifier_end(&text, from),
                    expected,
                    "profile {n} {text:?} {from}"
                );
            }
        }
    }
}

/// Whether the characters are `Start Continue* (Medial Continue+)*`.
fn shaped(profile: &IdentifierProfile, run: &[char]) -> bool {
    let Some((&first, rest)) = run.split_first() else {
        return false;
    };
    if !profile.is_start(first) {
        return false;
    }
    let mut medial = false;
    for &c in rest {
        if profile.is_medial(c) {
            if medial {
                return false;
            }
            medial = true;
        } else if profile.is_continue(c) {
            medial = false;
        } else {
            return false;
        }
    }
    !medial
}

#[test]
fn start_and_continue_are_the_sets_of_the_documents() {
    for profile in profiles() {
        for (_, c) in chars().step_by(7) {
            assert_eq!(
                profile.is_identifier_character(c),
                profile.is_start(c) || profile.is_continue(c) || profile.is_medial(c)
            );
        }
    }
    let plain = IdentifierProfile::builder().build().unwrap();
    for (_, c) in chars() {
        assert_eq!(plain.is_start(c), is_xid_start(c));
        assert_eq!(plain.is_continue(c), is_xid_continue(c));
        assert!(!plain.is_medial(c) && !plain.adds(c));
    }
}

#[test]
fn an_incoherent_profile_is_refused_with_everything_wrong_with_it_in_order() {
    let found = IdentifierProfile::builder()
        .start_base(Base::None)
        .medial("a\u{ad}")
        .continue_add("\u{ad}\u{0}")
        .start_add("\u{20}\u{a0}")
        .build()
        .expect_err("incoherent");
    let named: Vec<(&str, Option<char>)> = found
        .violations()
        .iter()
        .map(|v| (v.rule.name(), v.code_point))
        .collect();
    // `a` and U+00AD are Continue characters by the base XID, and U+00AD is default ignorable. The
    // additions are gone through start, continue, then medial, each in the order of its code
    // points, and the empty start set is not one of them: U+0020 and U+00A0 are Start here.
    assert_eq!(
        named,
        [
            ("MEDIAL_ALSO_START_OR_CONTINUE", Some('a')),
            ("MEDIAL_ALSO_START_OR_CONTINUE", Some('\u{ad}')),
            ("INVISIBLE_ADDITION", Some('\u{a0}')),
            ("INVISIBLE_ADDITION", Some('\0')),
            ("INVISIBLE_ADDITION", Some('\u{ad}')),
            ("INVISIBLE_ADDITION", Some('\u{ad}')),
        ]
    );
    let empty = IdentifierProfile::builder()
        .start_base(Base::None)
        .build()
        .expect_err("empty");
    assert_eq!(empty.violations()[0].rule.name(), "EMPTY_START_SET");
    assert_eq!(empty.violations()[0].code_point, None);
}

/// A profile adds a character where its Start additions, its Continue additions or its medial
/// characters hold it, excluded or not, and a base alone adds nothing.
#[test]
fn a_profile_adds_what_it_holds_in_any_of_its_three_sets() {
    let profile = IdentifierProfile::builder()
        .start_add("$")
        .continue_add("#")
        .medial("-")
        .exclude("$")
        .build()
        .unwrap();
    for (c, adds) in [
        ('$', true),
        ('#', true),
        ('-', true),
        ('a', false),
        ('_', false),
        ('0', false),
    ] {
        assert_eq!(profile.adds(c), adds, "{c:?}");
    }
    assert!(!profile.is_start('$'), "excluded, and still added");
    assert!(!IdentifierProfile::builder().build().unwrap().adds('a'));
}

/// A set is a text whose order and repetitions mean nothing: two profiles made of the same
/// characters are equal and hash alike, and each set is answered in the order of its code points.
#[test]
fn a_profile_is_made_of_sets_whose_order_and_repetition_mean_nothing() {
    use std::hash::{BuildHasher, RandomState};
    let one = IdentifierProfile::builder()
        .start_add("ab")
        .continue_add("#$")
        .medial("-+")
        .exclude("zy")
        .build()
        .unwrap();
    let two = IdentifierProfile::builder()
        .start_add("bbaa")
        .continue_add("$#$#")
        .medial("+-+")
        .exclude("yzzy")
        .build()
        .unwrap();
    assert_eq!(one, two);
    let state = RandomState::new();
    assert_eq!(state.hash_one(&one), state.hash_one(&two));
    assert_eq!(two.start_add(), ['a', 'b']);
    assert_eq!(two.continue_add(), ['#', '$']);
    assert_eq!(two.medial(), ['+', '-']);
    assert_eq!(two.exclude(), ['y', 'z']);
    let other = IdentifierProfile::builder()
        .start_add("ab")
        .continue_add("#$")
        .medial("-+")
        .exclude("zx")
        .build()
        .unwrap();
    assert_ne!(one, other);
}
