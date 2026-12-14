//! Measures what the library costs in time: `measure`, in release mode, prints a line for each
//! question: the nanoseconds of one call, over a text of the size said. Each text is the dearest
//! that the question has, as `tests/cost.rs` holds it. Peak memory: run under `/usr/bin/time -l` on
//! macOS or `-v` on Linux.
//!
//! The sizes of what the tables add to a program are measured by `scripts/measure-size.sh`.

use std::hint::black_box;
use std::time::Instant;

use ltr8_unicode_identifier::{
    IdentifierParser, IdentifierProfile, Normalization, RestrictionLevel, Unicode, bidi_class,
    general_category, is_xid_continue, is_xid_start, joiner_permitted,
};

/// The nanoseconds of one call, the fastest of five runs of as many calls as make `budget` of them.
fn nanos(calls: u32, mut work: impl FnMut()) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..calls {
            work();
        }
        best = best.min(start.elapsed().as_secs_f64() * 1e9 / f64::from(calls));
    }
    best
}

fn line(name: &str, size: &str, nanos: f64) {
    println!("{name:<54} {size:>10} {nanos:>14.1} ns");
}

fn main() {
    let unicode = Unicode::latest();
    let profile = IdentifierProfile::builder().build().unwrap();
    let nfd = IdentifierProfile::builder()
        .normalization(Normalization::Nfd)
        .build()
        .unwrap();
    let parser = IdentifierParser::builder(profile.clone()).build().unwrap();
    let large = IdentifierParser::builder(profile.clone())
        .max_length(2048)
        .build()
        .unwrap();

    println!("{:<54} {:>10} {:>14}", "question", "text", "time of a call");
    // The tables: a character at a time, over every code point so that no row is cached.
    let all: Vec<char> = (0..=0x10FFFFu32).filter_map(char::from_u32).collect();
    let per = |name: &str, f: &dyn Fn(char) -> u32| {
        let total = nanos(3, || {
            let mut sum = 0u32;
            for &c in &all {
                sum = sum.wrapping_add(f(black_box(c)));
            }
            black_box(sum);
        });
        line(name, "1 code point", total / all.len() as f64);
    };
    per("XID_Continue, over every code point", &|c| {
        u32::from(is_xid_continue(c))
    });
    per("XID_Start, over every code point", &|c| {
        u32::from(is_xid_start(c))
    });
    per("General_Category, over every code point", &|c| {
        general_category(c) as u32
    });
    per("Bidi_Class, over every code point", &|c| {
        bidi_class(c) as u32
    });
    per("Script_Extensions, over every code point", &|c| {
        unicode.script_extensions(c).len() as u32
    });
    per("Identifier_Status, over every code point", &|c| {
        u32::from(unicode.is_identifier_allowed(c))
    });
    let ascii = "identifier_name9";
    line(
        "parse, 16 octets of ASCII, accepted",
        "16 B",
        nanos(200_000, || {
            black_box(parser.parse(black_box(ascii))).ok();
        }),
    );
    line(
        "parse, 16 octets of ASCII, refused at the end",
        "16 B",
        nanos(200_000, || {
            black_box(parser.parse(black_box("identifier_name-"))).ok();
        }),
    );
    let full = "a".repeat(256);
    line(
        "parse, 256 octets, the default limit",
        "256 B",
        nanos(20_000, || {
            black_box(parser.parse(black_box(full.as_str()))).ok();
        }),
    );
    let full = "\u{e9}".repeat(1024);
    line(
        "parse, 2,048 octets, the upper bound, accented",
        "2048 B",
        nanos(2_000, || {
            black_box(large.parse(black_box(full.as_str()))).ok();
        }),
    );
    let decomposed = "e\u{301}".repeat(680);
    line(
        "parse, 2,040 octets, to be composed",
        "2048 B",
        nanos(2_000, || {
            black_box(large.parse(black_box(decomposed.as_str()))).ok();
        }),
    );
    // The dearest texts, each at 65,536 characters.
    let n = 65_536;
    let texts: [(&str, String); 7] = [
        (
            "one mark after one letter, run of NFC maybe",
            format!("x{}", "\u{323}".repeat(n)),
        ),
        (
            "marks to reorder",
            format!("x{}", "\u{301}\u{316}\u{302}\u{323}".repeat(n / 4)),
        ),
        (
            "growing decomposition, NFKC of U+FDFA",
            "\u{fdfa}".repeat(n / 4),
        ),
        (
            "a joiner after a long run of marks (A2, B)",
            format!("\u{915}{}\u{94d}\u{200D}", "\u{93c}".repeat(n)),
        ),
        (
            "joiners between joining letters (A1)",
            format!("{}\u{628}", "\u{628}\u{64e}\u{200C}\u{64e}".repeat(n / 4)),
        ),
        (
            "skeleton, expanding characters",
            "\u{fdfa}\u{2474}\u{ff21}".repeat(n / 3),
        ),
        (
            "every script of Han, a level and its scripts",
            (0..n as u32)
                .map(|i| char::from_u32(0x4E00 + i % 4000).unwrap())
                .collect(),
        ),
    ];
    let calls = 3;
    for (name, text) in &texts {
        let size = format!("{} ch", text.chars().count());
        line(
            &format!("violation, {name}"),
            &size,
            nanos(calls, || {
                black_box(profile.violation(black_box(text)));
            }),
        );
    }
    let (marks, expand, joiners, security, han) = (
        &texts[1].1,
        &texts[2].1,
        &texts[4].1,
        &texts[5].1,
        &texts[6].1,
    );
    for (name, form) in [
        ("NFC", Normalization::Nfc),
        ("NFD", Normalization::Nfd),
        ("NFKC", Normalization::Nfkc),
        ("NFKD", Normalization::Nfkd),
        ("NFKC_CASEFOLD", Normalization::NfkcCasefold),
    ] {
        line(
            &format!("{name}, marks to reorder"),
            "65,536 ch",
            nanos(calls, || {
                black_box(form.apply(black_box(marks)));
            }),
        );
        line(
            &format!("{name}, growing decomposition"),
            "16,384 ch",
            nanos(calls, || {
                black_box(form.apply(black_box(expand)));
            }),
        );
    }
    let ordered = format!("x{}", "\u{316}\u{323}\u{301}\u{302}".repeat(n / 4));
    line(
        "violation in NFD, marks in order",
        "65,536 ch",
        nanos(calls, || {
            black_box(nfd.violation(black_box(&ordered)));
        }),
    );
    line(
        "NFKC_CASEFOLD, joiners between letters (it removes them)",
        "65,536 ch",
        nanos(calls, || {
            black_box(Normalization::NfkcCasefold.apply(black_box(joiners)));
        }),
    );
    line(
        "joiner_permitted, one A1 joiner",
        "5 ch",
        nanos(1_000_000, || {
            black_box(joiner_permitted(
                black_box("\u{628}\u{64e}\u{200C}\u{64e}\u{645}"),
                4,
            ));
        }),
    );
    line(
        "skeleton, expanding characters",
        "65,536 ch",
        nanos(calls, || {
            black_box(unicode.skeleton(black_box(security)));
        }),
    );
    line(
        "restriction level, ASCII",
        "16 B",
        nanos(2_000_000, || {
            black_box(unicode.restriction_level(black_box(ascii)));
        }),
    );
    line(
        "restriction level, 4,000 Han",
        "65,536 ch",
        nanos(calls, || {
            black_box(unicode.restriction_level(black_box(han)));
        }),
    );
    line(
        "admits, every level, 4,000 Han",
        "65,536 ch",
        nanos(calls, || {
            for level in RestrictionLevel::ALL {
                black_box(unicode.admits(*level, black_box(han)));
            }
        }),
    );
    let names: Vec<String> = (0..4096).map(|i| format!("name{i}")).collect();
    line(
        "first_collision over 4,096 names, none",
        "4,096 names",
        nanos(10, || {
            black_box(unicode.first_collision(black_box(&names)));
        }),
    );
}
