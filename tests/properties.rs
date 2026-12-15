//! Each property over every code point, against the hub's data files read a second time, by
//! `tests/support`, which shares no line with the generator.

mod support;

use std::collections::BTreeMap;

use ltr8_unicode_identifier::{
    Script, Unicode, UnicodeVersion, bidi_class, general_category, is_default_ignorable,
    is_id_continue, is_id_start, is_pattern_whitespace, is_virama, is_whitespace, is_xid_continue,
    is_xid_start, joining_type,
};
use support::{LAST, VERSIONS, camel, chars, extensions, file, flagged, long_names, rows, valued};

const NEWEST: &str = "18.0.0";

fn same(name: &str, expected: &[bool], answer: impl Fn(char) -> bool) {
    let mut wrong = Vec::new();
    for (cp, c) in chars() {
        if answer(c) != expected[cp] {
            wrong.push(cp);
        }
    }
    assert!(
        wrong.is_empty(),
        "{name} differs at {} code points, from {:X?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
    // The file lists some, and not all: a reader that lists none would pass an answer of none.
    let listed = expected.iter().filter(|&&yes| yes).count();
    assert!(listed > 5 && listed < LAST, "{name}: {listed} code points");
}

#[test]
fn the_identifier_properties_are_those_of_derived_core_properties() {
    let read = |property: &str| flagged(NEWEST, "DerivedCoreProperties.txt", property);
    same("XID_Start", &read("XID_Start"), is_xid_start);
    same("XID_Continue", &read("XID_Continue"), is_xid_continue);
    same("ID_Start", &read("ID_Start"), is_id_start);
    same("ID_Continue", &read("ID_Continue"), is_id_continue);
    same(
        "Default_Ignorable_Code_Point",
        &read("Default_Ignorable_Code_Point"),
        is_default_ignorable,
    );
}

#[test]
fn some_answers_are_the_ones_that_the_documents_name() {
    // `docs/answers.md`: U+005F is a Continue and no Start. The four that 15.1 gained are Continue.
    assert!(is_xid_continue('_') && !is_xid_start('_'));
    assert!(is_id_continue('_') && !is_id_start('_'));
    for c in ['\u{200C}', '\u{200D}', '\u{30FB}', '\u{FF65}'] {
        assert!(is_xid_continue(c) && is_id_continue(c), "{c:?}");
    }
    assert!(
        is_default_ignorable('\u{2065}'),
        "a code point that no version assigns"
    );
    assert!(is_whitespace('\u{85}') && is_whitespace('\u{A0}') && !is_whitespace('\u{1C}'));
    assert!(is_pattern_whitespace(' ') && !is_pattern_whitespace('\u{A0}'));
}

#[test]
fn white_space_is_that_of_prop_list() {
    let read = |property: &str| flagged(NEWEST, "PropList.txt", property);
    let white = read("White_Space");
    assert_eq!(white.iter().filter(|&&yes| yes).count(), 25);
    same("White_Space", &white, is_whitespace);
    let pattern = read("Pattern_White_Space");
    assert_eq!(pattern.iter().filter(|&&yes| yes).count(), 11);
    same("Pattern_White_Space", &pattern, is_pattern_whitespace);
}

#[test]
fn general_category_is_that_of_derived_general_category() {
    let names = long_names("gc");
    let expected = valued(NEWEST, "DerivedGeneralCategory.txt", "Cn", &names);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (cp, c) in chars() {
        let answered = format!("{:?}", general_category(c));
        assert_eq!(answered, camel(&expected[cp]), "U+{cp:04X}");
        *counts.entry(answered).or_default() += 1;
    }
    // Every category has a code point, and the library knows no other.
    // Surrogate has no scalar value, so 29 of the 30 categories are reached.
    assert_eq!(counts.len(), 29, "{counts:?}");
}

#[test]
fn bidi_class_is_that_of_derived_bidi_class_with_its_defaults() {
    let names = long_names("bc");
    let expected = valued(NEWEST, "DerivedBidiClass.txt", "Left_To_Right", &names);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (cp, c) in chars() {
        let answered = format!("{:?}", bidi_class(c));
        assert_eq!(answered, camel(&expected[cp]), "U+{cp:04X}");
        *counts.entry(answered).or_default() += 1;
    }
    assert_eq!(counts.len(), 23, "{counts:?}");
    // A code point that the file does not list has the class of the last `@missing` line that
    // covers it, which is not always Left_To_Right.
    assert_eq!(format!("{:?}", bidi_class('\u{0590}')), "RightToLeft");
    assert_eq!(
        format!("{:?}", bidi_class('\u{20CF}')),
        "EuropeanTerminator"
    );
    assert_eq!(format!("{:?}", bidi_class('\u{08FF}')), "NonspacingMark");
}

#[test]
fn script_is_that_of_scripts() {
    let names = long_names("sc");
    let expected = valued(NEWEST, "Scripts.txt", "Unknown", &names);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (cp, c) in chars() {
        let script = Script::of(c);
        assert_eq!(script.name(), expected[cp], "U+{cp:04X}");
        assert_eq!(camel(script.name()), format!("{script:?}"));
        *counts.entry(script.name()).or_default() += 1;
    }
    // Every script of the file has a code point.
    let listed: std::collections::BTreeSet<&String> = expected.iter().collect();
    assert_eq!(counts.len(), listed.len());
    let unknown = expected
        .iter()
        .enumerate()
        .filter(|(cp, s)| *s == "Unknown" && char::from_u32(*cp as u32).is_some())
        .count();
    assert_eq!(counts["Unknown"], unknown);
}

#[test]
fn joining_type_is_that_of_arabic_shaping_with_the_default_of_the_category() {
    let types = long_names("jt");
    let categories = valued(
        NEWEST,
        "DerivedGeneralCategory.txt",
        "Cn",
        &long_names("gc"),
    );
    let mut expected: Vec<String> = categories
        .iter()
        .map(|category| {
            let transparent =
                ["Nonspacing_Mark", "Enclosing_Mark", "Format"].contains(&category.as_str());
            types[if transparent { "T" } else { "U" }].clone()
        })
        .collect();
    for line in file(NEWEST, "ArabicShaping.txt").lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let cp = usize::from_str_radix(fields[0], 16).unwrap();
        expected[cp] = types[fields[2]].clone();
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (cp, c) in chars() {
        let answered = format!("{:?}", joining_type(c));
        assert_eq!(answered, camel(&expected[cp]), "U+{cp:04X}");
        *counts.entry(answered).or_default() += 1;
    }
    assert_eq!(counts.len(), 6, "{counts:?}");
    // The two that make the joiners: U+200C is of no joining, and U+200D causes it.
    assert_eq!(format!("{:?}", joining_type('\u{200C}')), "NonJoining");
    assert_eq!(format!("{:?}", joining_type('\u{200D}')), "JoinCausing");
    assert_eq!(format!("{:?}", joining_type('\u{0300}')), "Transparent");
}

#[test]
fn a_virama_is_a_character_of_combining_class_9() {
    let mut expected = vec![false; LAST + 1];
    for (low, high, fields) in rows(&file(NEWEST, "DerivedCombiningClass.txt")) {
        if fields[0] == "9" {
            expected[low..=high].fill(true);
        }
    }
    same("Virama", &expected, is_virama);
    assert!(is_virama('\u{094D}') && is_virama('\u{11F41}') && !is_virama('\u{0301}'));
}

#[test]
fn identifier_status_and_script_extensions_are_those_of_each_version() {
    let scripts = valued(NEWEST, "Scripts.txt", "Unknown", &long_names("sc"));
    for (n, version) in VERSIONS.iter().enumerate() {
        let unicode = Unicode::of(UnicodeVersion::ALL[n]);
        assert_eq!(unicode.version().to_string(), version[..4]);
        let allowed = flagged(version, "IdentifierStatus.txt", "Allowed");
        same(&format!("Identifier_Status {version}"), &allowed, |c| {
            unicode.is_identifier_allowed(c)
        });
        let listed = extensions(version);
        assert!(listed.len() > 400, "{version}: {}", listed.len());
        for (cp, c) in chars() {
            let answered = unicode.script_extensions(c);
            let mut names: Vec<&str> = answered.iter().map(|script| script.name()).collect();
            // The answer is in the order of the scripts, each once.
            assert!(
                answered.windows(2).all(|pair| pair[0] < pair[1]),
                "{version} U+{cp:04X}"
            );
            names.sort_unstable();
            let expected: Vec<&str> = match listed.get(&cp) {
                Some(set) => set.iter().map(String::as_str).collect(),
                None => vec![scripts[cp].as_str()],
            };
            assert_eq!(names, expected, "{version} U+{cp:04X}");
        }
    }
}
