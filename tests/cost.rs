//! No text costs more than time in line with its length. Each question is asked of the text that
//! should cost it most, at one size and at sixteen times that size, and the time must grow by
//! little more than sixteen: a question that took time as the square of the length would grow
//! two hundred and fifty-six times. `examples/measure.rs` measures the same texts in numbers.

use std::hint::black_box;
use std::time::{Duration, Instant};

use ltr8_unicode_identifier::{
    Base, IdentifierParser, IdentifierParserError, IdentifierProfile, Normalization,
    RestrictionLevel, Script, Unicode, joiner_permitted,
};

const SMALL: usize = 4_096;
const LARGE: usize = 16 * SMALL;
/// Sixteen for a straight line, a little over twenty for n log n, and 256 for a square. The bound is
/// of what a noisy host can show, and a square is far beyond it.
const BOUND: f64 = 60.0;

fn fastest(mut work: impl FnMut()) -> Duration {
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        work();
        best = best.min(start.elapsed());
    }
    best
}

fn grows_in_line(name: &str, make: impl Fn(usize) -> String, ask: impl Fn(&str)) {
    let (small, large) = (make(SMALL), make(LARGE));
    // The small one is run first and twice, so that the tables are touched.
    ask(&small);
    let first = fastest(|| ask(black_box(&small)));
    let second = fastest(|| ask(black_box(&large)));
    // A time below what a clock sees is of no line: a floor of 50 microseconds.
    let ratio = second.as_secs_f64() / first.as_secs_f64().max(50e-6);
    println!("{name}: {first:?} then {second:?}, {ratio:.1} times");
    assert!(
        ratio < BOUND,
        "{name}: {first:?} then {second:?} is {ratio:.1} times for 16 times the text"
    );
}

fn repeat(unit: &str, count: usize) -> String {
    unit.repeat(count)
}

#[test]
fn a_judgement_of_a_text_costs_time_in_line_with_its_length() {
    let plain = IdentifierProfile::builder().build().unwrap();
    let casefold = IdentifierProfile::builder()
        .normalization(Normalization::NfkcCasefold)
        .build()
        .unwrap();
    let nfd = IdentifierProfile::builder()
        .normalization(Normalization::Nfd)
        .build()
        .unwrap();
    let nfkc = IdentifierProfile::builder()
        .normalization(Normalization::Nfkc)
        .continue_base(Base::None)
        .continue_add("x")
        .build()
        .unwrap();
    // A long run of one mark, a long run of marks that reorder, and a base for each.
    let one_mark = |n: usize| format!("x{}", repeat("\u{323}", n));
    let reordering = |n: usize| format!("x{}", repeat("\u{301}\u{316}\u{302}\u{323}", n / 4));
    grows_in_line("violation, one mark", one_mark, |t| {
        black_box(plain.violation(t));
    });
    // Marks out of order are found in the form's quick check, and cost the reading of the value.
    grows_in_line("violation, marks to reorder", reordering, |t| {
        black_box(plain.violation(t));
    });
    for form in Normalization::ALL {
        grows_in_line("a form of marks to reorder", reordering, |t| {
            black_box(form.apply(t));
        });
    }
    // The marks in order and in the form: the quick check says maybe, and the form is run.
    let ordered = |n: usize| format!("x{}", repeat("\u{316}\u{323}\u{301}\u{302}", n / 4));
    grows_in_line("violation in NFD, marks in order", ordered, |t| {
        black_box(nfd.violation(t));
    });
    grows_in_line("violation in NFKC_CF, marks in order", ordered, |t| {
        black_box(casefold.violation(t));
    });
    grows_in_line("a form of marks in order", ordered, |t| {
        for form in Normalization::ALL {
            black_box(form.is_normalized(t));
        }
    });
    // A decomposition that grows: U+FDFA is eighteen characters in NFKC, and U+1F100 and the like.
    grows_in_line(
        "NFKC of a growing decomposition",
        |n| repeat("x\u{fdfa}", n / 2),
        |t| {
            black_box(Normalization::Nfkc.apply(t));
            black_box(nfkc.violation(t));
        },
    );
    grows_in_line(
        "NFKC_CF of a growing decomposition",
        |n| repeat("\u{fdfa}\u{3a9}\u{1e9b}\u{323}", n / 4),
        |t| {
            black_box(Normalization::NfkcCasefold.apply(t));
        },
    );
    grows_in_line(
        "the end of an identifier",
        |n| repeat("a", n),
        |t| {
            black_box(plain.identifier_end(t, 0));
        },
    );
    // A medial character before every Continue character, and a run of them.
    let medial = IdentifierProfile::builder().medial("-").build().unwrap();
    grows_in_line(
        "the end of an identifier with medials",
        |n| repeat("a-", n / 2) + "a",
        |t| {
            black_box(medial.identifier_end(t, 0));
            black_box(medial.violation(t));
        },
    );
}

