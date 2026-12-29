//! Where the form changed a text, a refusal's index is into the text the caller wrote: the start
//! of the character whose form holds the one refused, in each form. The value, and the index into
//! it, are what a caller makes of the text with `Normalization::apply` and
//! `IdentifierProfile::violation`: they are given beside each case here, and the refusal holds
//! neither.

mod support;

use ltr8_unicode_identifier::{
    Base, IdentifierFormat, IdentifierParserError, IdentifierProfile, Normalization, Rule,
};
use support::Random;

/// The most a prefix's form shrinks once more of the text is read, in bytes, as `src/written.rs`
/// sets it. A unit test there holds the two to each other.
const SHRINK: usize = 4;

/// The forms that change a text, as the Java's `Normalization` has them but `None`.
const FORMS: [Normalization; 6] = [
    Normalization::Nfc,
    Normalization::Nfd,
    Normalization::Nfkc,
    Normalization::Nfkd,
    Normalization::NfkcCasefold,
    Normalization::AsciiCasefold,
];

fn format_of(profile: IdentifierProfile, max_length: u64) -> IdentifierFormat {
    IdentifierFormat::builder()
        .profile(profile)
        .max_length(max_length)
        .build()
        .unwrap()
}

fn format(form: Normalization) -> IdentifierFormat {
    format_of(
        IdentifierProfile::builder()
            .normalization(form)
            .build()
            .unwrap(),
        2048,
    )
}

/// The byte of `text` where its `n`th code point starts, or its length for the one past the last.
fn byte_of(text: &str, n: usize) -> usize {
    text.char_indices()
        .map(|(at, _)| at)
        .chain([text.len()])
        .nth(n)
        .expect("a code point of the text")
}

/// A text, refused in a form: the rule, and the index in code points into the text, and into the
/// value.
struct Refused {
    form: Normalization,
    text: &'static str,
    rule: Rule,
    index: usize,
    value_index: usize,
}

const fn refused(
    form: Normalization,
    text: &'static str,
    rule: Rule,
    index: usize,
    value_index: usize,
) -> Refused {
    Refused {
        form,
        text,
        rule,
        index,
        value_index,
    }
}

const NIC: Rule = Rule::NotIdentifierCharacter;

/// The Java's rows, with each index counted in code points.
const REFUSED: [Refused; 23] = [
    // A decomposed sequence composes, and a run that composes is refused at its start.
    refused(Normalization::Nfc, "e\u{301}!", NIC, 2, 1),
    refused(Normalization::Nfc, "a=\u{338}", NIC, 1, 1),
    refused(Normalization::Nfc, "\u{20000}e\u{301}!", NIC, 3, 2),
    // The form of the prefix to U+0304 is longer than the form of the run, U+1E38.
    refused(Normalization::Nfc, "L\u{304}\u{323}!", NIC, 3, 1),
    refused(Normalization::Nfd, "\u{e9}!", NIC, 1, 2),
    refused(Normalization::Nfd, "a\u{2260}", NIC, 1, 1),
    refused(Normalization::Nfd, "\u{20000}\u{e9}!", NIC, 2, 3),
    // U+FDFA is 18 code points in a compatibility form, the fourth of them a space.
    refused(Normalization::Nfkc, "a\u{FDFA}!", NIC, 1, 4),
    refused(Normalization::Nfkc, "\u{FB01}!", NIC, 1, 2),
    refused(Normalization::Nfkc, "\u{1D400}!", NIC, 1, 1),
    refused(Normalization::Nfkd, "a\u{FDFA}!", NIC, 1, 4),
    refused(Normalization::Nfkd, "\u{e9}!", NIC, 1, 2),
    refused(Normalization::Nfkd, "\u{1D400}!", NIC, 1, 1),
    // A default-ignorable the form deletes is passed over, to the character after it.
    refused(Normalization::NfkcCasefold, "a\u{AD}!", NIC, 2, 1),
    refused(Normalization::NfkcCasefold, "a\u{AD}\u{AD}!", NIC, 3, 1),
    refused(Normalization::NfkcCasefold, "\u{130}!", NIC, 1, 2),
    refused(Normalization::NfkcCasefold, "\u{DF}!", NIC, 1, 2),
    refused(Normalization::NfkcCasefold, "\u{1D400}!", NIC, 1, 1),
    refused(Normalization::NfkcCasefold, "\u{FDFA}", NIC, 0, 3),
    refused(
        Normalization::NfkcCasefold,
        "1\u{AD}",
        Rule::NotStartCharacter,
        0,
        0,
    ),
    refused(Normalization::AsciiCasefold, "AB!", NIC, 2, 2),
    refused(Normalization::AsciiCasefold, "A\u{1D400}!", NIC, 2, 2),
    // A text the form empties has no character refused, and is refused at its start.
    refused(
        Normalization::NfkcCasefold,
        "\u{AD}\u{AD}",
        Rule::Empty,
        0,
        0,
    ),
];

