# Changelog

What each version of `ltr8-unicode-identifier` changed. Its `MAJOR.MINOR` is the project's, the same
in every port; its patch is this port's own.

## 1.2.0 - YYYY-MM-DD

- **Breaking: `IdentifierParser` and `IdentifierParserBuilder` are removed**, and
  `IdentifierFormat` and `IdentifierFormatBuilder` take their place (ltr8-io/ltr8-io-standards#99).
  `IdentifierParser::builder(profile).max_length(n).build()` is
  `IdentifierFormat::builder().profile(profile).max_length(n).build()`, and `parser.parse(text)` is
  `format.read(text)`. A format reads every text a parser of the same options read, to the same
  identifier, and refuses every other with the same rule at the same index.
- **Breaking: `IdentifierParserError::Constraint { constraint, bound: Option<usize> }` is
  `IdentifierParserError::Length { constraint, count, bound }`**, with `count` the value's length
  and `bound` the figure it was held to, both in code points and `u64`. Its `Display` gives both,
  `"4 code points, longer than max_length, 3"`, and holds no character of the text.
- **`IdentifierParserError` is `Copy`**, as every field of it is.
- **Breaking: `IdentifierParserError::Limit`'s `bound` is a `u64`**, in place of an `i64`.
- **Breaking: `min_length` and `max_length` take a `u64`**, in place of a `usize`, and the
  format's accessors answer one.
- **Added: `IdentifierFormat`.** `IdentifierFormat::default()` is the format of no option set,
  UAX #31's default identifier in NFC of 0 to 256 code points, and `IdentifierFormat::builder()`
  sets `profile`, `min_length` and `max_length`, with the accessors `profile()`, `min_length()` and
  `max_length()` answering what is in force. `read` answers the identifier, a `Cow<str>`;
  `read_str` the text as given, borrowed; and `read_value` what a closure makes of the two.
  `try_read`, `try_read_str` and `try_read_value` answer `None` in place of an error and make none,
  and `is_valid` answers a boolean.
- **Added: a write.** `write(sink, text)` appends a text that `read_str` reads, as given, to a
  `String` or a `Vec<u8>`, and refuses one it would refuse with the same error and appends nothing;
  `is_writable` answers whether it would. `Sink` is sealed: those two types are the sinks. An
  identifier whose run of marks its form lengthened past 30 is refused `MARKS_IN_A_ROW` when
  written, as a read of it is. It is `write`, with no suffix, since it is the format's one write.
- `Normalization::NfkcCasefold.is_normalized` answers a text in NFKC that the fold maps nowhere
  by NFKC's quick check, and does not fold it: it answers the same, and a text such as `q` and
  five U+0316 no longer takes the heap to be checked.
- The suite is the hub's at `ec686f6`, of version 3 of the case format, read by the shared reader of
  the Rust ports, `tests/reader/`, through this port's adapter.

## 1.1.0 - 2026-12-17

The first release. It answers UAX #31's identifier characters and profiles, UAX #15's
normalization forms and UTS #39's skeletons, confusable names and restriction levels, and reads an
identifier with a parser that refuses a text with a reason and an index. `General_Category` and
`Bidi_Class` are public. Every table is generated from the hub's `ucd/`, by a program in the
repository. The library is `#![no_std]` with `alloc`, uses no `unsafe`, and has two dependencies:
`ltr8-unicode-units` 1.0, of the ltr8 family, which counts a length, and `unicode-normalization`.

The parser:

- **Lengths.** It takes `min_length` and `max_length`, in code points, 256 by default and 2,048 at
  most. They count the value, which is the text after the profile's form: `e` and U+0301 are one
  code point in NFC. A character is one however many octets it has, and so is each maximal subpart
  of octets that are no UTF-8 (Unicode section 3.9).
- **Two limits that no option moves.** `IdentifierParserError::Limit { limit, bound, index }` is
  for a text over 8,192 code points, counted before the form (`Limit::InputLength`,
  `INPUT_LENGTH`, `index` the byte where the 8,193rd code point starts), and for a text with more
  than 30 marks in a row, counted as it is written and under every form, `None` and `AsciiCasefold`
  included (`Limit::MarksInARow`, `MARKS_IN_A_ROW`, `bound` 30, `index` the byte where the run's
  first mark starts). A mark is a code point of `General_Category` `Mn`, `Mc` or `Me`, or U+FF9E or
  U+FF9F; a default ignorable that is no mark neither counts nor ends a run. `Limit::name` gives
  the reason's name.
- **Order.** It judges the input ceiling, then a byte that is no UTF-8, then the marks in a row,
  then the form, then `min_length` and `max_length` on the value, then the profile.
- **The refusal.** `IdentifierParserError` is the base of a parse's three kinds, `Syntax`,
  `Constraint` and `Limit`. It is `#[non_exhaustive]`, so a `match` on it keeps an arm for a kind
  a later version adds. `Constraint` carries `bound: Option<usize>`, the figure the length was held
  to.
- **It holds nothing of the text.** `Syntax` is `{ rule, index }`, and a message gives the rule,
  the index and the option, and names no character. The index is the byte of the text as given
  where the refused character starts. Where the form changed the text, it is where the character
  written starts whose form holds the character refused: a run that the form composes or reorders
  as one is refused at its start, and a character that the form deletes is passed over to the
  next. A caller that wants the value and the index into it asks `Normalization::apply` and
  `IdentifierProfile::violation`. The index is found by bisecting the text's code point
  boundaries, which puts O(log n) prefixes in the form.

The conformance suite is read at the hub's commit that states every case's index into the input
alone, and holds the family `choice-marks-in-a-row`. The work is the hub's issues
[#30](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/30),
[#34](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/34),
[#43](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/43),
[#55](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/55),
[#58](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/58) and
[#62](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/62).
