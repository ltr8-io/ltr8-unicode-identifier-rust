//! The parser's lengths, its options, and octets that are no UTF-8, past what the suite states.

use std::borrow::Cow;

use ltr8_unicode_identifier::{
    Constraint, IdentifierParser, IdentifierParserError, IdentifierProfile, Limit, Normalization,
    ParserBuildError, Rule,
};

fn parser() -> IdentifierParser {
    IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap()
}

fn syntax(error: IdentifierParserError) -> (Rule, usize, Option<String>) {
    match error {
        IdentifierParserError::Syntax {
            rule, index, value, ..
        } => (rule, index, value),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

fn constraint(error: IdentifierParserError) -> Constraint {
    match error {
        IdentifierParserError::Constraint { constraint, .. } => constraint,
        other => panic!("{other:?} is no refusal of a length"),
    }
}

fn limit(error: IdentifierParserError) -> (Limit, i64, usize) {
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
    let parser = parser();
    assert_eq!((parser.min_length(), parser.max_length()), (0, 256));
    // At the limit, one under and one over, whatever the character's octets. The text is of 1-,
    // 2-, 3- and 4-octet characters that start an identifier alone, and then of ill-formed
    // subparts that are refused for their place and never for their length until they pass it.
    for character in ["a", "\u{e9}", "\u{4e00}", "\u{20000}"] {
        for (count, expected) in [(255, None), (256, None), (257, Some(Constraint::MaxLength))] {
            let text = character.repeat(count);
            let result = parser.parse(&text);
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
            let fault = syntax(parser.parse(&octets(count)).unwrap_err());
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
    assert_eq!(syntax(parser.parse(&octets).unwrap_err()).1, 10);
    // A value that is too long is refused for it, whatever else is wrong with it.
    assert_eq!(
        constraint(parser.parse(&"1".repeat(300)).unwrap_err()),
        Constraint::MaxLength
    );
    // The minimum is judged before the maximum, and before an empty text is, in code points: two
    // characters of four octets each are two.
    let at_least = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .min_length(3)
        .build()
        .unwrap();
    assert_eq!(
        constraint(at_least.parse("").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(syntax(at_least.parse(&b"1\xFF"[..]).unwrap_err()).1, 1);
    assert_eq!(
        constraint(at_least.parse("\u{20000}\u{20000}").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(syntax(at_least.parse(&b"a\xE2\x82"[..]).unwrap_err()).1, 1);
    assert!(at_least.parse("abc").is_ok());
    assert!(at_least.parse("\u{20000}\u{20000}\u{20000}").is_ok());
    assert!(at_least.parse("a\u{20000}\u{20000}").is_ok());
    assert_eq!(
        syntax(at_least.parse(&b"a\xE2\x82\xF0\x9F\x98"[..]).unwrap_err()).1,
        1
    );
    // A minimum is held at, one under and one over, as a maximum is, whatever the octets.
    for character in ["a", "\u{e9}", "\u{4e00}", "\u{20000}"] {
        let at_least = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
            .min_length(4)
            .build()
            .unwrap();
        for (count, short) in [(3, true), (4, false), (5, false)] {
            let text = character.repeat(count);
            let result = at_least.parse(&text);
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
    let shortening = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .max_length(1)
        .build()
        .unwrap();
    assert!(shortening.parse("\u{e1}").is_ok());
    assert_eq!(shortening.parse("a\u{301}").unwrap(), "\u{e1}");
    assert_eq!(
        constraint(shortening.parse("ab").unwrap_err()),
        Constraint::MaxLength
    );
    let two = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .min_length(2)
        .build()
        .unwrap();
    assert_eq!(
        constraint(two.parse("a\u{301}").unwrap_err()),
        Constraint::MinLength
    );
    // And a form that lengthens it takes it over: U+FDFA is eighteen code points in NFKC.
    let lengthening = IdentifierParser::builder(
        IdentifierProfile::builder()
            .normalization(Normalization::Nfkc)
            .build()
            .unwrap(),
    )
    .max_length(17)
    .build()
    .unwrap();
    assert_eq!(
        constraint(lengthening.parse("\u{fdfa}").unwrap_err()),
        Constraint::MaxLength
    );
    // A value that no character is left of is refused for `min_length` where it is above 0, and
    // for `EMPTY` otherwise.
    let casefold = |min: usize| {
        IdentifierParser::builder(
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
        constraint(casefold(1).parse(&hyphens).unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        syntax(casefold(0).parse(&hyphens).unwrap_err()),
        (Rule::Empty, 0, Some(String::new()))
    );
}

/// `docs/parser.md`: a text over 8,192 code points, counted before its form, is refused as a limit
/// that no option moves, first of everything, at the 8,193rd code point.
#[test]
fn a_text_over_the_input_ceiling_is_a_limit_judged_first() {
    let make = |form: Normalization, max_length: usize| {
        IdentifierParser::builder(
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
        let parser = make(Normalization::None, max_length);
        let at = limit(parser.parse(&"a".repeat(8193)).unwrap_err());
        assert_eq!(at, (Limit::InputLength, 8192, 8192), "{max_length}");
    }
    // A text of 8,192 code points is not over it, and is judged as any other: refused for the
    // value's length, and not for the ceiling.
    let parser = make(Normalization::None, 2048);
    assert_eq!(
        constraint(parser.parse(&"a".repeat(8192)).unwrap_err()),
        Constraint::MaxLength
    );
    // The index is where the 8,193rd code point starts, in bytes, whatever the characters.
    for (character, width) in [("a", 1), ("\u{e9}", 2), ("\u{4e00}", 3), ("\u{20000}", 4)] {
        let text = character.repeat(8193);
        let error = parser.parse(&text).unwrap_err();
        assert_eq!(limit(error), (Limit::InputLength, 8192, 8192 * width));
        let text = character.repeat(8192);
        assert!(
            matches!(
                parser.parse(&text),
                Err(IdentifierParserError::Constraint { .. })
            ),
            "{character:?}"
        );
    }
    // The cheap counts agree with the exact ones at the cut-offs of the sizes: 8,192 octets and
    // under are under the ceiling, and over 32,768 octets are over it.
    assert!(matches!(
        parser.parse(&"a".repeat(8192)),
        Err(IdentifierParserError::Constraint { .. })
    ));
    let long = "\u{20000}".repeat(8192);
    assert_eq!(long.len(), 32768);
    assert!(matches!(
        parser.parse(&long),
        Err(IdentifierParserError::Constraint { .. })
    ));
    assert_eq!(
        limit(parser.parse(&format!("{long}a")).unwrap_err()),
        (Limit::InputLength, 8192, 32768)
    );
    assert_eq!(limit(parser.parse(&"a".repeat(32769)).unwrap_err()).2, 8192);
    // It counts the text and not the value: 8,191 soft hyphens and a letter are read under
    // `NFKC_CASEFOLD`, which leaves one code point, and 8,192 and a letter are a limit.
    let casefold = make(Normalization::NfkcCasefold, 256);
    assert_eq!(
        casefold
            .parse(&format!("{}a", "\u{ad}".repeat(8191)))
            .unwrap(),
        "a"
    );
    assert_eq!(
        limit(
            casefold
                .parse(&format!("{}a", "\u{ad}".repeat(8192)))
                .unwrap_err()
        ),
        (Limit::InputLength, 8192, 16384)
    );
    // It is judged before octets that are no UTF-8, and before everything the profile refuses.
    let mut octets = vec![b'a'; 8193];
    octets[5] = 0xFF;
    assert_eq!(limit(parser.parse(&octets).unwrap_err()).2, 8192);
    assert_eq!(
        limit(
            parser
                .parse(&format!("1-{}", "!".repeat(8191)))
                .unwrap_err()
        )
        .2,
        8192
    );
    // In octets the 8,193rd code point may be a maximal subpart of a sequence, and each counts one.
    for subpart in [&[0xE2u8, 0x82][..], &[0xF0, 0x9F, 0x98][..], &[0x80][..]] {
        let mut octets = vec![b'a'; 8192];
        octets.extend_from_slice(subpart);
        assert_eq!(
            limit(parser.parse(&octets).unwrap_err()),
            (Limit::InputLength, 8192, 8192),
            "{subpart:?}"
        );
        // 8,192 of them are 8,192 code points, and no more, and are refused for their place.
        let octets = subpart.repeat(8192);
        assert_eq!(
            syntax(parser.parse(&octets).unwrap_err()),
            (Rule::NotStartCharacter, 0, None),
            "{subpart:?}"
        );
        let octets = subpart.repeat(8193);
        assert_eq!(
            limit(parser.parse(&octets).unwrap_err()),
            (Limit::InputLength, 8192, 8192 * subpart.len()),
            "{subpart:?}"
        );
    }
    // The ill-formed octets of one text with the sequence of an 8,192nd character cut short.
    let mut octets = "\u{20000}".repeat(8191).into_bytes();
    octets.extend_from_slice(&[0xF0, 0xA0]);
    octets.push(b'a');
    assert_eq!(
        limit(parser.parse(&octets).unwrap_err()),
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
        IdentifierParser::builder(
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
        let parser = make(form);
        let refused = |text: &str| limit(parser.parse(text).unwrap_err());
        let marks = |count: usize| format!("q{}", "\u{301}".repeat(count));
        // 30 are read, and 31 are refused at the first of them, in bytes.
        assert!(parser.parse(&marks(30)).is_ok(), "{form:?}");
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
        assert!(parser.parse(&two).is_ok(), "{form:?}");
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
            parser.parse(&format!("q{}", "\u{344}".repeat(30))).is_ok(),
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
            syntax(parser.parse(&octets).unwrap_err()),
            (Rule::NotIdentifierCharacter, octets.len() - 1, None),
            "{form:?}"
        );
        // The marks are before the length of the value and the profile.
        let strict = IdentifierParser::builder(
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
                    .parse(&format!("1{}", "\u{301}".repeat(31)))
                    .unwrap_err()
            ),
            (Limit::MarksInARow, 30, 1),
            "{form:?}"
        );
    }
}

#[test]
fn the_options_that_make_no_parser() {
    let make = |min: Option<usize>, max: Option<usize>| {
        let mut builder = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap());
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
        make(Some(usize::MAX), Some(usize::MAX)),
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
    let parser = parser();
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
            let (rule, index, value) = syntax(parser.parse(&text).unwrap_err());
            assert_eq!(index, fault, "{text:02X?}");
            assert_eq!(
                rule,
                if fault == 0 {
                    Rule::NotStartCharacter
                } else {
                    Rule::NotIdentifierCharacter
                }
            );
            assert_eq!(value, None, "a refusal of octets holds no value");
            refused += 1;
        }
    }
    assert!(refused > 1500, "{refused}");
    // Every way in agrees: a slice, a vector, an array, a string's bytes.
    let octets = *b"ab\xC3";
    assert_eq!(
        parser.parse(&octets).unwrap_err(),
        parser.parse(&octets[..]).unwrap_err()
    );
    assert_eq!(
        parser.parse(&octets).unwrap_err(),
        parser.parse(&octets.to_vec()).unwrap_err()
    );
    assert_eq!(parser.parse("abc").unwrap(), parser.parse(b"abc").unwrap());
    assert_eq!(parser.parse(&String::from("abc")).unwrap(), "abc");
    // Surrogates and overlong forms are no UTF-8.
    for text in [
        &b"a\xED\xA0\x80"[..],
        b"a\xC0\x80",
        b"a\xF4\x90\x80\x80",
        b"a\xF8\x88\x80\x80\x80",
    ] {
        assert_eq!(syntax(parser.parse(text).unwrap_err()).1, 1);
    }
}

#[test]
fn a_text_that_is_in_its_form_is_borrowed_and_one_that_is_not_is_owned() {
    let parser = parser();
    assert!(matches!(parser.parse("abc").unwrap(), Cow::Borrowed("abc")));
    assert!(matches!(parser.parse("e\u{301}x").unwrap(), Cow::Owned(_)));
    assert_eq!(parser.parse("e\u{301}x").unwrap(), "\u{e9}x");
    // A text that is refused after its form changed it holds the changed text, and the index is
    // into that.
    let (rule, index, value) = syntax(parser.parse("e\u{301}-").unwrap_err());
    assert_eq!(
        (rule, index, value.as_deref()),
        (Rule::NotIdentifierCharacter, 2, Some("\u{e9}-"))
    );
    // And a text that is refused in its form holds none.
    let (_, index, value) = syntax(parser.parse("\u{e9}-").unwrap_err());
    assert_eq!((index, value), (2, None));
    // An empty text, and a text that a form empties, are refused for it, at 0.
    assert_eq!(
        syntax(parser.parse("").unwrap_err()),
        (Rule::Empty, 0, None)
    );
    let casefold = IdentifierParser::builder(
        IdentifierProfile::builder()
            .normalization(Normalization::NfkcCasefold)
            .build()
            .unwrap(),
    )
    .build()
    .unwrap();
    assert_eq!(
        syntax(casefold.parse("\u{ad}").unwrap_err()),
        (Rule::Empty, 0, Some(String::new()))
    );
    assert_eq!(casefold.parse("A\u{2065}b").unwrap(), "ab");
}
