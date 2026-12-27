//! Measures what the library costs in time: `measure`, in release mode, prints a line for each
//! question: the nanoseconds of one call, over a text of the size said. Each text is the dearest
//! that the question has, as `tests/cost.rs` holds it, and the peak memory of the dearest, as a
//! multiple of the text's bytes, at 65,536 and at 1,048,576 characters.
//!
//! The sizes of what the tables add to a program are measured by `scripts/measure-size.sh`.

// The one `unsafe` is the allocator that finds the peak, which passes every call on unchanged.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use ltr8_unicode_identifier::{
    IdentifierFormat, IdentifierProfile, Normalization, RestrictionLevel, Unicode, bidi_class,
    general_category, is_xid_continue, is_xid_start, joiner_permitted,
};

/// An allocator that keeps the most bytes that were live at once since `reset`, to measure the peak
/// memory of a call. It is the one `unsafe` of the example, and passes every call on unchanged.
struct Peak;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static HIGH: AtomicUsize = AtomicUsize::new(0);

fn grow(by: usize) {
    let live = LIVE.fetch_add(by, Ordering::Relaxed) + by;
    HIGH.fetch_max(live, Ordering::Relaxed);
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grow(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if size > layout.size() {
            grow(size - layout.size());
        } else {
            LIVE.fetch_sub(layout.size() - size, Ordering::Relaxed);
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static PEAK: Peak = Peak;

/// The most bytes that a call has live at once, above those live before it.
fn peak(work: impl FnOnce()) -> usize {
    let before = LIVE.load(Ordering::Relaxed);
    HIGH.store(before, Ordering::Relaxed);
    work();
    HIGH.load(Ordering::Relaxed) - before
}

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

/// A mark of each combining class from 232 down, the highest class first: U+0315 of 232, U+0301 of
/// 230, U+0316 of 220 and so on. A mark is chosen that no form changes or composes with `x`.
fn mark_of_each_class() -> Vec<char> {
    let mut found: Vec<(u8, char)> = Vec::new();
    for c in (0x300..=0x1FFFFu32).filter_map(char::from_u32) {
        let class = unicode_normalization::char::canonical_combining_class(c);
        if class == 0 || class > 232 || found.iter().any(|(known, _)| *known == class) {
            continue;
        }
        let single = c.to_string();
        let whole = format!("x{c}");
        if [
            Normalization::Nfc,
            Normalization::Nfkd,
            Normalization::NfkcCasefold,
        ]
        .iter()
        .all(|form| form.apply(&single) == single && form.apply(&whole) == whole)
        {
            found.push((class, c));
        }
    }
    found.sort_by_key(|(class, _)| std::cmp::Reverse(*class));
    found.into_iter().map(|(_, c)| c).collect()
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
    let format = IdentifierFormat::builder()
        .profile(profile.clone())
        .build()
        .unwrap();
    let large = IdentifierFormat::builder()
        .profile(profile.clone())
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
        "read, 16 octets of ASCII, accepted",
        "16 B",
        nanos(200_000, || {
            black_box(format.read(black_box(ascii))).ok();
        }),
    );
    line(
        "read, 16 octets of ASCII, refused at the end",
        "16 B",
        nanos(200_000, || {
            black_box(format.read(black_box("identifier_name-"))).ok();
        }),
    );
    let full = "a".repeat(256);
    line(
        "read, 256 code points, the default limit",
        "256 B",
        nanos(20_000, || {
            black_box(format.read(black_box(full.as_str()))).ok();
        }),
    );
    let full = "\u{e9}".repeat(2048);
    line(
        "read, 2,048 code points, the upper bound, accented",
        "4096 B",
        nanos(2_000, || {
            black_box(large.read(black_box(full.as_str()))).ok();
        }),
    );
    let decomposed = "e\u{301}".repeat(1024);
    line(
        "read, 2,048 code points, to be composed",
        "3072 B",
        nanos(2_000, || {
            black_box(large.read(black_box(decomposed.as_str()))).ok();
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

    // The dearest read: U+FDFA, 18 characters in NFKC, to the limit in code points, refused at
    // byte 6 and still made into its form whole.
    for (name, form) in [
        ("NFKC", Normalization::Nfkc),
        ("NFKC_CASEFOLD", Normalization::NfkcCasefold),
    ] {
        for limit in [256usize, 2048] {
            let profile = IdentifierProfile::builder()
                .normalization(form)
                .build()
                .unwrap();
            let format = IdentifierFormat::builder()
                .profile(profile)
                .max_length(limit as u64)
                .build()
                .unwrap();
            let text = "\u{fdfa}".repeat(limit);
            line(
                &format!("read, {name}, U+FDFA to the limit, refused at byte 6"),
                &format!("{} B", text.len()),
                nanos(2_000, || {
                    black_box(format.read(black_box(text.as_str()))).ok();
                }),
            );
        }
    }

    // The dearest read that is read: a text of 8,192 code points, the input ceiling, under each
    // form, in which no run holds more than 30 marks. The slowest found is U+1F82 and 30 of
    // U+0344, over and over: each group is 63 non-starters in a row in the form, which the crate
    // sorts. The texts of one letter and 8,191 marks are refused for their run, and are timed so.
    println!(
        "\n{:<54} {:>10} {:>14}",
        "read at the input ceiling, best of 200", "text", "time of a call"
    );
    let classes = mark_of_each_class();
    let descending = |count: usize, length: usize| {
        let mut text = String::from("x");
        let marks = &classes[..count];
        for (n, mark) in marks.iter().enumerate() {
            let run = (length - 1) / count + usize::from(n < (length - 1) % count);
            text.extend(std::iter::repeat_n(*mark, run));
        }
        assert_eq!(text.chars().count(), length);
        text
    };
    let groups = |group: &str, length: usize| {
        let mut text = group.repeat(length / group.chars().count() + 1);
        text.truncate(
            text.char_indices()
                .nth(length)
                .map_or(text.len(), |(index, _)| index),
        );
        assert_eq!(text.chars().count(), length);
        text
    };
    let ceiling: [(String, String); 7] = [
        (
            "U+1F82 and 30 of U+0344, repeated".into(),
            groups(&format!("\u{1f82}{}", "\u{344}".repeat(30)), 8192),
        ),
        (
            "a letter and 30 of U+0301 and U+0316 alternating, repeated".into(),
            groups(&format!("x{}", "\u{301}\u{316}".repeat(15)), 8192),
        ),
        (
            "a letter and marks of 24 classes, refused".into(),
            descending(24, 8192),
        ),
        (
            "a letter and marks of two classes, refused".into(),
            descending(2, 8192),
        ),
        (
            "a letter and marks of two classes that alternate, refused".into(),
            format!("x{}", "\u{301}\u{316}".repeat(4095) + "\u{301}"),
        ),
        ("U+FDFA, 8,192 times".into(), "\u{fdfa}".repeat(8192)),
        ("letters of ASCII".into(), "a".repeat(8192)),
    ];
    for (name, text) in &ceiling {
        for (form_name, form) in [
            ("NONE", Normalization::None),
            ("NFC", Normalization::Nfc),
            ("NFD", Normalization::Nfd),
            ("NFKC", Normalization::Nfkc),
            ("NFKD", Normalization::Nfkd),
            ("NFKC_CASEFOLD", Normalization::NfkcCasefold),
            ("ASCII_CASEFOLD", Normalization::AsciiCasefold),
        ] {
            let format = IdentifierFormat::builder()
                .profile(
                    IdentifierProfile::builder()
                        .normalization(form)
                        .build()
                        .unwrap(),
                )
                .max_length(2048)
                .build()
                .unwrap();
            let mut best = f64::MAX;
            for _ in 0..200 {
                let start = Instant::now();
                black_box(format.read(black_box(text.as_str()))).ok();
                best = best.min(start.elapsed().as_secs_f64() * 1e9);
            }
            line(&format!("{form_name}, {name}"), "8,192 cp", best);
        }
    }

    // A text over the ceiling is refused before its form is asked for, and a text of more than
    // four octets for each code point of it is refused by its size, and its index is found by
    // reading no more than 8,192 code points.
    let over = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::NfkcCasefold)
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    for (name, text) in [
        ("8,193 letters of ASCII, refused", "a".repeat(8193)),
        ("32,769 letters of ASCII, refused", "a".repeat(32_769)),
        ("1,048,576 letters of ASCII, refused", "a".repeat(1 << 20)),
        ("8,193 of U+20000, refused", "\u{20000}".repeat(8193)),
    ] {
        line(
            &format!("NFKC_CASEFOLD, {name}"),
            &format!("{} B", text.len()),
            nanos(2_000, || {
                black_box(over.read(black_box(text.as_str()))).ok();
            }),
        );
    }

    println!(
        "\n{:<54} {:>10} {:>14} {:>10}",
        "peak memory of one call", "text", "time", "peak"
    );
    let mark = |n: usize| format!("x{}", "\u{323}".repeat(n));
    let reorder = |n: usize| format!("x{}", "\u{301}\u{316}\u{302}\u{323}".repeat(n / 4));
    let fdfa = |n: usize| "\u{fdfa}".repeat(n / 4);
    let expand = |n: usize| "\u{fdfa}\u{2474}\u{ff21}".repeat(n / 3);
    type Ask<'a> = Box<dyn Fn(&str) + 'a>;
    type Question<'a> = (&'a str, &'a dyn Fn(usize) -> String, Ask<'a>);
    let questions: Vec<Question> = vec![
        (
            "violation, NFC, a run of one mark",
            &mark,
            Box::new(|t| {
                black_box(profile.violation(t));
            }),
        ),
        (
            "Nfc.apply, marks to reorder",
            &reorder,
            Box::new(|t| {
                black_box(Normalization::Nfc.apply(t));
            }),
        ),
        (
            "Nfkc.apply, U+FDFA",
            &fdfa,
            Box::new(|t| {
                black_box(Normalization::Nfkc.apply(t));
            }),
        ),
        (
            "NfkcCasefold.apply, marks to reorder",
            &reorder,
            Box::new(|t| {
                black_box(Normalization::NfkcCasefold.apply(t));
            }),
        ),
        (
            "skeleton, marks to reorder",
            &reorder,
            Box::new(|t| {
                black_box(unicode.skeleton(t));
            }),
        ),
        (
            "skeleton, expanding characters",
            &expand,
            Box::new(|t| {
                black_box(unicode.skeleton(t));
            }),
        ),
    ];
    for n in [65_536usize, 1_048_576] {
        for (name, make, ask) in &questions {
            let text = make(n);
            let mut used = 0;
            let start = Instant::now();
            used = used.max(peak(|| ask(&text)));
            let elapsed = start.elapsed();
            println!(
                "{name:<54} {:>8} B {:>11.2} ms {:>6.1}x",
                text.len(),
                elapsed.as_secs_f64() * 1e3,
                used as f64 / text.len() as f64
            );
        }
    }
}
