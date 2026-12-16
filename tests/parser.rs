//! The parser's lengths, its options, and octets that are no UTF-8, past what the suite states.

use std::borrow::Cow;

use ltr8_unicode_identifier::{
    Constraint, IdentifierParser, IdentifierParserError, IdentifierProfile, Normalization,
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

/// `docs/parser.md`: the length is in code points, 256 by default and 2,048 at the upper bound, and
/// it is judged before the text is read.
#[test]
fn the_lengths_are_of_code_points_and_judged_first() {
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
    // Each maximal subpart of octets that are no UTF-8 is one: `E2 82` and `F0 9F 98` are one each,
    // and so is a lone continuation octet. They are refused for their place, at the first.
    for subpart in [&[0xE2u8, 0x82][..], &[0xF0, 0x9F, 0x98][..], &[0x80][..]] {
        let octets = |count: usize| [&b"a"[..], &subpart.repeat(count)[..]].concat();
        for count in [254, 255] {
            let fault = syntax(parser.parse(&octets(count)).unwrap_err());
            assert_eq!(
                (fault.0, fault.1),
                (Rule::NotIdentifierCharacter, 1),
                "{subpart:?}"
            );
        }
        assert_eq!(
            constraint(parser.parse(&octets(256)).unwrap_err()),
            Constraint::MaxLength,
            "{subpart:?}"
        );
    }
    // A text that is too long is refused for it, whatever else is wrong with it.
    let mut octets = vec![b'a'; 300];
    octets[10] = 0xFF;
    assert_eq!(
        constraint(parser.parse(&octets).unwrap_err()),
        Constraint::MaxLength
    );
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
    assert_eq!(
        constraint(at_least.parse(&b"1\xFF"[..]).unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        constraint(at_least.parse("\u{20000}\u{20000}").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        constraint(at_least.parse(&b"a\xE2\x82"[..]).unwrap_err()),
        Constraint::MinLength
    );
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
    // The length is of the text as given: a form that shortens it does not bring it under. `a` and
    // U+0301 are two code points, and the one that NFC makes of them is one.
    let shortening = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .max_length(1)
        .build()
        .unwrap();
    assert!(shortening.parse("\u{e1}").is_ok());
    assert_eq!(
        constraint(shortening.parse("a\u{301}").unwrap_err()),
        Constraint::MaxLength
    );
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
