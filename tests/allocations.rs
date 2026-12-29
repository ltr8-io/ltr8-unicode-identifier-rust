//! What allocates. A read of a text already in its form, a refusal of a text already in its
//! form, a judgement, a property and a level allocate nothing, on refused texts too. A form that
//! changes the text makes the value, and a skeleton makes its string: those are counted for what
//! they are.
//!
//! The count is of the process, so this stands alone in its file, and it holds the one `unsafe`
//! of the repository: the system allocator, wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ltr8_unicode_identifier::{
    Base, IdentifierFormat, IdentifierParserError, IdentifierProfile, Normalization,
    RestrictionLevel, Script, Unicode, bidi_class, general_category, is_xid_continue,
    joiner_permitted,
};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
/// The bytes that are allocated and not yet freed.
static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        LIVE.fetch_add(layout.size(), Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        LIVE.fetch_add(size, Ordering::SeqCst);
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// What a piece of work makes and keeps: its result, the allocations it made, and the bytes that
/// are still allocated when it returns, which are its result's.
fn keep<R>(work: impl FnOnce() -> R) -> (R, usize, usize) {
    let (allocations, live) = (
        ALLOCATIONS.load(Ordering::SeqCst),
        LIVE.load(Ordering::SeqCst),
    );
    let result = work();
    (
        result,
        ALLOCATIONS.load(Ordering::SeqCst) - allocations,
        LIVE.load(Ordering::SeqCst) - live,
    )
}

fn count<R>(work: impl FnOnce() -> R) -> (R, usize) {
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    let result = work();
    (result, ALLOCATIONS.load(Ordering::SeqCst) - before)
}

fn a_read_a_refusal_and_a_judgement_allocate_nothing() {
    let profiles = [
        IdentifierProfile::builder().build().unwrap(),
        IdentifierProfile::builder()
            .medial("-")
            .normalization(Normalization::None)
            .build()
            .unwrap(),
        IdentifierProfile::builder()
            .continue_base(Base::Ascii)
            .normalization(Normalization::NfkcCasefold)
            .build()
            .unwrap(),
        IdentifierProfile::builder()
            .normalization(Normalization::AsciiCasefold)
            .build()
            .unwrap(),
    ];
    let formats: Vec<IdentifierFormat> = profiles
        .iter()
        .map(|profile| {
            IdentifierFormat::builder()
                .profile(profile.clone())
                .max_length(512)
                .build()
                .unwrap()
        })
        .collect();
    let long = "a".repeat(500);
    let marks = format!("a{}", "\u{301}".repeat(3));
    let texts: Vec<&[u8]> = vec![
        b"",
        b"a",
        b"abc_123",
        b"1a",
        b"a-",
        b"a--b",
        b"a-b",
        b"a b",
        b"\xFF",
        b"a\xFF",
        b"ab\xE2\x82",
        "caf\u{e9}".as_bytes(),
        "\u{43f}\u{440}\u{438}\u{43c}\u{435}\u{440}".as_bytes(),
        "a\u{200D}".as_bytes(),
        "\u{915}\u{94d}\u{200D}".as_bytes(),
        "\u{628}\u{200C}\u{645}".as_bytes(),
        "\u{1F600}".as_bytes(),
        long.as_bytes(),
        marks.as_bytes(),
    ];
    // The texts that a profile's form changes make a value, which is counted below.
    let changed: Vec<Vec<bool>> = profiles
        .iter()
        .map(|profile| {
            texts
                .iter()
                .map(|text| {
                    core::str::from_utf8(text)
                        .is_ok_and(|text| !profile.normalization().is_normalized(text))
                })
                .collect()
        })
        .collect();
    assert!(changed.iter().flatten().filter(|&&yes| yes).count() >= 4);
    let unicode = Unicode::latest();
    let (_, allocations) = count(|| {
        for (ti, text) in texts.iter().enumerate() {
            for (pi, format) in formats.iter().enumerate() {
                let _ = pi;
                // A refusal, or a read: a text already in its form is borrowed, and its refusal
                // makes no value and maps no index. Those that the form changes put prefixes in
                // it to find the index, and make the value to judge: they are counted below.
                if !changed[pi][ti] {
                    let _ = format.read(text).is_ok();
                }
            }
            let Ok(text) = core::str::from_utf8(text) else {
                continue;
            };
            for profile in &profiles {
                let _ = profile.violation(text);
                let _ = profile.identifier_end(text, 0);
                let _ = profile.is_identifier_character('a');
            }
            for level in RestrictionLevel::ALL {
                let _ = unicode.admits(*level, text);
                let _ = unicode.admits_also(
                    *level,
                    text,
                    &[&[Script::Latin], &[Script::Han, Script::Katakana]],
                );
            }
            let _ = unicode.restriction_level(text);
            let _ = unicode.restricted_character(text, &profiles[0]);
            let _ = unicode.confusable(text, "abc");
            for form in Normalization::ALL {
                let _ = form.is_normalized(text);
            }
            for (index, _) in text.char_indices() {
                let _ = joiner_permitted(text, index);
            }
            for c in text.chars() {
                let _ = (
                    general_category(c),
                    bidi_class(c),
                    is_xid_continue(c),
                    unicode.is_identifier_allowed(c),
                );
                let _ = unicode.script_extensions(c);
            }
        }
    });
    assert_eq!(allocations, 0);
}

/// A text that is kept holds no more than its size: a value, a skeleton and the names of a scope.
/// Its capacity is its length and the bytes still held are its length. A string collected from an
/// iterator would keep up to twice what it needs, so a form's text is shrunk.
/// The allocations are counted exactly only where the size is known before the text is made: a
/// copy, and the names of a scope. A form's text is made by the dependency, whose buffers grow
/// by its own rule, so only its bytes are asserted there.
fn what_is_kept_holds_no_more_than_its_size() {
    let nfkc = IdentifierProfile::builder()
        .normalization(Normalization::Nfkc)
        .build()
        .unwrap();
    let format = IdentifierFormat::builder()
        .profile(nfkc)
        .max_length(2048)
        .build()
        .unwrap();
    // A form that changes nothing in a text is a copy, of known size: one allocation of it.
    let plain = "a".repeat(600);
    let (value, allocations, bytes) = keep(|| Normalization::None.apply(&plain).into_owned());
    assert_eq!(
        (value.len(), value.capacity(), allocations, bytes),
        (600, 600, 1, 600)
    );
    let (value, allocations, bytes) = keep(|| Normalization::Nfkc.apply(&plain).into_owned());
    assert_eq!(
        (value.len(), value.capacity(), allocations, bytes),
        (600, 600, 1, 600)
    );
    // Every form that changes a text keeps it at its size: capacity is length, and the bytes held
    // are its length. Each has a text it changes, of a size no power of two would fit.
    for (form, text) in [
        (Normalization::Nfc, "e\u{301}".repeat(600)),
        (Normalization::Nfd, "\u{e9}".repeat(600)),
        (Normalization::Nfkc, "\u{ff21}".repeat(600)),
        (Normalization::Nfkd, "\u{ff21}".repeat(600)),
        (Normalization::NfkcCasefold, "A".repeat(600)),
        (Normalization::NfkcCasefold, "\u{c9}\u{ad}".repeat(300)),
        (Normalization::AsciiCasefold, "A".repeat(600)),
    ] {
        let (value, _, bytes) = keep(|| form.apply(&text).into_owned());
        assert_ne!(value, text, "{form:?} changes the text");
        assert_eq!(
            (value.capacity(), bytes),
            (value.len(), value.len()),
            "{form:?}"
        );
    }
    // A form that changes the text is collected, then shrunk: its size, in bytes.
    let wide = "\u{ff21}".repeat(600);
    let (value, _, bytes) = keep(|| Normalization::Nfkc.apply(&wide).into_owned());
    assert_eq!((value.len(), value.capacity(), bytes), (600, 600, 600));
    let (value, _, bytes) = keep(|| format.read(&wide).unwrap().into_owned());
    assert_eq!((value.len(), value.capacity(), bytes), (600, 600, 600));
    // A refusal after a form holds no value: it keeps nothing, and its index is into the text, at
    // the '!' after 600 characters of 3 bytes. The prefix forms that find it are made and dropped.
    let (error, allocations, bytes) = keep(|| format.read(&format!("{wide}!")).unwrap_err());
    let IdentifierParserError::Syntax { index, .. } = error else {
        panic!("a refusal of the syntax")
    };
    assert_eq!((index, bytes), (1800, 0));
    assert!(allocations >= 1);
    // The decomposition of U+FDFA is 21 times its text, and what is kept is the text alone.
    let long = format!("{}!", "\u{fdfa}".repeat(600));
    let (value, _, bytes) = keep(|| Normalization::Nfkc.apply(&long).into_owned());
    assert_eq!(
        (value.len(), value.capacity(), bytes),
        (19_801, 19_801, 19_801)
    );
    let big = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::Nfkc)
                .build()
                .unwrap(),
        )
        .max_length(2048)
        .build()
        .unwrap();
    let (error, _, bytes) = keep(|| big.read(&long[..300]).unwrap_err());
    assert!(matches!(error, IdentifierParserError::Syntax { .. }));
    assert_eq!(bytes, 0);
    let unicode = Unicode::latest();
    let (skeleton, _, bytes) = keep(|| unicode.skeleton(&long));
    assert_eq!(
        (skeleton.capacity(), bytes),
        (skeleton.len(), skeleton.len())
    );
    let latin_and_cyrillic = "p\u{430}".repeat(500);
    let (skeleton, _, bytes) = keep(|| unicode.skeleton(&latin_and_cyrillic));
    assert_eq!(
        (skeleton.len(), skeleton.capacity(), bytes),
        (1000, 1000, 1000)
    );
    // A scope keeps a skeleton and a name, each shrunk to its size. The count of allocations is the
    // skeleton's, which grows with the name, so only the bytes are held: a name of 1,000 bytes
    // keeps 2 x 999 more than one of 1, over the same node of the tree.
    let kept = |name: &str| {
        let mut scope = unicode.confusable_scope();
        let ((), allocations, bytes) = keep(|| {
            let _ = scope.add(name);
        });
        (allocations, bytes)
    };
    // A collision holds the name kept and the name added, each at its size.
    let mut scope = unicode.confusable_scope();
    assert!(scope.add(&"p".repeat(700)).is_none());
    let (collision, _, bytes) = keep(|| scope.add(&format!("{}\u{440}", "p".repeat(699))));
    let collision = collision.expect("a collision");
    assert_eq!((collision.first.len(), collision.second.len()), (700, 701));
    assert_eq!(
        (
            collision.first.capacity(),
            collision.second.capacity(),
            bytes
        ),
        (700, 701, 700 + 701)
    );
    let (one, many) = (kept("a"), kept(&"a".repeat(1000)));
    assert_eq!(many.1 - one.1, 2 * 999);
}