#[test]
fn a_joiner_costs_time_in_line_with_the_text_around_it() {
    let profile = IdentifierProfile::builder().build().unwrap();
    // Joiners between letters that join, each with transparent marks beside it.
    grows_in_line(
        "A1, joiners between dual joining letters",
        |n| repeat("\u{628}\u{64e}\u{200C}\u{64e}", n / 4) + "\u{628}",
        |t| {
            black_box(profile.violation(t));
            for (index, c) in t.char_indices() {
                if c == '\u{200C}' {
                    black_box(joiner_permitted(t, index));
                }
            }
        },
    );
    // One joiner that has to look past a long run of marks, as many times as the run is long.
    grows_in_line(
        "A2 and B, a joiner after a long run of marks",
        |n| format!("\u{915}{}\u{94d}\u{200D}", repeat("\u{93c}", n)),
        |t| {
            black_box(profile.violation(t));
        },
    );
    grows_in_line(
        "A2, a letter and virama, many times",
        |n| repeat("\u{915}\u{94d}\u{200C}", n / 3) + "\u{915}",
        |t| {
            black_box(profile.violation(t));
        },
    );
    grows_in_line(
        "joiners that no context permits",
        |n| repeat("a\u{200D}", n / 2),
        |t| {
            black_box(profile.violation(t));
        },
    );
    grows_in_line(
        "a long run of transparent marks before one ZWNJ",
        |n| {
            format!(
                "\u{628}{}\u{200C}{}\u{645}",
                repeat("\u{64e}", n / 2),
                repeat("\u{64e}", n / 2)
            )
        },
        |t| {
            black_box(profile.violation(t));
        },
    );
    // A single-script rule over a long match.
    grows_in_line(
        "A2 of many marks of other scripts",
        |n| format!("\u{915}{}\u{94d}\u{200D}", repeat("\u{301}", n)),
        |t| {
            black_box(profile.violation(t));
        },
    );
}

#[test]
fn a_security_question_costs_time_in_line_with_its_text() {
    let unicode = Unicode::latest();
    let profile = IdentifierProfile::builder().build().unwrap();
    grows_in_line(
        "skeleton, characters that expand",
        |n| repeat("\u{fdfa}\u{2474}\u{ff21}", n / 3),
        |t| {
            black_box(unicode.skeleton(t));
        },
    );
    grows_in_line(
        "skeleton, marks to reorder",
        |n| format!("o{}", repeat("\u{301}\u{316}\u{302}\u{323}", n / 4)),
        |t| {
            black_box(unicode.skeleton(t));
        },
    );
    grows_in_line(
        "confusable, equal skeletons",
        |n| repeat("o", n),
        |t| {
            black_box(unicode.confusable(t, &t.replace('o', "\u{43e}")));
        },
    );
    grows_in_line(
        "restriction level, every script",
        |n| {
            (0..n)
                .map(|i| char::from_u32(0x4E00 + (i as u32 % 4000)).unwrap())
                .collect()
        },
        |t| {
            for level in RestrictionLevel::ALL {
                black_box(unicode.admits(*level, t));
            }
            black_box(unicode.scripts(t));
            black_box(unicode.restricted_character(t, &profile));
            black_box(unicode.restriction_level_in(t, &profile));
        },
    );
    grows_in_line(
        "restriction level, two scripts that meet in none",
        |n| repeat("a\u{43e}", n / 2),
        |t| {
            black_box(unicode.restriction_level(t));
            black_box(unicode.admits_also(
                RestrictionLevel::HighlyRestrictive,
                t,
                &[&[Script::Latin, Script::Cyrillic], &[Script::Han]],
            ));
        },
    );
}

#[test]
fn a_scope_of_many_names_costs_time_in_line_with_its_names() {
    let unicode = Unicode::latest();
    let make = |count: usize| -> Vec<String> { (0..count).map(|i| format!("name{i}")).collect() };
    let (small, large) = (make(SMALL), make(LARGE));
    let first = fastest(|| {
        black_box(unicode.first_collision(black_box(&small)));
    });
    let second = fastest(|| {
        black_box(unicode.first_collision(black_box(&large)));
    });
    let ratio = second.as_secs_f64() / first.as_secs_f64().max(50e-6);
    println!("a scope: {first:?} then {second:?}, {ratio:.1} times");
    assert!(ratio < BOUND, "{ratio:.1}");
    // The input ceiling holds work to its length: a text of 8,192 code points at most is put in a
    // form, whatever their octets, and a text over it is refused with none.
    let parser = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .max_length(2048)
        .build()
        .unwrap();
    assert!(parser.parse(&"a".repeat(2049)).is_err());
    assert!(parser.parse(&"\u{20000}".repeat(2049)).is_err());
    let over = |text: String| {
        matches!(
            parser.parse(&text),
            Err(IdentifierParserError::Limit { .. })
        )
    };
    assert!(over(format!("x{}", "\u{301}".repeat(8192))));
    assert!(over("\u{fdfa}".repeat(8193)));
    assert!(over(format!("x{}", "\u{301}".repeat(1 << 20))));
}
