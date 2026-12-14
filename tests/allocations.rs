//! What allocates. A read of a text already in its form, a refusal that holds no value, a
//! judgement, a property and a level allocate nothing, on refused texts too. A form that changes
//! the text makes the value, and a skeleton makes its string: those are counted for what they are.
//!
//! The count is of the process, so this stands alone in its file, and it holds the one `unsafe`
//! of the repository: the system allocator, wrapped to count.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ltr8_unicode_identifier::{
    Base, IdentifierParser, IdentifierProfile, Normalization, RestrictionLevel, Script, Unicode,
    bidi_class, general_category, is_xid_continue, joiner_permitted,
};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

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
    let parsers: Vec<IdentifierParser> = profiles
        .iter()
        .map(|profile| {
            IdentifierParser::builder(profile.clone())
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
            for (pi, parser) in parsers.iter().enumerate() {
                let _ = pi;
                // A refusal, or a read: a text already in its form is borrowed, and a refusal that
                // holds no value makes none. Those that the form changes are counted below.
                if !changed[pi][ti] {
                    let _ = parser.parse(text).is_ok();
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

fn what_makes_a_string_is_counted_for_what_it_is() {
    let parser = IdentifierParser::builder(IdentifierProfile::builder().build().unwrap())
        .build()
        .unwrap();
    // The form changes the text: one value, and a refusal after it holds that value.
    let (read, allocations) = count(|| parser.parse("e\u{301}x").unwrap().into_owned());
    assert_eq!(read, "\u{e9}x");
    assert!(allocations >= 1);
    let (_, allocations) = count(|| parser.parse("e\u{301}-").unwrap_err());
    assert!(allocations >= 1);
    // A skeleton is a string, and a name added to a scope is kept.
    let unicode = Unicode::latest();
    let (_, allocations) = count(|| unicode.skeleton("paypal"));
    assert!(allocations >= 1);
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

/// One test alone runs each in turn: the harness runs separate tests at once, on threads of one
/// process, and what one allocates would be counted in another's window.
#[test]
fn allocations_are_counted() {
    a_read_a_refusal_and_a_judgement_allocate_nothing();
    what_makes_a_string_is_counted_for_what_it_is();
    a_long_run_of_marks_allocates_by_doubling();
}
