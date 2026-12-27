//! The refusals hold nothing of the text that a log would keep: a message and a `Debug` have the
//! rule, the index of a byte and a number, and no character of what was refused. No refusal holds
//! the value that the form made of the text.

use ltr8_unicode_identifier::{
    Base, Constraint, IdentifierFormat, IdentifierParserError, IdentifierProfile, Limit,
    Normalization, ParserBuildError, Rule, Script, UnicodeVersion,
};

fn format() -> IdentifierFormat {
    IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap()
}

const SECRET: &str = "\u{1F9E8}S3cr3t";

#[test]
fn a_refusal_of_text_says_the_rule_and_the_index() {
    let table: [(&[u8], &str, &str); 6] = [
        (
            b"",
            "no identifier: no character (EMPTY), at byte 0",
            "Syntax { rule: Empty, index: 0 }",
        ),
        (
            b"1a",
            "no identifier: a first character that starts no identifier (NOT_START_CHARACTER), at byte 0",
            "Syntax { rule: NotStartCharacter, index: 0 }",
        ),
        (
            b"a-",
            "no identifier: a character that is no identifier character (NOT_IDENTIFIER_CHARACTER), at byte 1",
            "Syntax { rule: NotIdentifierCharacter, index: 1 }",
        ),
        (
            b"a\xFF",
            "no identifier: a character that is no identifier character (NOT_IDENTIFIER_CHARACTER), at byte 1",
            "Syntax { rule: NotIdentifierCharacter, index: 1 }",
        ),
        (
            "a\u{200D}".as_bytes(),
            "no identifier: a joiner in no permitted context (JOINER_OUT_OF_CONTEXT), at byte 1",
            "Syntax { rule: JoinerOutOfContext, index: 1 }",
        ),
        (
            "a\u{301}\u{200C}".as_bytes(),
            "no identifier: a joiner in no permitted context (JOINER_OUT_OF_CONTEXT), at byte 3",
            "Syntax { rule: JoinerOutOfContext, index: 3 }",
        ),
    ];
    for (text, display, debug) in table {
        let error = format().read(text).unwrap_err();
        assert_eq!(error.to_string(), display);
        assert_eq!(format!("{error:?}"), debug);
    }
}

#[test]
fn a_length_is_refused_with_the_name_of_the_option_the_count_and_the_bound() {
    let short = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .min_length(2)
        .max_length(3)
        .build()
        .unwrap();
    let error = short.read("a").unwrap_err();
    assert_eq!(
        error.to_string(),
        "1 code points, shorter than min_length, 2"
    );
    assert_eq!(
        format!("{error:?}"),
        "Length { constraint: MinLength, count: 1, bound: 2 }"
    );
    let error = short.read("abcd").unwrap_err();
    assert_eq!(
        error.to_string(),
        "4 code points, longer than max_length, 3"
    );
    assert_eq!(
        format!("{error:?}"),
        "Length { constraint: MaxLength, count: 4, bound: 3 }"
    );
    // A write of the text is refused with the same error, and a quiet read counts nothing.
    assert_eq!(short.write_str(&mut String::new(), "abcd"), Err(error));
    assert_eq!(short.try_read("abcd"), None);
    assert_eq!(Constraint::MinLength.to_string(), "min_length");
}

#[test]
fn a_limit_is_refused_with_its_figure_and_its_index_and_no_character_of_the_text() {
    let text = format!("{}{SECRET}", "\u{ff21}".repeat(8192));
    let error = format().read(&text).unwrap_err();
    assert_eq!(
        error.to_string(),
        "more than 8,192 code points (INPUT_LENGTH), the 8,193rd at byte 24576"
    );
    assert_eq!(
        format!("{error:?}"),
        "Limit { limit: InputLength, bound: 8192, index: 24576 }"
    );
    assert_eq!(Limit::InputLength.name(), "INPUT_LENGTH");
    assert_eq!(Limit::InputLength.to_string(), "INPUT_LENGTH");
    assert_eq!(format!("{:>14}", Limit::InputLength), "  INPUT_LENGTH");
}