/// A text of many marks in a row costs the form a buffer that grows by doubling, and no allocation
/// for each mark. The README says so: it is the one place a read of a text in its form allocates.
fn a_long_run_of_marks_allocates_by_doubling() {
    let profile = IdentifierProfile::builder().build().unwrap();
    let text = format!("x{}", "\u{323}".repeat(100_000));
    let (verdict, allocations) = count(|| profile.violation(&text));
    assert!(verdict.is_none());
    assert!(allocations <= 100, "{allocations}");
    let (_, allocations) = count(|| Unicode::latest().skeleton(&text).len());
    assert!(allocations <= 100, "{allocations}");
}

/// A refusal of a text of 8,192 code points that a form changes puts O(log n) prefixes in the form
/// to find its index, and not one for each code point: a scan of every prefix would make 8,192
/// strings, and this is far under that.
fn a_refusal_in_a_long_text_forms_few_prefixes() {
    let format = IdentifierFormat::builder()
        .profile(
            IdentifierProfile::builder()
                .normalization(Normalization::NfkcCasefold)
                .build()
                .unwrap(),
        )
        .max_length(2048)
        .build()
        .unwrap();
    // One letter, 8,190 soft hyphens that the form deletes, and the character refused.
    let text = format!("A{}!", "\u{AD}".repeat(8190));
    assert_eq!(text.chars().count(), 8192);
    let (error, allocations) = count(|| format.read(&text).unwrap_err());
    let IdentifierParserError::Syntax { index, .. } = error else {
        panic!("a refusal of the syntax")
    };
    assert_eq!(index, text.len() - 1);
    assert!(allocations < 100, "{allocations}");
    // A quiet read makes no error, and so forms no prefix to find an index: it allocates no more
    // than the read of the text that ends in a letter, which is accepted.
    let accepted = format!("A{}b", "\u{AD}".repeat(8190));
    let (value, read) = count(|| format.try_read(&accepted).is_some());
    assert!(value);
    for quiet in [
        count(|| format.try_read(&text).is_none()),
        count(|| format.try_read_str(&text).is_none()),
        count(|| format.try_read_value(&text, |_, _| ()).is_none()),
        count(|| !format.is_valid(&text)),
        count(|| !format.is_writable(&text)),
    ] {
        assert!(quiet.0);
        assert!(quiet.1 <= read, "{} against {read}", quiet.1);
    }
}

