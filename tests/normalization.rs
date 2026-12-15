//! The forms over `NormalizationTest.txt` of 18.0.0, and NFKC_Casefold over every code point and
//! over random texts, against `DerivedNormalizationProps.txt`.

mod support;

use std::borrow::Cow;
use std::collections::BTreeSet;

use ltr8_unicode_identifier::{Normalization, Unicode, UnicodeVersion};
use support::{Random, chars, nfkc_cf, normalization_test};
use unicode_normalization::UnicodeNormalization;

fn form(form: Normalization, text: &str) -> String {
    form.apply(text).into_owned()
}

/// The conformance of the file's own text: every line, in each of the four forms.
#[test]
fn the_four_forms_conform_to_normalization_test() {
    let lines = normalization_test();
    assert_eq!(lines.len(), 20_171, "the lines of the file of 18.0.0");
    let (nfc, nfd, nfkc, nfkd) = (
        Normalization::Nfc,
        Normalization::Nfd,
        Normalization::Nfkc,
        Normalization::Nfkd,
    );
    let mut listed = BTreeSet::new();
    for (part, [c1, c2, c3, c4, c5]) in &lines {
        if *part == 1 {
            let mut each = c1.chars();
            if let (Some(c), None) = (each.next(), each.next()) {
                listed.insert(c);
            }
        }
        for c in [c1, c2, c3] {
            assert_eq!(&form(nfc, c), c2, "NFC of {c:?}");
        }
        for c in [c4, c5] {
            assert_eq!(&form(nfc, c), c4, "NFC of {c:?}");
        }
        for c in [c1, c2, c3] {
            assert_eq!(&form(nfd, c), c3, "NFD of {c:?}");
        }
        for c in [c4, c5] {
            assert_eq!(&form(nfd, c), c5, "NFD of {c:?}");
        }
        for c in [c1, c2, c3, c4, c5] {
            assert_eq!(&form(nfkc, c), c4, "NFKC of {c:?}");
            assert_eq!(&form(nfkd, c), c5, "NFKD of {c:?}");
        }
        // A text is in the form that its own form is the same as.
        for (kind, same) in [(nfc, c2), (nfd, c3), (nfkc, c4), (nfkd, c5)] {
            assert!(kind.is_normalized(same), "{kind:?} {same:?}");
        }
        assert_eq!(nfc.is_normalized(c1), c1 == c2);
        assert_eq!(nfd.is_normalized(c1), c1 == c3);
        assert_eq!(nfkc.is_normalized(c1), c1 == c4);
        assert_eq!(nfkd.is_normalized(c1), c1 == c5);
    }
    // A character that part 1 lists no line for is unchanged by each form.
    assert!(listed.len() > 10_000, "{}", listed.len());
    for (_, c) in chars() {
        if !listed.contains(&c) {
            let text = c.to_string();
            for kind in [nfc, nfd, nfkc, nfkd] {
                assert!(kind.is_normalized(&text), "{kind:?} U+{:04X}", c as u32);
                assert!(matches!(kind.apply(&text), Cow::Borrowed(_)));
            }
        }
    }
}

#[test]
fn the_unicode_version_of_the_normalization_is_that_of_the_tables() {
    assert_eq!(unicode_normalization::UNICODE_VERSION, (18, 0, 0));
    assert_eq!(Unicode::latest().version(), UnicodeVersion::V18_0);
}

#[test]
fn nfkc_casefold_of_every_code_point_is_the_file() {
    let map = nfkc_cf();
    assert!(map.len() > 9000, "{}", map.len());
    for (_, c) in chars() {
        let nfd: String = c.to_string().nfd().collect();
        // The fold of a character: its decomposition, each mapped, the whole in NFC.
        let expected: String = nfd
            .chars()
            .flat_map(|d| match map.get(&(d as u32)) {
                Some(target) => target.chars().collect::<Vec<_>>(),
                None => vec![d],
            })
            .nfc()
            .collect();
        assert_eq!(
            form(Normalization::NfkcCasefold, &c.to_string()),
            expected,
            "U+{:04X}",
            c as u32
        );
    }
    // The documents' example: a default ignorable folds to nothing, assigned or not.
    assert_eq!(form(Normalization::NfkcCasefold, "a\u{2065}"), "a");
    assert_eq!(form(Normalization::NfkcCasefold, "\u{ad}"), "");
    // U+0345 folds to a letter, and two spellings of one text fold to one.
    assert_eq!(
        form(Normalization::NfkcCasefold, "\u{1f80}"),
        form(Normalization::NfkcCasefold, "\u{3b1}\u{313}\u{345}")
    );
}

#[test]
fn nfkc_casefold_of_random_texts_is_the_reading_of_the_standard() {
    let map = nfkc_cf();
    let pool: Vec<char> = chars().map(|(_, c)| c).step_by(53).collect();
    let marks: Vec<char> =
        "\u{301}\u{345}\u{323}\u{313}\u{3b1}\u{1f80}\u{fdfa}\u{ad}\u{2126}\u{130}"
            .chars()
            .collect();
    let mut random = Random(15);
    for _ in 0..20_000 {
        let length = random.below(8);
        let text: String = (0..length)
            .map(|_| {
                if random.below(3) == 0 {
                    marks[random.below(marks.len())]
                } else {
                    pool[random.below(pool.len())]
                }
            })
            .collect();
        let expected: String = text
            .nfd()
            .flat_map(|d| match map.get(&(d as u32)) {
                Some(target) => target.chars().collect::<Vec<_>>(),
                None => vec![d],
            })
            .nfc()
            .collect();
        let got = Normalization::NfkcCasefold.apply(&text);
        assert_eq!(got, expected, "{text:?}");
        assert_eq!(
            Normalization::NfkcCasefold.is_normalized(&text),
            text == expected
        );
        // The fold is idempotent, and what it answers is in the form.
        assert!(Normalization::NfkcCasefold.is_normalized(&got), "{text:?}");
    }
}

#[test]
fn ascii_casefold_lowers_a_to_z_and_nothing_else() {
    for (_, c) in chars()
        .step_by(11)
        .chain("AZaz@[\u{130}\u{212a}".chars().map(|c| (0, c)))
    {
        let text = c.to_string();
        let expected = text.to_ascii_lowercase();
        assert_eq!(form(Normalization::AsciiCasefold, &text), expected);
    }
    assert!(matches!(
        Normalization::AsciiCasefold.apply("abc\u{e9}"),
        Cow::Borrowed(_)
    ));
    assert!(Normalization::None.is_normalized("\u{301}A"));
    assert!(Normalization::ALL.iter().all(|f| f.is_normalized("")));
}