#[test]
fn the_limit_on_marks_is_refused_with_its_figure_and_its_index_and_no_character_of_the_text() {
    let text = format!("{SECRET}{}", "\u{301}".repeat(31));
    let error = format().read(&text).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "more than 30 marks in a row (MARKS_IN_A_ROW), the run's first at byte {}",
            SECRET.len()
        )
    );
    assert_eq!(
        format!("{error:?}"),
        format!(
            "Limit {{ limit: MarksInARow, bound: 30, index: {} }}",
            SECRET.len()
        )
    );
    assert_eq!(Limit::MarksInARow.name(), "MARKS_IN_A_ROW");
    assert_eq!(Limit::MarksInARow.to_string(), "MARKS_IN_A_ROW");
    assert_eq!(format!("{:>16}", Limit::MarksInARow), "  MARKS_IN_A_ROW");
}

/// Every path that refuses holds nothing of the text, written as it is or escaped: a text refused
/// at a character beyond ASCII, by its length, and octets that are no UTF-8, each under a
/// profile that makes the character something else, and one that does not.
#[test]
fn no_refusal_holds_a_character_of_the_text_written_or_escaped() {
    let plain = format();
    let folding = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::Nfkc)
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    let short = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .min_length(40)
        .max_length(50)
        .build()
        .unwrap();
    let marks = [
        "\u{ff21}", "\u{FF21}", "U+FF21", "ff21", "FF21", "ＦＦ", "1f9e8", "1F9E8",
    ];
    let octets: [&[u8]; 4] = [b"a\xE2\x82", b"a\xF0\x9F\x98x", b"\xC3\x28", b"a\xFF"];
    let mut refusals = Vec::new();
    for format in [&plain, &folding, &short] {
        for text in [
            "1\u{ff21}\u{1F9E8}".to_owned(),
            "a\u{ff21}\u{1F9E8}".to_owned(),
            "a\u{ff21}-".to_owned(),
            format!("a{}", "\u{ff21}".repeat(60)),
            "\u{ff21}".to_owned(),
        ] {
            refusals.extend(format.read(&text).err());
        }
        for text in octets {
            refusals.extend(format.read(text).err());
        }
        refusals.extend(
            format
                .read(&format!("\u{ff21}{}", "\u{301}".repeat(31)))
                .err(),
        );
        // A text over the input ceiling is a limit, which holds the figure and an index.
        refusals.extend(format.read(&format!("{}1", "\u{ff21}".repeat(8192))).err());
    }
    assert!(refusals.len() >= 20, "{}", refusals.len());
    for error in refusals {
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            format!("{error:#?}"),
        ] {
            assert!(shown.is_ascii(), "{shown}");
            for mark in marks {
                assert!(!shown.contains(mark), "{mark} in {shown}");
            }
            for octet in [
                "xE2", "x82", "xF0", "x9F", "x98", "xFF", "xC3", "0xFF", "0xE2", "E2 82",
            ] {
                assert!(!shown.contains(octet), "{octet} in {shown}");
            }
        }
    }
}