/// The one exception, held as the README states it: a run of five marks or more that a quick
/// check cannot settle takes the heap in the dependency's buffers, of four characters, under NFC,
/// NFKC and the fold, and nowhere else. A run that the quick check settles takes none, of any
/// length and under every form. A format's checks and quiet reads of a text in its form allocate
/// exactly as `is_normalized` does.
fn a_check_takes_the_heap_only_for_a_run_a_quick_check_cannot_settle() {
    use Normalization as N;
    let opened = [N::Nfc, N::Nfkc, N::NfkcCasefold];
    let format_of = |form: N| {
        IdentifierFormat::builder()
            .profile(
                IdentifierProfile::builder()
                    .normalization(form)
                    .build()
                    .unwrap(),
            )
            .build()
            .unwrap()
    };
    // U+0301 may compose, so NFC's quick check leaves a run of it open; U+0316 composes with
    // nothing, and the quick check settles it.
    for (mark, open) in [("\u{301}", true), ("\u{316}", false)] {
        for marks in [1, 4, 5, 6, 30, 60] {
            let text = format!("q{}", mark.repeat(marks));
            for form in Normalization::ALL {
                let format = format_of(*form);
                let (normalized, checked) = count(|| form.is_normalized(&text));
                assert!(normalized, "{form:?} {marks}");
                let heap = open && marks > 4 && opened.contains(form);
                assert_eq!(checked > 0, heap, "{form:?} {mark:?} {marks}: {checked}");
                for quiet in [
                    count(|| format.is_valid(&text)),
                    count(|| format.is_writable(&text)),
                    count(|| format.try_read(&text).is_some()),
                    count(|| format.try_read_str(&text).is_some()),
                ] {
                    // Past 30 marks the limit refuses the text before its form is asked.
                    let read = marks <= 30;
                    assert_eq!(
                        quiet,
                        (read, if read { checked } else { 0 }),
                        "{form:?} {mark:?} {marks}"
                    );
                }
            }
        }
    }
    // The figures the README gives: twice for five, six times for thirty, under NFC and NFKC.
    let (five, thirty) = (
        format!("q{}", "\u{301}".repeat(5)),
        format!("q{}", "\u{301}".repeat(30)),
    );
    for form in [N::Nfc, N::Nfkc] {
        assert_eq!(count(|| form.is_normalized(&five)), (true, 2), "{form:?}");
        assert_eq!(count(|| form.is_normalized(&thirty)), (true, 6), "{form:?}");
    }
    // The fold of a text that it changes is made, and its buffers take the heap for such a run.
    let changed = format!("A{}", "\u{316}".repeat(5));
    let (normalized, folded) = count(|| N::NfkcCasefold.is_normalized(&changed));
    assert!(!normalized && folded > 0, "{folded}");
}

/// One test alone runs each in turn: the harness runs separate tests at once, on threads of one
/// process, and what one allocates would be counted in another's window.
#[test]
fn allocations_are_counted() {
    a_read_a_refusal_and_a_judgement_allocate_nothing();
    what_is_kept_holds_no_more_than_its_size();
    a_long_run_of_marks_allocates_by_doubling();
    a_refusal_in_a_long_text_forms_few_prefixes();
    a_check_takes_the_heap_only_for_a_run_a_quick_check_cannot_settle();
}
