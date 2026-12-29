# ltr8-unicode-identifier-rust

`ltr8-unicode-identifier` is a Rust library for Unicode identifiers and their security. It answers
the identifier characters of [UAX #31](https://www.unicode.org/reports/tr31/), the normalization
forms of [UAX #15](https://www.unicode.org/reports/tr15/), and the profiles, skeletons and
restriction levels of [UTS #39](https://www.unicode.org/reports/tr39/), and it reads an identifier
with a format that refuses a text with a reason and a place, and writes one. It needs no standard
library, uses no `unsafe`, and has two dependencies: `ltr8-unicode-units`, of the ltr8 family, which
counts a format's lengths in code points, and `unicode-normalization`, for the forms.

It is the Rust port of the ltr8-unicode-identifier project, one library in several languages, whose
hub is [ltr8-io/ltr8-unicode-identifier](https://github.com/ltr8-io/ltr8-unicode-identifier). The
documentation of the ltr8 libraries is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-unicode-identifier
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-unicode-identifier = "1.1"
```

## Use

```rust
use ltr8_unicode_identifier::{
    Base, Constraint, IdentifierFormat, IdentifierParserError, IdentifierProfile, Normalization,
    RestrictionLevel, Rule, Script, Unicode, general_category, is_xid_start,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A profile says what an identifier is. This one is the default, XID and NFC, with `-` between
    // two parts, as in `user-name`.
    let profile = IdentifierProfile::builder().medial("-").build()?;
    let format = IdentifierFormat::builder().profile(profile.clone()).max_length(64).build()?;

    // A text in its form is read as it is, borrowed. One that is not is made into the form.
    assert_eq!(format.read("user-name")?, "user-name");
    assert_eq!(format.read("cafe\u{301}")?, "caf\u{e9}");
    // Octets are read as UTF-8, and a byte that is no UTF-8 is refused at its place.
    assert_eq!(format.read(b"abc")?, "abc");
    // The text as given, where it reads; and a read that answers nothing where it refuses.
    assert_eq!(format.read_str("cafe\u{301}")?, "cafe\u{301}");
    assert_eq!(format.try_read("user-"), None);

    // A write appends a text that the format reads, as given, to a `String` or a `Vec<u8>`.
    let mut out = String::from("name: ");
    format.write(&mut out, "user-name")?;
    assert_eq!(out, "name: user-name");

    // A refusal has a rule and the index of a byte, and its message holds no character.
    let refused = format.read("user-").unwrap_err();
    assert!(matches!(
        refused,
        IdentifierParserError::Syntax { rule: Rule::MedialAtEnd, index: 4, .. }
    ));
    assert_eq!(
        refused.to_string(),
        "no identifier: a medial character at the end (MEDIAL_AT_END), at byte 4"
    );
    assert!(matches!(
        format.read(&"a".repeat(65)),
        Err(IdentifierParserError::Length { constraint: Constraint::MaxLength, count: 65, bound: 64, .. })
    ));
    // A write refuses what a read refuses, with the same error, and appends nothing.
    assert_eq!(format.write(&mut out, "user-"), Err(refused));
    assert_eq!(out, "name: user-name");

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
| `IdentifierFormat`, `IdentifierFormat::default()`, `IdentifierFormat::builder()`, `IdentifierFormatBuilder` | A format of a `profile`, a `min_length` and a `max_length`, which count the value in code points, with the accessors of the three |
| `format.read(text)`, `try_read`, `read_str`, `try_read_str`, `read_value(text, f)`, `try_read_value`, `is_valid` | The identifier a text is, as a `Cow<str>`; the text as given, borrowed; what `f` makes of the text and the identifier; whether the text reads |
| `format.write(sink, text)`, `is_writable`, `Sink` | A text that the format reads, appended as given to a `String` or a `Vec<u8>`; whether one would be |
| `IdentifierParserError`, `Violation`, `Rule`, `Constraint`, `Limit`, `IncoherentProfile`, `ParserBuildError` | Why a text is refused, in a read or a write, with `Rule`, `Constraint` and `Limit` named as the hub names them, `name()`; why a profile is incoherent; why options make no format |
| `Normalization` | `None`, `Nfc`, `Nfd`, `Nfkc`, `Nfkd`, `NfkcCasefold`, `AsciiCasefold`, with `apply(text)`, which borrows a text that is in the form, and `is_normalized(text)` |
| `is_xid_start`, `is_xid_continue`, `is_id_start`, `is_id_continue`, `is_default_ignorable`, `is_whitespace`, `is_pattern_whitespace`, `is_virama`, `joining_type`, `general_category`, `bidi_class`, `Script::of`, `ZWNJ`, `ZWJ` | The properties, of the version of Unicode of the tables; `GeneralCategory`, `BidiClass`, `JoiningType` and `Script` are the types they answer |
| `joiner_permitted(text, index)` | Whether the U+200C or U+200D at a byte index stands in a context that UTS #39 section 3.1.1.1 permits |
| `Unicode::latest()`, `Unicode::of(version)`, `UnicodeVersion` | The tables of UTS #39 of one version of Unicode: 15.0, 15.1, 16.0, 17.0 or 18.0 |
| `unicode.is_identifier_allowed`, `script_extensions`, `scripts`, `skeleton`, `confusable`, `confusable_scope`, `first_collision`, `restricted_character`, `restriction_level`, `restriction_level_in`, `admits`, `admits_also`, `admits_in` | The security mechanisms; `RestrictionLevel`, `ConfusableScope` and `Collision` are what they take and answer |

A text is anything that gives its bytes, `T: AsRef<[u8]> + ?Sized`, to a read: a `str`, a `String`,
or octets that may be no UTF-8. A write and the other questions take a `&str`. A range of a larger
text is a slice of it, and an index counts bytes from the slice's start and stands before a
character. `try_read`, `try_read_str`, `try_read_value`, `is_valid` and `is_writable` make no
error, count no length and find no index. A caller that wants an error of its own makes it from the
library's, with `map_err` at the call, where it holds the text.

A write is of a text, since an identifier is one: `write` appends the text as given where `read_str`
reads it, and refuses it otherwise with the error a read gives, every index into it, and appends
nothing. A value the format read is in the profile's form, and is written and read back to itself,
with one exception: an identifier whose run of marks its form lengthened past 30 is refused
`MARKS_IN_A_ROW` when written, as a read of it is, since the limit is of the text as written (the
hub's `docs/answers.md`, Marks in a row). U+FB2C and 15 of U+0344 read under NFC, to an identifier
of 32 marks in a row, which is not written; so do 66 of the accepted cases of the hub's suite at
`2468269`, the commit the suite's reader is pinned to, which the reader counts. A `Sink` is a
`String` or a `Vec<u8>`, and no other type: a write appends text, which it cannot take back from a
writer that may fail. The write is `write` and its check `is_writable`, with no suffix: the format
has one write, of its own type, and a suffix names a second write beside it.

The value is a `Cow<str>`, since Rust's `str` is the host's type for it: borrowed where the text is
in its form, and made where the form changed it. A format holds its profile, whose sets are on the
heap, so it is `Clone` and not `Copy`, and is made at run time: there is no `STANDARD` const, and
`IdentifierFormat::default()` is the format of no option set. Profiles, formats and every other
type of the library are plain data, `Clone`, `Send`, `Sync`, `Eq` and `Hash`, but for the two
builders, which are `Eq` and not `Hash`, and a scope of names, which keeps what it was given and is
neither. Every public enum is `#[non_exhaustive]`, and so are the variants of the errors and the
structs `Violation`, `Collision`, `IncoherentProfile`, `ParseVersionError` and `ParseScriptError`,
which doctests that must not compile hold: a `match` or a struct literal outside the crate does not
compile. A minor version may add a rule or a constraint; a caller that matches every one keeps a
default arm.

## From 1.1

The parser is a format, and a write is added. Each name that 1.1.0 had and this version does not:

| 1.1.0 | Now |
|---|---|
| `IdentifierParser::builder(profile).max_length(64).build()?` | `IdentifierFormat::builder().profile(profile).max_length(64).build()?` |
| `IdentifierParser::builder(IdentifierProfile::default()).build()?` | `IdentifierFormat::default()`, or `IdentifierFormat::builder().build()?` |
| `IdentifierParser`, `IdentifierParserBuilder` | `IdentifierFormat`, `IdentifierFormatBuilder` |
| `parser.parse(text)` | `format.read(text)`, a `Cow<str>` as before |
| `parser.parse(text).ok()` | `format.try_read(text)` |
| `parser.parse(text).is_ok()` | `format.is_valid(text)` |
| `parser.profile()`, `min_length()`, `max_length()` | `format.profile()`, `min_length()`, `max_length()`, the lengths a `u64` |
| `min_length(n)`, `max_length(n)` of a `usize` | the same, of a `u64` |
| `IdentifierParserError::Constraint { constraint, bound: Some(n) }` | `IdentifierParserError::Length { constraint, count, bound: n }` |
| `IdentifierParserError::Limit { bound, .. }`, `bound` an `i64` | the same, `bound` a `u64` |

`IdentifierParserError` and `ParserBuildError` keep their names.

## What is read

**A text is judged by its characters.** The tables are the library's own, generated from the Unicode
Character Database files that the hub carries, by `examples/generate.rs`, and checked in as
`src/tables.rs`. The properties are those of Unicode 18.0, which is the version of the library: it
has no other host. `unicode-normalization` 0.1.26 is of the same version, which a test holds of
`Cargo.lock`. A later 0.1.x may be of a later Unicode, and a program that takes one has the
dependency's forms of that version beside this library's properties of 18.0.

A `Unicode` takes UTS #39's tables of 15.0, 15.1, 16.0, 17.0 or 18.0: `confusables.txt`,
`IdentifierStatus.txt` and `ScriptExtensions.txt`, and the rules of that version (the default
ignorables are removed from a skeleton from 15.1; the augmented script sets of section 5.1 add
Hanb, Jpan and Kore to Han, Jpan to Hiragana and Katakana, Kore to Hangul and Hanb to Bopomofo,
and Hntl to Han and Latin from 18.0; and Bopomofo is a recommended script to 16.0). Forcing a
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

A refusal of text is `IdentifierParserError::Syntax { rule, index }`,
`IdentifierParserError::Length { constraint, count, bound }` or
`IdentifierParserError::Limit { limit, bound, index }`, the base of the three kinds, none a kind of
another, from a read and from a write alike. A `Syntax` error says that the text is no identifier of
the profile. A `Length` error says that the format declines the value's length: `count` is the
value's length and `bound` the figure it was held to, `min_length` or `max_length`, both in code
points and `u64`. A `Limit` error says that the text is
more than the library reads, which no option moves: its receiver stores the value another way or
reads it with another reader. There are two. `limit` is `Limit::InputLength`, named `INPUT_LENGTH`,
`bound` is 8,192, and `index` is the byte where the 8,193rd code point starts. Or `limit` is
`Limit::MarksInARow`, named `MARKS_IN_A_ROW`, `bound` is 30, and `index` is the byte where the first
mark of the run starts. None holds anything of the text.
A later version may add a kind, so a `match` on it keeps an arm for the rest.

- `rule` is one of `Empty`, `NotNormalized`, `NotStartCharacter`, `JoinerOutOfContext`,
  `MedialAfterMedial`, `NotIdentifierCharacter` and `MedialAtEnd`, and `index` the byte of the text
  as given where the character refused starts. An empty text is refused at 0.
- A byte that is part of no UTF-8 character is refused as `NotStartCharacter` at 0 and as
  `NotIdentifierCharacter` after that, at the byte: the first that no UTF-8 character holds.
- The text is judged whole before it is judged from the left: its length against the input
  ceiling, a byte that is no UTF-8, its marks in a row, its form, the value's length, then each
  character.
- The index is always into the text the caller gave, whether or not the form changed it. Where the
  form changed the text, it is the start of the character written whose form holds the character
  refused: a run that the form composes or reorders as one, as `a`, `=` and U+0338 are `a` and
  U+2260 in NFC, is refused at its start, and a character that the form deletes is passed over to
  the next. A caller that wants the value and the index into it asks for them:
  `format.profile().normalization().apply(text)` and `format.profile().violation(&value)`.

**What a refusal holds of the text.** A `Syntax` error holds a rule and an index, and nothing else.
`Display` and `Debug` of every error hold the rule, the index and a number, and never a character,
so a program can log one. The text itself is held in one place and nowhere else:
`Violation::code_point`, the character at the index, which `Display` and `Debug` leave out.

**What finding the index costs.** The index of a refusal after a form is found by bisecting the
text's code point boundaries by the length of each prefix's form, so that a text of n code points
puts O(log n) prefixes in the form and not n. A text of 8,192 code points, refused under
`NFKC_CASEFOLD` with `max_length` 2,048, puts about a dozen prefixes in the form, and
`tests/allocations.rs` holds the allocations of that refusal to fewer than 100 where a prefix for
each code point would take over 8,000. A text that is refused in its form already, and a text that
no form changes, need none.

A profile that admits nothing, or is ambiguous, is refused by `build()` with an
`IncoherentProfile`, whose `violations()` list everything wrong, in order: `EmptyStartSet`, each
`MedialAlsoStartOrContinue`, then each `InvisibleAddition` (a default ignorable, a control, or a
space other than U+0020, as an addition). Options that make no format are refused with a
`ParserBuildError`: a `max_length` outside 1 to 2,048, or a `min_length` above `max_length`.

## The limits

| | Default | Upper bound |
|---|---|---|
| `max_length` | 256 code points | 2,048 code points |
| `min_length` | 0 | `max_length` |

Two lengths are judged, both in code points, so that every port refuses the same texts: a character
is one however many octets it has, so 256 characters of four octets are 256, and each maximal
subpart of octets that are no UTF-8, such as `E2 82`, is one (Unicode section 3.9).

- **The value's**, against `min_length` and `max_length`. The value is what the profile's form makes
  of the text, so `e` and U+0301 are one code point in NFC, U+FDFA is 18 in NFKC, and a soft hyphen
  is none in `NFKC_CASEFOLD`. A value over `max_length` is refused as `Constraint::MaxLength`
  whatever else is wrong with it, and one under `min_length` as `MinLength`. A refusal names the
  option, and carries the value's length and the figure. A text that its form empties is refused for
  `min_length` where that is above 0, and as `Empty` otherwise.
- **The text's**, as it is given, against the input ceiling of 8,192 code points, which no option
  sets or moves and which is no multiple of `max_length`. A text over it is refused as
  `Limit::InputLength`, before anything else is asked of it, and before its form is made: 8,191 soft
  hyphens and a letter are read under `NFKC_CASEFOLD`, and 8,192 and a letter are not. The count
  reads no octet of a text that its size settles: a text of 8,192 octets or fewer is under the
  ceiling, and one of more than 32,768 is over it.

Besides the lengths, the text's marks are limited: more than 30 in a row, counted in the text as it
is written, is refused as `Limit::MarksInARow`, at the byte where the run's first mark starts, under
every form, `None` and `AsciiCasefold` too. A mark is a code point whose `General_Category` is `Mn`,
`Mc` or `Me`, by the version of Unicode of the tables, and so are U+FF9E and U+FF9F, which NFKC
makes the marks U+3099 and U+309A. A default ignorable that is no mark neither counts nor ends a
run, since `NFKC_CASEFOLD` removes it and would join the runs on either side of it. Anything else
ends a run. The figure is that of UAX #15's Stream-Safe Text Format, and the count departs from it:
the text is counted as written and not in its NFKD, so U+0344 is one mark, and a mark is counted by
its category and not its combining class. The limit holds what the form puts in order to at most 63
non-starters in a row (62 under `NFKC_CASEFOLD`).

The order is the input ceiling, then a byte that is no UTF-8, then the marks in a row, then the
form, then `min_length` and `max_length` on the value, then the profile.

The ceiling bounds a read and a write. The other questions take a text of any size and cost time in
line with it: no text takes more than time growing with its length, which `tests/cost.rs` holds by
asking each question of the text that should cost it most, at two sizes. The dearest are a long run
of marks (the form's buffer grows by doubling and the marks are sorted, in n log n), a character
whose decomposition is long (U+FDFA is eighteen characters in NFKC), and a skeleton of such
characters. The one place a read or a check of text already in its form allocates is a run of more
than four marks that the quick check cannot settle: the dependency's buffer then grows by doubling,
which `allocations_are_counted` holds to tens of allocations for 100,000 marks (Allocations, below).

## How much it costs

Measured with `examples/measure.rs` and `scripts/measure-size.sh`, in release mode, on an Apple
Silicon laptop, the best of five runs.

| Call | Text | Time |
|---|---|---|
| `is_xid_continue`, `general_category`, `bidi_class` | one code point | 1.6 ns |
| `script_extensions`, `is_identifier_allowed` | one code point | 2.2 to 2.4 ns |
| `read` | 16 octets of ASCII, accepted or refused at the end | 56 ns |
| `read` | 256 code points of ASCII, the default limit | 0.72 µs |
| `read` | 2,048 accented letters (4,096 octets), the upper bound | 22 µs |
| `read` | 2,048 code points (3,072 octets) to be composed | 33 µs |
| `read`, NFKC | U+FDFA to the default limit (256 code points, 768 octets), refused at byte 6 | 46 µs |
| `read`, NFKC | U+FDFA to the upper bound (2,048 code points, 6,144 octets), refused at byte 6 | 360 µs |
| `read`, NFKC_CASEFOLD | the same, 256 and 2,048 code points | 55 µs, 440 µs |
| `joiner_permitted` | one A1 joiner | 23 ns |
| `restriction_level` | 16 ASCII octets | 2 ns |

The scan for marks in a row skips a text of ASCII and costs a text beyond it about 1.5 ns a code
point. Before it, `main` measured 53 ns, 0.73 µs, 19 µs and 31 µs on the same machine, for the first
four rows. A text that a form changes is made into its form whole before it is judged, so a refusal
at byte 6 costs what a read of the whole text does. The form is run once, into a string that grows,
and the string is shrunk to its size before it is kept.

**At the input ceiling.** A format puts a text of at most 8,192 code points in its form, so a read
of that many is the dearest, and the sort of marks is the cost to measure first. No run of more than
30 marks reaches the form, so the slowest marks are the longest runs that do: U+1F82 and then 30 of
U+0344, again and again, each group being 63 non-starters in a row in its form. A read takes about
0.24 to 0.25 ms under NFC and NFKC, 0.18 ms under NFD and NFKD, and 0.36 ms under `NFKC_CASEFOLD`,
and 0.03 ms with no form or `AsciiCasefold`. A letter and 30 marks of two classes that alternate,
again and again, take 0.13 ms under NFC and NFKC, 0.10 to 0.11 ms under NFD and NFKD, and 0.18 ms
under `NFKC_CASEFOLD`. The slowest text found is 8,192 U+FDFA, which is 18 characters each in NFKC:
1.4 ms under NFKC, 0.9 ms under NFKD and 1.7 ms under `NFKC_CASEFOLD`, 0.09 to 0.13 ms under NFC and
NFD, and 0.05 ms or less with no form or `AsciiCasefold`. Letters of ASCII take 5 µs under the four
forms, 0.14 ms under `NFKC_CASEFOLD`, which maps each, and 0.3 µs with no form: the scan for marks
is skipped for a text of ASCII. Each figure is the best of 200 reads, with `max_length` at 2,048, so
that the value is made and then refused for its length. A text of one letter and 8,191 marks is
refused for its run in 16 to 19 µs under every form, since the run is found at the 31st mark and the
rest of the time is the count of the text's code points and its check as UTF-8. A text over the
ceiling is refused before its form is asked for, in about 13 µs for 8,193 letters of ASCII and 7 µs
for a text of 32,769 octets or more, however long it is: the time finds the index of the 8,193rd
code point and no more.

**Time and memory where no limit reaches.** Only a format has a limit on a length.
`Normalization::apply`, `profile.violation`, `skeleton`, `scripts` and the other questions take a
text of any size, and cost time and memory in line with it: time that grows with the length (the
marks of a run are sorted, in n log n), and memory that is a multiple of the text's bytes, which the
table gives. A program that takes a text from a source it does not trust bounds it before it asks.
The peak is of one call, above what was live before, as a multiple of the text's bytes:

| Question | Text | 65,536 characters | 1,048,576 characters |
|---|---|---|---|
| `violation`, NFC | a letter and a run of one mark | 1.2 ms, 8.0x | 19 ms, 7.8x |
| `Nfc.apply` | a letter and marks to reorder | 0.7 ms, 8.0x | 12 ms, 8.0x |
| `NfkcCasefold.apply` | the same | 2.1 ms, 12x | 37 ms, 12x |
| `skeleton` | the same | 1.2 ms, 12x | 21 ms, 11.8x |
| `Nfkc.apply` | U+FDFA, 18 characters each in NFKC, a quarter as many | 2.7 ms, 21x | 44 ms, 21x |
| `skeleton` | expanding characters | 5.2 ms, 5.3x | 83 ms, 5.3x |

The 8 bytes of each pending mark are in the dependency's buffer. The string a form fills grows by
doubling and is shrunk once it is whole, so the peak may hold the string at up to twice its size
beside the shrunk copy. Under NFKC, U+FDFA is three bytes that become 18 characters of
two to three bytes each, which is why its peak is the highest, 21 times the text. The text of
1,048,576 characters is 2 MB in the first four rows, 0.8 MB in the fifth and 3.1 MB in the
sixth.

More dearest texts, of 65,536 characters unless said, the call once:

| Question | Text | Time |
|---|---|---|
| `violation` | a joiner after a run of 65,536 marks (A2, B) | 1.3 ms |
| `violation` | joiners between joining letters (A1) | 0.95 ms |
| `NfkcCasefold.apply` | 16,384 U+FDFA | 3.5 ms |
| `restriction_level` | 4,000 different Han | 0.37 ms |
| `admits`, at every level, and `scripts` | the same | 2.2 ms |
| `first_collision` | 4,096 names, none colliding | 1.6 ms |

**What the tables add to a program**, release, stripped. The sizes are the sums of the sections of
the executable, by `size -m` on macOS (`size -A` on Linux), over a program that asks nothing: the
size of the file grows by the pages of its segments, 16 KiB in a Mach-O, which is not the tables'.

| Program | Adds |
|---|---|
| one property, `is_xid_continue` | 5.0 KB |
| `general_category` and `bidi_class` | 31.5 KB |
| the dependency's NFC and NFKC alone | 127 KB |
| a format of the default profile | 308 KB |
| every question, every version of UTS #39 | 462 KB |

The linker keeps only the tables that a program reaches, since each is its own `static`. The tables
are three-stage: a block index, a block of blocks and the blocks, each chosen by the generator for
the smallest total, with a property of two values a bit and the sparse `confusables.txt` kept as
keys by low byte, a bucket by high byte, and the five versions' answers in one entry. In the source,
the statics are about 270 KB.

**Allocations.** A read, a refusal and a judgement of a text that is in its form allocate nothing,
which `tests/allocations.rs` counts, on refused texts too, but for the one exception below. A text
that is kept holds no more than its size: a value, a skeleton, and the name and skeleton in a
`ConfusableScope`. A text of known size, a copy or a name, is one allocation of it. A text a form
or a skeleton makes is collected and then shrunk, so it takes the allocations of its growth and
keeps none of the spare. Where a format's form changes the text, each read and each check makes the
value, since the lengths and the profile judge it, and makes nothing else: a quiet read, `is_valid`
and `is_writable` build no error, count nothing and map no index.

The exception is a text that the form's quick check leaves open. What is promised is this: a
check takes no heap where the form's quick check settles the text. Under `Nfc` and `Nfkc` that is
where the quick check of `unicode-normalization` answers Yes or No of the whole text; under
`NfkcCasefold`, where NFKC's quick check answers Yes and no character folds; under `Nfd`, `Nfkd`,
`None` and `AsciiCasefold`, always. So any text of ASCII takes none, and nor does any text whose
characters the quick check all settles. The calls are `Normalization::is_normalized`, and a
format's `is_valid`, `is_writable`, `try_read`, `try_read_str` and `try_read_value` of a text in
its form. `a_check_takes_no_heap_where_the_quick_check_settles_the_text` holds it over 200,000
generated texts under every form.

Any other text may take the heap, since the check then compares the text with the dependency's
form of it, which keeps four characters on the stack. When it does is the dependency's, and is not
promised. These texts are in NFC and NFKC, and `is_normalized` of each allocates under both, as a
format's checks and quiet reads of it do:

| Text | Allocations |
|---|---:|
| U+1F82 U+1F82 U+1161 | 1 |
| `q` U+0301 U+1F82 | 1 |
| U+00E9, three U+0301, `a` | 1 |
| `q`, two U+0301, U+AC01 | 1 |
| `q`, four U+0301, `a` | 1 |
| `q`, five U+0316, `_`, `q` U+0301 | 2 |
| `q` and five U+0301 | 2 |
| `q` and thirty U+0301 | 6 |

Under `NfkcCasefold`, `A`, four U+0316 and `a` allocate twice to be checked, since `A` folds.
`a_check_may_take_the_heap_where_the_quick_check_leaves_the_text_open` holds that each allocates.

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]` and needs `alloc`, as does
`ltr8-unicode-units`, one of its two dependencies. The other is `unicode-normalization` 0.1.26 or
later, with the `tinyvec` it brings. A test checks both.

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

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub
lists](https://github.com/ltr8-io/ltr8-unicode-identifier/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-unicode-identifier/issues), whichever port it concerns.
Pull requests are not accepted here: the ports must answer alike, so a change is made by the project
across every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's
[CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-unicode-identifier/blob/main/CONTRIBUTING.md)
gives the policy in full.

## Origin

`ltr8-unicode-identifier` is written for [TSON](https://tson.io) (Typed Schema Object Notation),
whose identifiers it reads. It knows nothing of TSON and is useful without it. This port was written
from the hub's documents and its conformance suite, and its answers were then held to the Unicode
data files and `NormalizationTest.txt`, and to the text of UTS #39 and of UAX #31's Table 5. UAX #15
was read through its conformance file and not in full.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see
[LICENSE](https://github.com/ltr8-io/ltr8-unicode-identifier-rust/blob/main/LICENSE).
The data that the tables are made of is the Unicode Consortium's, under the
[Unicode License](https://www.unicode.org/license.txt); see
[NOTICE](https://github.com/ltr8-io/ltr8-unicode-identifier-rust/blob/main/NOTICE).