/// What the format refuses the text for, and where.
fn syntax(format: &IdentifierFormat, text: &[u8]) -> (Rule, usize) {
    match format.read(text).unwrap_err() {
        IdentifierParserError::Syntax { rule, index, .. } => (rule, index),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

/// What is wrong with `index` as the index into `text` of the character written that `form`
/// makes the value's at `value_index`: it starts a character, the form of the text before it is
/// the value's up to no further than `value_index`, and the form of the text to the end of the run
/// it starts, which is the character unless the form composes or reorders it with what follows,
/// is the value's past `value_index`.
fn comes_back(form: Normalization, text: &str, index: usize, value_index: usize) -> Vec<String> {
    let value = form.apply(text).into_owned();
    if index >= text.len() || !text.is_char_boundary(index) {
        return vec![format!("{index} starts no character")];
    }
    let mut wrong = Vec::new();
    let before = form.apply(&text[..index]);
    if !value.starts_with(&*before) || before.len() > value_index {
        wrong.push(format!(
            "the form of the text before {index} is {:?}, not the value's to {value_index}",
            before.chars().map(u32::from).collect::<Vec<_>>()
        ));
    }
    let mut end = index;
    loop {
        end += text[end..].chars().next().unwrap().len_utf8();
        let through = form.apply(&text[..end]);
        if value.starts_with(&*through) {
            if through.len() <= value_index {
                wrong.push(format!(
                    "the character at {index} makes no more of the value than to {}, not past \
                     {value_index}",
                    through.len()
                ));
            }
            return wrong;
        }
    }
}

#[test]
fn a_refusal_in_the_form_is_at_the_character_written_that_it_came_from() {
    let mut forms = Vec::new();
    for row in &REFUSED {
        let format = format(row.form);
        let text = row.text;
        let index = byte_of(text, row.index);
        // The refusal: as a string and as octets.
        assert_eq!(
            syntax(&format, text.as_bytes()),
            (row.rule, index),
            "{text:?}"
        );
        assert!(matches!(
            format.read(text).unwrap_err(),
            IdentifierParserError::Syntax { rule, index: at, .. } if rule == row.rule && at == index
        ));
        // The value and the index into it are what the caller makes of the text.
        let value = row.form.apply(text);
        let violation = format.profile().violation(&value);
        let value_index = if row.rule == Rule::Empty {
            0
        } else {
            let found = violation.expect("the value is refused");
            assert_eq!(found.rule, row.rule, "{text:?}");
            found.index.expect("an index")
        };
        assert_eq!(value_index, byte_of(&value, row.value_index), "{text:?}");
        // The index is a character written whose form holds the one refused.
        if row.rule != Rule::Empty {
            assert_eq!(
                comes_back(row.form, text, index, value_index),
                Vec::<String>::new()
            );
        }
        // A refusal holds the rule and the index, and shows no character.
        let error = format.read(text).unwrap_err();
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            format!("{error:#?}"),
        ] {
            assert!(shown.is_ascii(), "{shown}");
            assert!(!shown.contains(text), "{shown}");
        }
        forms.push(row.form);
    }
    for form in FORMS {
        assert!(forms.contains(&form), "{form:?} has a row");
    }
}

/// The longest value a format reads, refused at its last character, which a scan of every prefix
/// normalizes 2,048 times. Every form changes the text: each composes `A` and U+030A, decomposes
/// U+00C5 or folds `A`; the forms that decompose are given U+00C5 alone, which each makes two.
#[test]
fn the_longest_value_is_refused_at_its_last_character() {
    for form in FORMS {
        let text = if matches!(form, Normalization::Nfd | Normalization::Nfkd) {
            format!("{}a!", "\u{C5}".repeat(1023))
        } else {
            format!("{}a!", "A\u{30A}\u{C5}".repeat(682))
        };
        let format = format(form);
        let (rule, index) = syntax(&format, text.as_bytes());
        assert_eq!(rule, NIC, "{form:?}");
        assert_eq!(index, text.len() - 1, "{form:?}");
        let value = form.apply(&text);
        assert!(value.chars().count() <= 2048, "{form:?}");
        let found = format.profile().violation(&value).unwrap();
        assert_eq!(found.index, Some(value.len() - 1), "{form:?}");
    }
}

/// A run the form reorders or composes as one is answered by its start, the longest a format puts
/// in a form, of 30 marks, included. U+0338 is reordered before every U+0301 and composes `=` into
/// U+2260; and a profile that excludes U+0301 refuses the first of them once U+0323, of a lower
/// class, is reordered before them all.
#[test]
fn a_long_run_the_form_makes_as_one_is_answered_by_its_start() {
    let nfc = format(Normalization::Nfc);
    let composed = format!("a={}\u{338}", "\u{301}".repeat(29));
    assert_eq!(syntax(&nfc, composed.as_bytes()), (NIC, 1));
    let value = Normalization::Nfc.apply(&composed);
    assert_eq!(value.chars().next_back(), Some('\u{301}'));
    assert_eq!(value.chars().nth(1), Some('\u{2260}'));
    let no_acute = format_of(
        IdentifierProfile::builder()
            .exclude("\u{301}")
            .build()
            .unwrap(),
        2048,
    );
    let reordered = format!("q{}{}", "\u{301}".repeat(15), "\u{323}".repeat(15));
    assert_eq!(syntax(&no_acute, reordered.as_bytes()), (NIC, 1));
    let value = Normalization::Nfc.apply(&reordered);
    assert_eq!(
        no_acute.profile().violation(&value).unwrap().index,
        Some(1 + 15 * 2)
    );
}

/// The form of a longer prefix can be shorter, so the length of a prefix's form is no key to
/// bisect on alone. In NFC, U+0323 is reordered before U+0304, `L` composes with each in turn, and
/// three characters are U+1E38: the form of the first two is longer in characters. And U+014C,
/// U+0323 and U+0328 are U+01EC and U+0323, which is shorter in bytes than the form of the first
/// two, U+1ECC and U+0304.
#[test]
fn the_form_of_a_longer_prefix_can_be_shorter() {
    assert_eq!(Normalization::Nfc.apply("L\u{304}"), "L\u{304}");
    assert_eq!(Normalization::Nfc.apply("L\u{304}\u{323}"), "\u{1E38}");
    let two = Normalization::Nfc.apply("\u{14C}\u{323}");
    let three = Normalization::Nfc.apply("\u{14C}\u{323}\u{328}");
    assert_eq!((&*two, &*three), ("\u{1ECC}\u{304}", "\u{1EC}\u{323}"));
    assert!(three.len() < two.len());
    // So the boundary after the three is the answer for a `!` after them, though the boundary
    // after the first two has a form that is too long to be one.
    let text = "\u{14C}\u{323}\u{328}!";
    let format = format(Normalization::Nfc);
    assert_eq!(syntax(&format, text.as_bytes()), (NIC, text.len() - 1));
    let value = Normalization::Nfc.apply(text);
    assert_eq!(
        format.profile().violation(&value).unwrap().index,
        Some(value.len() - 1)
    );
    assert_eq!(three.len(), value.len() - 1);
}

/// Characters the forms move, compose, expand, fold or delete, and that the profiles refuse:
/// combining marks of several classes, Hangul jamo, compatibility characters, default ignorables,
/// characters that fold, supplementary characters, and letters that the marks compose with.
const POOL: [u32; 69] = [
    0x0300, 0x0301, 0x0302, 0x0304, 0x0306, 0x0307, 0x0308, 0x030A, 0x0313, 0x0323, 0x0327, 0x0328,
    0x0338, 0x0342, 0x0345, 0x05B0, 0x0F71, 0x0F72, 0x0F80, 0x0B3E, 0x0B47, 0x0CC6, 0x0CD5, 0x1100,
    0x1161, 0x11A8, 0xAC00, 0x1112, 0x1175, 0xFDFA, 0x3316, 0xFB01, 0x2460, 0xFF21, 0x00BD, 0x2126,
    0x212B, 0x1E9B, 0x00AD, 0x200B, 0x200C, 0x200D, 0x034F, 0xFE0F, 0x2060, 0x03A3, 0x03C3, 0x03C2,
    0x00DF, 0x0130, 0x1E9E, 0x212A, 0x01C4, 0x1D400, 0x20000, 0x11099, 0x110BA, 0x1F600, 0x10400,
    0x1D15E, 'A' as u32, 'Z' as u32, 'a' as u32, 'e' as u32, 'L' as u32, 'l' as u32, 'R' as u32,
    'r' as u32, 'q' as u32,
];

/// More of the pool: letters that marks compose with. The `O` is this port's, and the Java's pool
/// has none: U+0304, U+0323 and U+0328 on it make a prefix's form longer than a later one's in
/// bytes.
const POOL_MORE: [u32; 7] = [
    'o' as u32, 'u' as u32, 'O' as u32, 0x03B1, 0x03C9, 0x03B9, 0x00C5,
];

/// Characters each profile refuses wherever they stand.
const REFUSED_ANYWHERE: [u32; 7] = [
    '!' as u32, ' ' as u32, '-' as u32, '$' as u32, '=' as u32, 0x2260, 0x00A0,
];

/// Of the pool, characters that an identifier in NFC may hold after its first, so that a refusal
/// comes late.
fn admitted() -> Vec<char> {
    let refused: Vec<u32> = [
        0xFDFA, 0x3316, 0xFB01, 0x2460, 0xFF21, 0x00BD, 0x2126, 0x212B, 0x1E9B,
    ]
    .into_iter()
    .chain([
        0x00AD, 0x200B, 0x200C, 0x200D, 0x034F, 0xFE0F, 0x2060, 0x1F600, 0x1D15E,
    ])
    .collect();
    POOL.iter()
        .chain(POOL_MORE.iter())
        .copied()
        .filter(|c| !refused.contains(c))
        .chain([0x00E9])
        .map(|c| char::from_u32(c).unwrap())
        .collect()
}

fn pool() -> Vec<char> {
    POOL.iter()
        .chain(POOL_MORE.iter())
        .copied()
        .chain([0x00E9])
        .map(|c| char::from_u32(c).unwrap())
        .collect()
}

/// A text of up to 300 code points: half of them from the pool, with digits and refused
/// characters among a few, and half a letter and characters that are admitted, with one refused
/// character in its last quarter.
fn random_text(random: &mut Random, pool: &[char], admitted: &[char]) -> String {
    let most = if random.below(2) == 0 { 20 } else { 300 };
    let length = 1 + random.below(most);
    let mut text = String::new();
    if random.below(2) == 0 {
        for _ in 0..length {
            let dice = random.below(40);
            text.push(if dice == 0 {
                char::from_u32(REFUSED_ANYWHERE[random.below(REFUSED_ANYWHERE.len())]).unwrap()
            } else if dice == 1 {
                char::from(b'0' + random.below(10) as u8)
            } else {
                pool[random.below(pool.len())]
            });
        }
        return text;
    }
    let refused = length - 1 - random.below(length / 4 + 1);
    text.push('a');
    for i in 1..length {
        text.push(if i == refused {
            char::from_u32(REFUSED_ANYWHERE[random.below(REFUSED_ANYWHERE.len())]).unwrap()
        } else {
            admitted[random.below(admitted.len())]
        });
    }
    text
}

const SEED: u64 = 0x001D_E471_F1E5;

/// What the bisection assumes of the forms, over random texts in every form: the form of each
/// prefix begins with the last earlier form that was the value's, and a prefix's form is never
/// more than `SHRINK` longer than a longer prefix's that is the value's.
#[test]
fn the_forms_of_prefixes_are_what_the_bisection_assumes() {
    let (pool, admitted) = (pool(), admitted());
    let mut random = Random(SEED);
    let (mut prefixes, mut most_shrunk) = (0, 0);
    for _ in 0..300 {
        let text = random_text(&mut random, &pool, &admitted);
        for form in FORMS.into_iter().chain([Normalization::None]) {
            let value = form.apply(&text).into_owned();
            let at: Vec<usize> = text
                .char_indices()
                .map(|(at, _)| at)
                .chain([text.len()])
                .collect();
            let forms: Vec<String> = at
                .iter()
                .map(|&at| form.apply(&text[..at]).into_owned())
                .collect();
            let mut last_values = "";
            for prefix in &forms {
                assert!(
                    prefix.starts_with(last_values),
                    "{form:?} {:?}",
                    text.chars().map(u32::from).collect::<Vec<_>>()
                );
                if value.starts_with(prefix.as_str()) {
                    last_values = prefix;
                }
            }
            let mut shortest_later = usize::MAX;
            for prefix in forms.iter().rev() {
                if shortest_later != usize::MAX {
                    most_shrunk =
                        usize::max(most_shrunk, prefix.len().saturating_sub(shortest_later));
                }
                if value.starts_with(prefix.as_str()) {
                    shortest_later = shortest_later.min(prefix.len());
                }
            }
            prefixes += forms.len();
        }
    }
    assert!(
        most_shrunk <= SHRINK,
        "a prefix's form shrinks by {most_shrunk}"
    );
    assert!(prefixes > 150_000, "{prefixes} prefixes");
}

/// The index the bisection must answer: the last boundary whose prefix's form is the value's and
/// no longer than `value_index`, scanned prefix by prefix up to the first whose form is the
/// value's and longer.
fn scan_of_every_prefix(form: Normalization, text: &str, value: &str, value_index: usize) -> usize {
    let mut start = 0;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let prefix = form.apply(&text[..end]);
        if value.starts_with(&*prefix) {
            if prefix.len() > value_index {
                return start;
            }
            start = end;
        }
    }
    start
}

