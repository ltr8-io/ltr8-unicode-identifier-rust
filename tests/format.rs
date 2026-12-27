//! The format's lengths, its options, and octets that are no UTF-8, past what the suite states.

use std::borrow::Cow;

use ltr8_unicode_identifier::{
    Constraint, IdentifierFormat, IdentifierParserError, IdentifierProfile, Limit, Normalization,
    ParserBuildError, Rule,
};

fn format() -> IdentifierFormat {
    IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap()
}

fn syntax(error: IdentifierParserError) -> (Rule, usize) {
    match error {
        IdentifierParserError::Syntax { rule, index, .. } => (rule, index),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

fn constraint(error: IdentifierParserError) -> Constraint {
    match error {
        IdentifierParserError::Length { constraint, .. } => constraint,
        other => panic!("{other:?} is no refusal of a length"),
    }
}

fn limit(error: IdentifierParserError) -> (Limit, u64, usize) {
    match error {
        IdentifierParserError::Limit {
            limit,
            bound,
            index,
            ..
        } => (limit, bound, index),
        other => panic!("{other:?} is no refusal of a limit"),
    }
}

/// `docs/parser.md`: the length is of the value, in code points, 256 by default and 2,048 at the
/// upper bound, and it is judged after the text is read and put in its form.
#[test]
fn the_lengths_are_of_code_points_and_judged_on_the_value() {
    let format = format();
    assert_eq!((format.min_length(), format.max_length()), (0, 256));
    // At the limit, one under and one over, whatever the character's octets. The text is of 1-,
    // 2-, 3- and 4-octet characters that start an identifier alone, and then of ill-formed
    // subparts that are refused for their place and never for their length until they pass it.
    for character in ["a", "\u{e9}", "\u{4e00}", "\u{20000}"] {
        for (count, expected) in [(255, None), (256, None), (257, Some(Constraint::MaxLength))] {
            let text = character.repeat(count);
            let result = format.read(&text);
            match expected {
                None => assert!(result.is_ok(), "{character:?} x {count}"),
                Some(wanted) => {
                    assert_eq!(
                        constraint(result.unwrap_err()),
                        wanted,
                        "{character:?} x {count}"
                    );
                }
            }
        }
    }
    // Octets that are no UTF-8 have no value, and are refused for their place, at the first, under
    // every length: `E2 82` and `F0 9F 98` are one code point each, and so is a lone continuation
    // octet, but none is counted for `max_length`.
    for subpart in [&[0xE2u8, 0x82][..], &[0xF0, 0x9F, 0x98][..], &[0x80][..]] {
        let octets = |count: usize| [&b"a"[..], &subpart.repeat(count)[..]].concat();
        for count in [254, 255, 256, 257] {
            let fault = syntax(format.read(&octets(count)).unwrap_err());
            assert_eq!(
                (fault.0, fault.1),
                (Rule::NotIdentifierCharacter, 1),
                "{subpart:?}"
            );
        }
    }
    // A fault in octets is refused before the length of the text that would be.
    let mut octets = vec![b'a'; 300];
    octets[10] = 0xFF;
    assert_eq!(syntax(format.read(&octets).unwrap_err()).1, 10);
    // A value that is too long is refused for it, whatever else is wrong with it.
    assert_eq!(
        constraint(format.read(&"1".repeat(300)).unwrap_err()),
        Constraint::MaxLength
    );
    // The minimum is judged before the maximum, and before an empty text is, in code points: two
    // characters of four octets each are two.
    let at_least = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .min_length(3)
        .build()
        .unwrap();
    assert_eq!(
        constraint(at_least.read("").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(syntax(at_least.read(&b"1\xFF"[..]).unwrap_err()).1, 1);
    assert_eq!(
        constraint(at_least.read("\u{20000}\u{20000}").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(syntax(at_least.read(&b"a\xE2\x82"[..]).unwrap_err()).1, 1);
    assert!(at_least.read("abc").is_ok());
    assert!(at_least.read("\u{20000}\u{20000}\u{20000}").is_ok());
    assert!(at_least.read("a\u{20000}\u{20000}").is_ok());
    assert_eq!(
        syntax(at_least.read(&b"a\xE2\x82\xF0\x9F\x98"[..]).unwrap_err()).1,
        1
    );
    // A minimum is held at, one under and one over, as a maximum is, whatever the octets.
    for character in ["a", "\u{e9}", "\u{4e00}", "\u{20000}"] {
        let at_least = IdentifierFormat::builder()
            .profile(IdentifierProfile::builder().build().unwrap())
            .min_length(4)
            .build()
            .unwrap();
        for (count, short) in [(3, true), (4, false), (5, false)] {
            let text = character.repeat(count);
            let result = at_least.read(&text);
            if short {
                assert_eq!(
                    constraint(result.unwrap_err()),
                    Constraint::MinLength,
                    "{character:?} x {count}"
                );
            } else {
                assert!(result.is_ok(), "{character:?} x {count}");
            }
        }
    }
    // The length is of the value: a form that shortens the text brings it under. `a` and U+0301
    // are two code points, and the one that NFC makes of them is one.
    let shortening = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .max_length(1)
        .build()
        .unwrap();
    assert!(shortening.read("\u{e1}").is_ok());
    assert_eq!(shortening.read("a\u{301}").unwrap(), "\u{e1}");
    assert_eq!(
        constraint(shortening.read("ab").unwrap_err()),
        Constraint::MaxLength
    );
    let two = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().build().unwrap())
        .min_length(2)
        .build()
        .unwrap();
    assert_eq!(
        constraint(two.read("a\u{301}").unwrap_err()),
        Constraint::MinLength
    );
    // And a form that lengthens it takes it over: U+FDFA is eighteen code points in NFKC.
    let lengthening = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::Nfkc)
                .build()
                .unwrap(),
        )
        .max_length(17)
        .build()
        .unwrap();
    assert_eq!(
        constraint(lengthening.read("\u{fdfa}").unwrap_err()),
        Constraint::MaxLength
    );
    // A value that no character is left of is refused for `min_length` where it is above 0, and
    // for `EMPTY` otherwise.
    let casefold = |min: u64| {
        IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(Normalization::NfkcCasefold)
                    .build()
                    .unwrap(),
            )
            .min_length(min)
            .build()
            .unwrap()
    };
    let hyphens = "\u{ad}".repeat(128);
    assert_eq!(
        constraint(casefold(1).read(&hyphens).unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        syntax(casefold(0).read(&hyphens).unwrap_err()),
        (Rule::Empty, 0)
    );
}

/// `docs/parser.md`: a text over 8,192 code points, counted before its form, is refused as a limit
/// that no option moves, first of everything, at the 8,193rd code point.
#[test]
fn a_text_over_the_input_ceiling_is_a_limit_judged_first() {
    let make = |form: Normalization, max_length: u64| {
        IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(form)
                    .build()
                    .unwrap(),
            )
            .max_length(max_length)
            .build()
            .unwrap()
    };
    // The figure is the library's, and no `max_length` moves it.
    for max_length in [1, 256, 2048] {
        let format = make(Normalization::None, max_length);
        let at = limit(format.read(&"a".repeat(8193)).unwrap_err());
        assert_eq!(at, (Limit::InputLength, 8192, 8192), "{max_length}");
    }
    // A text of 8,192 code points is not over it, and is judged as any other: refused for the
    // value's length, and not for the ceiling.
    let format = make(Normalization::None, 2048);
    assert_eq!(
        constraint(format.read(&"a".repeat(8192)).unwrap_err()),
        Constraint::MaxLength
    );
    // The index is where the 8,193rd code point starts, in bytes, whatever the characters.
    for (character, width) in [("a", 1), ("\u{e9}", 2), ("\u{4e00}", 3), ("\u{20000}", 4)] {
        let text = character.repeat(8193);
        let error = format.read(&text).unwrap_err();
        assert_eq!(limit(error), (Limit::InputLength, 8192, 8192 * width));
        let text = character.repeat(8192);
        assert!(
            matches!(
                format.read(&text),
                Err(IdentifierParserError::Length { .. })
            ),
            "{character:?}"
        );
    }
    // The cheap counts agree with the exact ones at the cut-offs of the sizes: 8,192 octets and
    // under are under the ceiling, and over 32,768 octets are over it.
    assert!(matches!(
        format.read(&"a".repeat(8192)),
        Err(IdentifierParserError::Length { .. })
    ));
    let long = "\u{20000}".repeat(8192);
    assert_eq!(long.len(), 32768);
    assert!(matches!(
        format.read(&long),
        Err(IdentifierParserError::Length { .. })
    ));
    assert_eq!(
        limit(format.read(&format!("{long}a")).unwrap_err()),
        (Limit::InputLength, 8192, 32768)
    );
    assert_eq!(limit(format.read(&"a".repeat(32769)).unwrap_err()).2, 8192);
    // It counts the text and not the value: 8,191 soft hyphens and a letter are read under
    // `NFKC_CASEFOLD`, which leaves one code point, and 8,192 and a letter are a limit.
    let casefold = make(Normalization::NfkcCasefold, 256);
    assert_eq!(
        casefold
            .read(&format!("{}a", "\u{ad}".repeat(8191)))
            .unwrap(),
        "a"
    );
    assert_eq!(
        limit(
            casefold
                .read(&format!("{}a", "\u{ad}".repeat(8192)))
                .unwrap_err()
        ),
        (Limit::InputLength, 8192, 16384)
    );
    // It is judged before octets that are no UTF-8, and before everything the profile refuses.
    let mut octets = vec![b'a'; 8193];
    octets[5] = 0xFF;
    assert_eq!(limit(format.read(&octets).unwrap_err()).2, 8192);
    assert_eq!(
        limit(format.read(&format!("1-{}", "!".repeat(8191))).unwrap_err()).2,
        8192
    );
    // In octets the 8,193rd code point may be a maximal subpart of a sequence, and each counts one.
    for subpart in [&[0xE2u8, 0x82][..], &[0xF0, 0x9F, 0x98][..], &[0x80][..]] {
        let mut octets = vec![b'a'; 8192];
        octets.extend_from_slice(subpart);
        assert_eq!(
            limit(format.read(&octets).unwrap_err()),
            (Limit::InputLength, 8192, 8192),
            "{subpart:?}"
        );
        // 8,192 of them are 8,192 code points, and no more, and are refused for their place.
        let octets = subpart.repeat(8192);
        assert_eq!(
            syntax(format.read(&octets).unwrap_err()),
            (Rule::NotStartCharacter, 0),
            "{subpart:?}"
        );
        let octets = subpart.repeat(8193);
        assert_eq!(
            limit(format.read(&octets).unwrap_err()),
            (Limit::InputLength, 8192, 8192 * subpart.len()),
            "{subpart:?}"
        );
    }
    // The ill-formed octets of one text with the sequence of an 8,192nd character cut short.
    let mut octets = "\u{20000}".repeat(8191).into_bytes();
    octets.extend_from_slice(&[0xF0, 0xA0]);
    octets.push(b'a');
    assert_eq!(
        limit(format.read(&octets).unwrap_err()),
        (Limit::InputLength, 8192, 8191 * 4 + 2)
    );
}

/// `docs/parser.md` and `docs/answers.md`: more than 30 marks in a row, counted in the text as it
/// is written, is a limit of its own, judged after the ceiling and octets that are no UTF-8 and
/// before the form, under every form.
#[test]
fn more_than_thirty_marks_in_a_row_is_a_limit_judged_before_the_form() {
    let forms = [
        Normalization::None,
        Normalization::Nfc,
        Normalization::Nfd,
        Normalization::Nfkc,
        Normalization::Nfkd,
        Normalization::NfkcCasefold,
        Normalization::AsciiCasefold,
    ];
    let make = |form: Normalization| {
        IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(form)
                    .build()
                    .unwrap(),
            )
            .max_length(2048)
            .build()
            .unwrap()
    };
    for form in forms {
        let format = make(form);
        let refused = |text: &str| limit(format.read(text).unwrap_err());
        let marks = |count: usize| format!("q{}", "\u{301}".repeat(count));
        // 30 are read, and 31 are refused at the first of them, in bytes.
        assert!(format.read(&marks(30)).is_ok(), "{form:?}");
        assert_eq!(refused(&marks(31)), (Limit::MarksInARow, 30, 1), "{form:?}");
        assert_eq!(
            refused(&format!("\u{e9}b{}", "\u{903}".repeat(31))),
            (Limit::MarksInARow, 30, 3),
            "{form:?}"
        );
        // The kinds: Mn, Mc, Me, and the two half-width marks, which are letters by category.
        for mark in ["\u{301}", "\u{903}", "\u{20dd}", "\u{ff9e}", "\u{ff9f}"] {
            assert_eq!(
                refused(&format!("q{}", mark.repeat(31))),
                (Limit::MarksInARow, 30, 1),
                "{form:?} {mark:?}"
            );
        }
        // Marks of several kinds are one run.
        assert_eq!(
            refused(&format!(
                "q{}{}{}",
                "\u{301}".repeat(10),
                "\u{903}".repeat(10),
                "\u{ff9e}".repeat(11)
            )),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
        // A starter ends a run, and so does a letter that is no mark.
        let two = format!("{}q{}", marks(30), "\u{301}".repeat(30));
        assert!(format.read(&two).is_ok(), "{form:?}");
        // A default ignorable that is no mark neither counts nor ends a run.
        assert_eq!(
            refused(&format!(
                "q{}\u{200c}{}",
                "\u{301}".repeat(15),
                "\u{301}".repeat(16)
            )),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
        assert_eq!(
            refused(&format!(
                "q{}\u{ad}\u{2060}{}",
                "\u{301}".repeat(15),
                "\u{301}".repeat(16)
            )),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
        // One that is a mark, U+034F and U+FE0F, counts.
        assert_eq!(
            refused(&format!("q{}", "\u{34f}".repeat(31))),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
        assert_eq!(
            refused(&format!("q{}{}", "\u{301}".repeat(30), "\u{fe0f}")),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
        // The count is of the text as written: 30 of U+0344, which are 60 non-starters in NFD, are
        // read, and a form that removes marks does not shorten a run.
        assert!(
            format.read(&format!("q{}", "\u{344}".repeat(30))).is_ok(),
            "{form:?}"
        );
        // The ceiling is first, and a byte that is no UTF-8 is before the marks.
        assert_eq!(
            refused(&format!("q{}", "\u{301}".repeat(8192))),
            (Limit::InputLength, 8192, 1 + 8191 * 2),
            "{form:?}"
        );
        let mut octets = marks(31).into_bytes();
        octets.push(0xFF);
        assert_eq!(
            syntax(format.read(&octets).unwrap_err()),
            (Rule::NotIdentifierCharacter, octets.len() - 1),
            "{form:?}"
        );
        // The marks are before the length of the value and the profile.
        let strict = IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(form)
                    .build()
                    .unwrap(),
            )
            .min_length(2000)
            .max_length(2000)
            .build()
            .unwrap();
        assert_eq!(
            limit(
                strict
                    .read(&format!("1{}", "\u{301}".repeat(31)))
                    .unwrap_err()
            ),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
    }
}

#[test]
fn the_options_that_make_no_format() {
    let make = |min: Option<u64>, max: Option<u64>| {
        let mut builder =
            IdentifierFormat::builder().profile(IdentifierProfile::builder().build().unwrap());
        if let Some(min) = min {
            builder = builder.min_length(min);
        }
        if let Some(max) = max {
            builder = builder.max_length(max);
        }
        builder.build().map(|p| (p.min_length(), p.max_length()))
    };
    assert_eq!(
        make(None, Some(0)),
        Err(ParserBuildError::MaxLengthOutOfRange)
    );
    assert_eq!(make(None, Some(1)), Ok((0, 1)));
    assert_eq!(make(None, Some(2048)), Ok((0, 2048)));
    assert_eq!(
        make(None, Some(2049)),
        Err(ParserBuildError::MaxLengthOutOfRange)
    );
    assert_eq!(
        make(Some(257), None),
        Err(ParserBuildError::MinLengthAboveMaxLength)
    );
    assert_eq!(make(Some(256), None), Ok((256, 256)));
    assert_eq!(make(Some(2048), Some(2048)), Ok((2048, 2048)));
    assert_eq!(
        make(Some(2049), Some(2048)),
        Err(ParserBuildError::MinLengthAboveMaxLength)
    );
    // A range that is out comes before a minimum above it.
    assert_eq!(
        make(Some(5), Some(0)),
        Err(ParserBuildError::MaxLengthOutOfRange)
    );
    assert_eq!(
        make(Some(u64::MAX), Some(u64::MAX)),
        Err(ParserBuildError::MaxLengthOutOfRange)
    );
}

/// The first byte that is part of no UTF-8 character, found by a decoder of Table 3-7 of the
/// Unicode Standard, which is not that of the standard library.
fn first_fault(octets: &[u8]) -> Option<usize> {
    let mut at = 0;
    while at < octets.len() {
        let lead = octets[at];
        let (length, low, high) = match lead {
            0x00..=0x7F => (1, 0, 0),
            0xC2..=0xDF => (2, 0x80, 0xBF),
            0xE0 => (3, 0xA0, 0xBF),
            0xE1..=0xEC | 0xEE..=0xEF => (3, 0x80, 0xBF),
            0xED => (3, 0x80, 0x9F),
            0xF0 => (4, 0x90, 0xBF),
            0xF1..=0xF3 => (4, 0x80, 0xBF),
            0xF4 => (4, 0x80, 0x8F),
            _ => return Some(at),
        };
        for step in 1..length {
            let (low, high) = if step == 1 { (low, high) } else { (0x80, 0xBF) };
            match octets.get(at + step) {
                Some(&next) if (low..=high).contains(&next) => {}
                // A character that stops short is a fault at the byte that starts it.
                _ => return Some(at),
            }
        }
        at += length;
    }
    None
}

#[test]
fn every_octet_in_every_place_is_read_as_a_decoder_of_the_standard_does() {
    let format = format();
    let mut refused = 0;
    for octet in 0..=255u8 {
        for text in [
            vec![octet],
            vec![b'a', octet],
            vec![b'a', octet, b'b'],
            vec![octet, b'a'],
            vec![b'a', b'b', octet, 0x80],
            vec![0xE2, 0x82, octet],
            vec![0xF0, 0x9F, octet, 0x80],
            vec![0xED, octet],
            vec![b'a', 0xF4, octet],
        ] {
            let Some(fault) = first_fault(&text) else {
                continue;
            };
            let (rule, index) = syntax(format.read(&text).unwrap_err());
            assert_eq!(index, fault, "{text:02X?}");
            assert_eq!(
                rule,
                if fault == 0 {
                    Rule::NotStartCharacter
                } else {
                    Rule::NotIdentifierCharacter
                }
            );
            refused += 1;
        }
    }
    assert!(refused > 1500, "{refused}");
    // Every way in agrees: a slice, a vector, an array, a string's bytes.
    let octets = *b"ab\xC3";
    assert_eq!(
        format.read(&octets).unwrap_err(),
        format.read(&octets[..]).unwrap_err()
    );
    assert_eq!(
        format.read(&octets).unwrap_err(),
        format.read(&octets.to_vec()).unwrap_err()
    );
    assert_eq!(format.read("abc").unwrap(), format.read(b"abc").unwrap());
    assert_eq!(format.read(&String::from("abc")).unwrap(), "abc");
    // Surrogates and overlong forms are no UTF-8.
    for text in [
        &b"a\xED\xA0\x80"[..],
        b"a\xC0\x80",
        b"a\xF4\x90\x80\x80",
        b"a\xF8\x88\x80\x80\x80",
    ] {
        assert_eq!(syntax(format.read(text).unwrap_err()).1, 1);
    }
}

#[test]
fn a_text_that_is_in_its_form_is_borrowed_and_one_that_is_not_is_owned() {
    let format = format();
    assert!(matches!(format.read("abc").unwrap(), Cow::Borrowed("abc")));
    assert!(matches!(format.read("e\u{301}x").unwrap(), Cow::Owned(_)));
    assert_eq!(format.read("e\u{301}x").unwrap(), "\u{e9}x");
    // A text that is refused after its form changed it is refused at the character written whose
    // form holds the one refused: U+0301 composes with `e`, and is refused at the `-` after it.
    let (rule, index) = syntax(format.read("e\u{301}-").unwrap_err());
    assert_eq!((rule, index), (Rule::NotIdentifierCharacter, 3));
    // And a text that is refused in its form is refused at the character, as it stands.
    let (_, index) = syntax(format.read("\u{e9}-").unwrap_err());
    assert_eq!(index, 2);
    // An empty text, and a text that a form empties, are refused for it, at 0.
    assert_eq!(syntax(format.read("").unwrap_err()), (Rule::Empty, 0));
    let casefold = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::NfkcCasefold)
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    assert_eq!(
        syntax(casefold.read("\u{ad}").unwrap_err()),
        (Rule::Empty, 0)
    );
    assert_eq!(casefold.read("A\u{2065}b").unwrap(), "ab");
}

/// The format of no option set is the default, and two formats are equal by what is in force.
#[test]
fn the_default_is_the_format_of_no_option_set() {
    let default = IdentifierFormat::default();
    assert_eq!(IdentifierFormat::builder().build(), Ok(default.clone()));
    assert_eq!(
        IdentifierFormat::builder()
            .min_length(0)
            .max_length(256)
            .profile(IdentifierProfile::default())
            .build(),
        Ok(default.clone())
    );
    assert_eq!(
        (default.min_length(), default.max_length()),
        (0, 256),
        "the lengths in force"
    );
    assert_eq!(default.profile(), &IdentifierProfile::default());
}

/// `read_str` answers the text as given, borrowed, and `read` the value; `read_value` hands both.
#[test]
fn each_read_answers_what_it_names() {
    let format = IdentifierFormat::default();
    let text = "cafe\u{301}";
    assert_eq!(format.read(text), Ok(Cow::Owned("caf\u{e9}".to_owned())));
    let given = format.read_str(text).unwrap();
    assert!(core::ptr::eq(given, text), "the text itself, borrowed");
    assert_eq!(
        format.read_value(text, |given, value| (given.len(), value.into_owned())),
        Ok((6, "caf\u{e9}".to_owned()))
    );
    assert_eq!(format.try_read_str("1a"), None);
    assert_eq!(
        format.try_read_value("1a", |_, _| unreachable!()),
        None::<()>
    );
    assert!(format.is_valid(b"abc") && !format.is_valid(b"a\xffc"));
    // A range of a larger text is a slice of it, and the index is from the slice's start.
    let larger = "x y-";
    let format = IdentifierFormat::builder()
        .profile(IdentifierProfile::builder().medial("-").build().unwrap())
        .build()
        .unwrap();
    assert_eq!(
        syntax(format.read(&larger[2..]).unwrap_err()),
        (Rule::MedialAtEnd, 1)
    );
}

/// A write appends the text as given, to a `String` or a `Vec<u8>`, or refuses it with the error
/// a read gives and appends nothing.
#[test]
fn a_write_appends_the_text_as_given_or_refuses_it_as_a_read_does() {
    let format = IdentifierFormat::default();
    let mut string = String::from("<");
    format.write_str(&mut string, "cafe\u{301}").unwrap();
    assert_eq!(string, "<cafe\u{301}", "as given, and not in its form");
    let mut vector = Vec::new();
    format.write_str(&mut vector, "name").unwrap();
    assert_eq!(vector, b"name");
    for text in ["", "1a", "a-", &"a".repeat(257), &"a".repeat(8193)] {
        let mut sink = String::from("<");
        assert_eq!(
            format.write_str(&mut sink, text),
            Err(format.read(text).unwrap_err())
        );
        assert_eq!(sink, "<");
        assert!(!format.is_writable_str(text));
    }
    assert!(format.is_writable_str("name"));
}

/// A refusal of a length counts the value's code points: not its bytes, and not the text's code
/// points where the form changes them. A write counts as a read does.
#[test]
fn a_refusal_of_a_length_counts_the_value_in_code_points() {
    let made = |form: Normalization, min: u64, max: u64| {
        IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(form)
                    .build()
                    .unwrap(),
            )
            .min_length(min)
            .max_length(max)
            .build()
            .unwrap()
    };
    let cases = [
        // Beyond ASCII: 10 bytes, 4 code points.
        (
            made(Normalization::Nfc, 0, 3),
            "\u{e9}\u{10400}\u{4e2d}x".to_owned(),
            4,
            3,
        ),
        // Astral letters: 16 bytes, 4 code points.
        (
            made(Normalization::Nfc, 5, 256),
            "\u{10400}".repeat(4),
            4,
            5,
        ),
        // A form that lengthens: 2 code points, 19 in NFKC.
        (
            made(Normalization::Nfkc, 0, 17),
            "a\u{fdfa}".to_owned(),
            19,
            17,
        ),
        // A form that shortens: 4 code points, 1 in NFKC_CASEFOLD.
        (
            made(Normalization::NfkcCasefold, 2, 256),
            format!("\u{10400}{}", "\u{ad}".repeat(3)),
            1,
            2,
        ),
    ];
    for (format, text, count, bound) in cases {
        let error = format.read(&text).unwrap_err();
        let IdentifierParserError::Length {
            count: counted,
            bound: held,
            ..
        } = error
        else {
            panic!("{error:?} is no refusal of a length")
        };
        assert_eq!((counted, held), (count, bound), "{text:?}");
        assert_eq!(format.write_str(&mut String::new(), &text), Err(error));
    }
}

/// The value a read answers is not always one that a write takes: a form may make more marks in
/// a row than the text had, and the limit is of the text as it is written.
#[test]
fn a_value_whose_form_has_more_marks_in_a_row_is_not_written() {
    let format = IdentifierFormat::default();
    // U+0344 is one mark, and two in NFC: 30 of them are 60.
    let text = format!("b{}", "\u{344}".repeat(30));
    let value = format.read(&text).unwrap();
    assert_eq!(value.chars().count(), 61);
    assert_eq!(
        limit(format.write_str(&mut String::new(), &value).unwrap_err()),
        (Limit::MarksInARow, 30, 1)
    );
    format.write_str(&mut String::new(), &text).unwrap();
    // The smallest such text: U+FB2C, which NFC leaves as a letter and two marks, and 15 of
    // U+0344, 16 code points in all, whose identifier has 32 marks in a row.
    let text = format!("\u{fb2c}{}", "\u{344}".repeat(15));
    let value = format.read(&text).unwrap();
    assert_eq!(value.chars().count(), 33);
    assert_eq!(
        limit(format.write_str(&mut String::new(), &value).unwrap_err()).0,
        Limit::MarksInARow
    );
}