/// Nothing a refusal prints holds a character of the text, whatever the text is made of.
#[test]
fn no_message_holds_a_character_of_the_text() {
    let folding = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::Nfkc)
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    let texts = [
        SECRET.to_owned(),
        format!("a{SECRET}"),
        format!("a\u{ff21}{SECRET}"),
        format!("\u{ff21}\u{FF0D}{SECRET}"),
    ];
    for text in &texts {
        for format in [&format(), &folding] {
            let error = format.read(text).unwrap_err();
            for shown in [
                error.to_string(),
                format!("{error:?}"),
                format!("{error:#?}"),
            ] {
                assert!(
                    !shown.contains("S3cr3t") && !shown.contains('\u{1F9E8}'),
                    "{shown}"
                );
                assert!(
                    !shown.contains('\u{ff21}') && !shown.contains('\u{FF0D}'),
                    "{shown}"
                );
                assert!(shown.is_ascii(), "{shown}");
            }
        }
    }
    // The refusal holds no field of the text: the index is into the text as it was given.
    let IdentifierParserError::Syntax { rule, index, .. } = folding.read(&texts[2]).unwrap_err()
    else {
        panic!("a syntax error")
    };
    // `a` is one byte and U+FF21 three, so the character refused starts at byte 4 of the text,
    // where the value `aA` ends at 2.
    assert_eq!((rule, index), (Rule::NotIdentifierCharacter, 4));
    // A violation prints no character either, and an incoherent profile names its rules alone.
    let violation = IdentifierProfile::builder()
        .build()
        .unwrap()
        .violation(&texts[0])
        .unwrap();
    for shown in [violation.to_string(), format!("{violation:?}")] {
        assert!(shown.is_ascii() && !shown.contains("S3cr3t"), "{shown}");
    }
    assert_eq!(
        violation.to_string(),
        "a first character that starts no identifier (NOT_START_CHARACTER), at byte 0"
    );
    let incoherent = IdentifierProfile::builder()
        .start_base(Base::None)
        .medial("\u{ad}x")
        .build()
        .unwrap_err();
    assert_eq!(
        incoherent.to_string(),
        "the profile is incoherent: EMPTY_START_SET; MEDIAL_ALSO_START_OR_CONTINUE; INVISIBLE_ADDITION"
    );
    assert!(format!("{incoherent:?}").is_ascii());
}

#[test]
fn the_other_errors_say_what_they_are() {
    assert_eq!(
        ParserBuildError::MaxLengthOutOfRange.to_string(),
        "max_length is not from 1 to 2,048"
    );
    assert_eq!(
        ParserBuildError::MinLengthAboveMaxLength.to_string(),
        "min_length is above max_length"
    );
    assert_eq!("Latin".parse::<Script>().unwrap(), Script::Latin);
    assert_eq!(
        "latin".parse::<Script>().unwrap_err().to_string(),
        "no script has that long name"
    );
    assert_eq!(
        "18.0".parse::<UnicodeVersion>().unwrap(),
        UnicodeVersion::V18_0
    );
    assert_eq!(
        "14.0".parse::<UnicodeVersion>().unwrap_err().to_string(),
        "no such version of Unicode is carried: 15.0, 15.1, 16.0, 17.0 and 18.0 are"
    );
    assert_eq!(
        Rule::JoinerOutOfContext.to_string(),
        "JOINER_OUT_OF_CONTEXT"
    );
    assert_eq!(Rule::Empty.name(), "EMPTY");
}

/// A version is named by its text, `16.0`, and by no other spelling.
#[test]
fn a_version_is_read_from_its_text_alone() {
    for (text, version) in [
        ("15.0", UnicodeVersion::V15_0),
        ("15.1", UnicodeVersion::V15_1),
        ("16.0", UnicodeVersion::V16_0),
        ("17.0", UnicodeVersion::V17_0),
        ("18.0", UnicodeVersion::V18_0),
    ] {
        assert_eq!(text.parse::<UnicodeVersion>(), Ok(version));
        assert_eq!(version.to_string(), text);
    }
    for text in [
        "16", "16.", "16.00", " 16.0", "16.0 ", "v16.0", "1", "", "15", "18", "19.0", "14.0",
    ] {
        assert!(text.parse::<UnicodeVersion>().is_err(), "{text:?}");
    }
}

/// The names of the rules and of the constraints are texts, and a width and a precision act on
/// them as on a `String`.
#[test]
fn a_name_is_padded_as_a_string_is() {
    assert_eq!(format!("{:>8}|", Rule::Empty), "   EMPTY|");
    assert_eq!(format!("{:<8}|", Rule::Empty), "EMPTY   |");
    assert_eq!(format!("{:^9}|", Rule::Empty), "  EMPTY  |");
    assert_eq!(format!("{:*>8.3}|", Rule::MedialAtEnd), "*****MED|");
    assert_eq!(format!("{:>12}|", Constraint::MinLength), "  min_length|");
    assert_eq!(format!("{:.3}|", Constraint::MaxLength), "max|");
    assert_eq!(format!("{:>6}|", UnicodeVersion::V16_0), "  16.0|");
}