/// Random texts, in every form and three profiles, are read or are refused where the scan of every
/// prefix refuses them, at a character the value comes back to.
#[test]
fn a_random_text_is_refused_where_the_scan_of_every_prefix_refuses_it() {
    let (pool, admitted) = (pool(), admitted());
    let mut random = Random(SEED);
    let profiles: [fn(Normalization) -> IdentifierProfile; 3] = [
        |form| {
            IdentifierProfile::builder()
                .normalization(form)
                .build()
                .unwrap()
        },
        |form| {
            IdentifierProfile::builder()
                .exclude("\u{301}\u{338}")
                .normalization(form)
                .build()
                .unwrap()
        },
        |form| {
            IdentifierProfile::builder()
                .start_base(Base::Ascii)
                .continue_base(Base::Ascii)
                .normalization(form)
                .build()
                .unwrap()
        },
    ];
    let (mut refused, mut changed, mut read, mut late) = (0, 0, 0, 0);
    for _ in 0..1_000 {
        let text = random_text(&mut random, &pool, &admitted);
        for form in FORMS {
            for profile in &profiles {
                let format = format_of(profile(form), 2048);
                let value = form.apply(&text).into_owned();
                let (rule, index) = match format.read(&text) {
                    Ok(_) => {
                        read += 1;
                        continue;
                    }
                    Err(IdentifierParserError::Syntax { rule, index, .. }) => (rule, index),
                    Err(other) => panic!("{other:?} is no refusal of the syntax"),
                };
                refused += 1;
                if rule == Rule::Empty {
                    assert_eq!(index, 0);
                    continue;
                }
                if value != text {
                    changed += 1;
                }
                if index >= 50 {
                    late += 1;
                }
                let value_index = format
                    .profile()
                    .violation(&value)
                    .and_then(|found| found.index)
                    .expect("the value is refused");
                let words = || {
                    format!(
                        "{form:?} {:?}",
                        text.chars().map(u32::from).collect::<Vec<_>>()
                    )
                };
                assert_eq!(
                    scan_of_every_prefix(form, &text, &value, value_index),
                    index,
                    "{}",
                    words()
                );
                assert_eq!(
                    comes_back(form, &text, index, value_index),
                    Vec::<String>::new(),
                    "{}",
                    words()
                );
            }
        }
    }
    assert!(
        read > 500 && refused > 15_000 && changed > 10_000 && late > 1_000,
        "{read} read, {refused} refused, {changed} of them changed by the form and {late} at \
         index 50 or later"
    );
}
