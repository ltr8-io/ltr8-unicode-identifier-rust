# ltr8-unicode-identifier-rust

`ltr8-unicode-identifier` is a Rust library for Unicode identifiers and their security. It answers
the identifier characters of [UAX #31](https://www.unicode.org/reports/tr31/), the normalization
forms of [UAX #15](https://www.unicode.org/reports/tr15/), and the profiles, skeletons and
restriction levels of [UTS #39](https://www.unicode.org/reports/tr39/), and it reads an identifier
with a parser that refuses a text with a reason and a place. It needs no standard library, uses no
`unsafe`, and has one dependency, `unicode-normalization`, for the forms.

It is the Rust port of the ltr8-unicode-identifier project, one library in several languages, whose
hub is [ltr8-io/ltr8-unicode-identifier](https://github.com/ltr8-io/ltr8-unicode-identifier). The
documentation of the ltr8 libraries is published at https://ltr8.io.

Nothing is released yet.

## Use

```rust
use ltr8_unicode_identifier::{
    Base, Constraint, IdentifierError, IdentifierParser, IdentifierProfile, Normalization,
    RestrictionLevel, Rule, Script, Unicode, general_category, is_xid_start,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A profile says what an identifier is. This one is the default, XID and NFC, with `-` between
    // two parts, as in `user-name`.
    let profile = IdentifierProfile::builder().medial("-").build()?;
    let parser = IdentifierParser::builder(profile.clone()).max_length(64).build()?;

    // A text in its form is read as it is, borrowed. One that is not is made into the form.
    assert_eq!(parser.parse("user-name")?, "user-name");
    assert_eq!(parser.parse("cafe\u{301}")?, "caf\u{e9}");
    // Octets are read as UTF-8, and a byte that is no UTF-8 is refused at its place.
    assert_eq!(parser.parse(b"abc")?, "abc");

    // A refusal has a rule and the index of a byte, and its message holds no character.
    let refused = parser.parse("user-").unwrap_err();
    assert!(matches!(
        refused,
        IdentifierError::Syntax { rule: Rule::MedialAtEnd, index: 4, .. }
    ));
    assert_eq!(
        refused.to_string(),
        "no identifier: a medial character at the end (MEDIAL_AT_END), at byte 4"
    );
    assert!(matches!(
        parser.parse(&"a".repeat(65)),
        Err(IdentifierError::Constraint { constraint: Constraint::MaxLength, .. })
    ));

    // A profile answers on its own, with the place and the code point.
    let violation = profile.violation("1abc").expect("a digit does not start");
    assert_eq!(violation.rule, Rule::NotStartCharacter);
    assert_eq!((violation.index, violation.code_point), (Some(0), Some('1')));
    assert_eq!(profile.identifier_end("name-x y", 0), 6);

    // The forms, and the properties that the identifier rules are made of.
    assert_eq!(Normalization::NfkcCasefold.apply("\u{fb01}Le"), "file");
    assert!(is_xid_start('\u{3b1}') && !is_xid_start('_'));
    assert_eq!(format!("{:?}", general_category('A')), "UppercaseLetter");

    // The security mechanisms are asked of a version of Unicode.
    let unicode = Unicode::latest();
    assert!(unicode.confusable("paypal", "p\u{430}ypal"));
    assert_eq!(unicode.skeleton("p\u{430}ypal"), unicode.skeleton("paypal"));
    assert_eq!(unicode.restriction_level("p\u{430}ypal"), RestrictionLevel::MinimallyRestrictive);
    let russian = "\u{43f}\u{440}\u{438}\u{43c}\u{435}\u{440}";
    assert!(unicode.admits(RestrictionLevel::HighlyRestrictive, russian));
    assert_eq!(unicode.scripts("a\u{3b1}"), [Script::Greek, Script::Latin]);
    let mut names = unicode.confusable_scope();
    assert!(names.add("paypal").is_none());
    assert_eq!(names.look_alike("p\u{430}ypal"), Some("paypal"));
    assert_eq!(Base::Xid, profile.start_base());
    Ok(())
}
```

## The public surface

| Item | What it is |
|---|---|
| `IdentifierProfile`, `IdentifierProfile::builder()`, `IdentifierProfileBuilder` | What an identifier is: `start_base`, `continue_base` (`Base::{Xid, Id, Ascii, None}`), `start_add`, `continue_add`, `medial`, `exclude`, `normalization`, and `build()`, which refuses an incoherent profile |
| `profile.violation(text)`, `identifier_end(text, from)`, `is_start`, `is_continue`, `is_medial`, `is_identifier_character`, `adds` | What is wrong with a text as an identifier, where one that starts at a byte ends, and what a character is to the profile; the accessors of the seven parts |
| `IdentifierParser`, `IdentifierParser::builder(profile)`, `IdentifierParserBuilder` | A reader with `min_length` and `max_length`, in bytes of UTF-8, and `parse(text)` |
| `IdentifierError`, `Violation`, `Rule`, `Constraint`, `IncoherentProfile`, `ParserBuildError` | Why a text is refused, with `Rule` and `Constraint` named as the hub names them, `name()`; why a profile is incoherent; why options make no parser |
| `Normalization` | `None`, `Nfc`, `Nfd`, `Nfkc`, `Nfkd`, `NfkcCasefold`, `AsciiCasefold`, with `apply(text)`, which borrows a text that is in the form, and `is_normalized(text)` |
| `is_xid_start`, `is_xid_continue`, `is_id_start`, `is_id_continue`, `is_default_ignorable`, `is_whitespace`, `is_pattern_whitespace`, `is_virama`, `joining_type`, `general_category`, `bidi_class`, `Script::of`, `ZWNJ`, `ZWJ`, `UNICODE_VERSION` | The properties, of the version of Unicode of the tables; `GeneralCategory`, `BidiClass`, `JoiningType` and `Script` are the types they answer |
| `joiner_permitted(text, index)` | Whether the U+200C or U+200D at a byte index stands in a context that UTS #39 section 3.1.1.1 permits |
| `Unicode::latest()`, `Unicode::of(version)`, `UnicodeVersion` | The tables of UTS #39 of one version of Unicode: 15.0, 15.1, 16.0, 17.0 or 18.0 |
| `unicode.is_identifier_allowed`, `script_extensions`, `scripts`, `skeleton`, `confusable`, `confusable_scope`, `first_collision`, `restricted_character`, `restriction_level`, `restriction_level_in`, `admits`, `admits_also`, `admits_in` | The security mechanisms; `RestrictionLevel`, `ConfusableScope` and `Collision` are what they take and answer |

A text is anything that gives its bytes, `T: AsRef<[u8]> + ?Sized`, to `parse`: a `str`, a `String`,
or octets that may be no UTF-8. The other questions take a `&str`. An index counts bytes and stands
before a character. A read that answers nothing where it refuses is `parse(text).ok()`.

The value is a `Cow<str>`, since Rust's `str` is the host's type for it: borrowed where the text is
in its form, and made where the form changed it. Profiles, parsers and every other type of the
library are plain data, `Clone`, `Eq`, `Hash`, `Send` and `Sync`, but for a scope of names, which
keeps what it was given. The enums that a later version may add to are `#[non_exhaustive]`, which
`compile_fail` doctests hold.

## What is read

**A text is judged by its characters.** The tables are the library's own, generated from the Unicode
Character Database files that the hub carries, by `examples/generate.rs`, and checked in as
`src/tables.rs`. The properties are those of Unicode 18.0, which is the version of the library: it
has no other host. `unicode-normalization` 0.1.26 or later is of the same version, which a test
holds, so no form and no property of a character are of two versions.

A `Unicode` takes UTS #39's tables of 15.0, 15.1, 16.0, 17.0 or 18.0: `confusables.txt`,
`IdentifierStatus.txt` and `ScriptExtensions.txt`, and the rules of that version (the default
ignorables are removed from a skeleton from 15.1, Hanb, Jpan and Kore are the augmented scripts of
Han, and Hntl of Han and Latin from 18.0, and Bopomofo is a recommended script to 16.0). Forcing a
version changes those tables and rules and nothing else.

**A joiner's context** is UTS #39 section 3.1.1.1's, in the older form of A1 that keeps the second
`$T*`, which the hub holds every port to until it decides otherwise. A match is of one script.

**A form** is UAX #15's. `NfkcCasefold` is `toNFKC_Casefold(NFD(text))`: the text in NFD, each
character mapped by `NFKC_CF`, then NFC.

**A skeleton** is UTS #39 section 4's: NFD, default ignorables removed from 15.1, `confusables.txt`,
NFD. Case is not folded.

**A restriction level** is that of the characters' augmented script sets. A set with Common or
Inherited is every script. Of the characters whose set has no Latin, the intersection decides
`HighlyRestrictive` (Jpan, Hanb or Kore) or `ModeratelyRestrictive` (a recommended script other than
Latin, Cyrillic and Greek). `restriction_level_in` gives `Unrestricted` where a character is
restricted and the profile does not add it.

## What it refuses

A refusal of text is `IdentifierError::Syntax { rule, index, value }` or
`IdentifierError::Constraint { constraint }`.

- `rule` is one of `Empty`, `NotNormalized`, `NotStartCharacter`, `JoinerOutOfContext`,
  `MedialAfterMedial`, `NotIdentifierCharacter` and `MedialAtEnd`, and `index` the byte where the
  character refused starts. An empty text is refused at 0.
- A byte that is part of no UTF-8 character is refused as `NotStartCharacter` at 0 and as
  `NotIdentifierCharacter` after that, at the byte: the first that no UTF-8 character holds.
- The text is judged whole before it is judged from the left: its length, a byte that is no UTF-8,
  its form, then each character.
- `value` is what the form made of the text, where that is another text, and the index is then into
  it. Otherwise it is `None`.

**What a refusal holds of the text.** `Display` and `Debug` of every error hold the rule, the index
and a number, and never a character, so a program can log one. A `Debug` of a `value` says only how
many bytes it has. The text itself is held in two places and nowhere else: `value`, which is a
field a program reads or leaves, and `Violation::code_point`, the character at the index, which
`Display` and `Debug` leave out.

A profile that admits nothing, or is ambiguous, is refused by `build()` with an
`IncoherentProfile`, whose `violations()` list everything wrong, in order: `EmptyStartSet`, each
`MedialAlsoStartOrContinue`, then each `InvisibleAddition` (a default ignorable, a control, or a
space other than U+0020, as an addition). Options that make no parser are refused with a
`ParserBuildError`: a `max_length` outside 1 to 2,048, or a `min_length` above `max_length`.

## The limits

| | Default | Upper bound |
|---|---|---|
| `max_length` | 256 bytes of UTF-8 | 2,048 bytes |
| `min_length` | 0 | `max_length` |

The length is judged first, from the length of the text alone, before a byte of it is read: a text
over `max_length` is refused as `Constraint::MaxLength` whatever else is wrong with it, and one
under `min_length` as `MinLength`. A length is of bytes: 128 two-byte characters are 256.

The limit bounds `parse`. The other questions take a text of any size and cost time in line with it:
no text takes more than time growing with its length, which `tests/cost.rs` holds by asking each
question of the text that should cost it most, at two sizes. The dearest are a long run of marks
(the form's buffer grows by doubling and the marks are sorted, in n log n), a character whose
decomposition is long (U+FDFA is eighteen characters in NFKC), and a skeleton of such characters.
The one place a read of text already in its form allocates is a run of more than four marks that the
quick check cannot settle: the dependency's buffer then grows by doubling, which
`a_long_run_of_marks_allocates_by_doubling` holds to tens of allocations for 100,000 marks.

## How much it costs

Measured with `examples/measure.rs` and `scripts/measure-size.sh`, in release mode, on an Apple
Silicon laptop, the best of five runs.

| Call | Text | Time |
|---|---|---|
| `is_xid_continue`, `general_category`, `bidi_class` | one code point | 1.6 ns |
| `script_extensions`, `is_identifier_allowed` | one code point | 2.2 to 2.4 ns |
| `parse` | 16 octets of ASCII, accepted or refused at the end | 54 ns |
| `parse` | 256 octets, the default limit | 0.77 µs |
| `parse` | 2,048 octets of accented letters, the upper bound | 9.3 µs |
| `parse` | 2,040 octets to be composed | 21 µs |
| `joiner_permitted` | one A1 joiner | 23 ns |
| `restriction_level` | 16 ASCII octets | 2 ns |

The dearest texts, of 65,536 characters unless said, and the call once:

| Question | Text | Time |
|---|---|---|
| `violation`, in NFC | a letter and a run of one mark | 1.2 ms |
| `Nfc.apply` | a letter and marks to be reordered | 0.65 ms |
| `NfkcCasefold.apply` | the same | 2.0 ms |
| `Nfkc.apply` | 16,384 U+FDFA, which grow to 18 characters each | 2.7 ms |
| `NfkcCasefold.apply` | the same | 3.3 ms |
| `violation` | a joiner after a run of 65,536 marks (A2, B) | 1.3 ms |
| `violation` | joiners between joining letters (A1) | 0.95 ms |
| `skeleton` | expanding characters | 5.1 ms |
| `restriction_level` | 4,000 different Han | 0.36 ms |
| `admits`, at every level, and `scripts` | the same | 2.2 ms |
| `first_collision` | 4,096 names, none colliding | 1.5 ms |

**What the tables add to a program**, stripped, release, over a program that asks nothing:

| Program | Adds |
|---|---|
| one property, `is_xid_continue` | 304 bytes |
| `general_category` and `bidi_class` | 16.8 KB |
| the dependency's NFC and NFKC alone | 116 KB |
| a parser of the default profile | 303 KB |
| every question, every version of UTS #39 | 456 KB |

The linker keeps only the tables that a program reaches, since each is its own `static`. The tables
are three-stage: a block index, a block of blocks and the blocks, each chosen by the generator for
the smallest total, with a property of two values a bit and the sparse `confusables.txt` kept as
keys by low byte, a bucket by high byte, and the five versions' answers in one entry. In the source,
the statics are about 270 KB.

**Memory.** A read, a refusal and a judgement of a text that is in its form allocate nothing, which
`tests/allocations.rs` counts, on refused texts too. A form that changes the text makes it, a
skeleton makes its string, and a `ConfusableScope` keeps its names.

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]`, needs `alloc`, and has one dependency,
`unicode-normalization` 0.1.26 or later, with the `tinyvec` it brings, which a test checks. It is
not published, and has no version.

## Building

```sh
./scripts/fetch-references.sh    # the hub's suite and data, and NormalizationTest.txt
./scripts/generate-tables.sh     # src/tables.rs, from the hub's ucd/
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The suite and the
data are read from the hub at the commit the script pins, and `NormalizationTest.txt` from
unicode.org, held to its digest.

## Issues and contributions

Every port of the project answers the same questions, and the same version number means the same
answers in each, but for the
[differences the hub lists](https://github.com/ltr8-io/ltr8-unicode-identifier/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-unicode-identifier/issues), whichever port it concerns.
Pull requests are not accepted here: the ports must answer alike, so a change is made by the project
across every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-unicode-identifier/blob/main/CONTRIBUTING.md)
gives the policy in full.

## Origin

`ltr8-unicode-identifier` is written for [TSON](https://tson.io) (Typed Schema Object Notation),
whose identifiers it reads. It knows nothing of TSON and is useful without it. This port was written
from the hub's documents and its conformance suite, and its answers were then held to the Unicode
data files and `NormalizationTest.txt`, and to the text of UTS #39 and of UAX #31's Table 5. UAX #15
was read through its conformance file and not in full.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](LICENSE). The data that the tables are made of is the Unicode
Consortium's, under the [Unicode License](https://www.unicode.org/license.txt); see
[NOTICE](NOTICE).
