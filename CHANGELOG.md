# Changelog

What each version of `ltr8-unicode-identifier` changed. Its `MAJOR.MINOR` is the project's, the same
in every port; its patch is this port's own.

## Unreleased

Refs ltr8-io/ltr8-unicode-identifier#58: a refusal holds a rule and an index into the caller's own
text, and no value. `IdentifierParserError::Syntax` loses its `value: Option<String>`, and its
`Debug` shows `rule` and `index` alone. Where the form changed the text, the index is no longer
into the value: it is the byte of the text as given where the character written starts whose form
holds the character refused. A run that the form composes or reorders as one is refused at its
start, and a character that the form deletes is passed over to the next. A caller that wants the
value and the index into it asks for them, with `Normalization::apply` and
`IdentifierProfile::violation`. The index is found by bisecting the text's code point boundaries,
which puts O(log n) prefixes in the form. The suite is pinned to the hub's commit that states every
case's index into the input alone. Breaking, before any release.

Refs ltr8-io/ltr8-unicode-identifier#34: a text with more than 30 marks in a row, counted in the
text as it is written, is refused as a limit, which no option moves and no form:
`Limit::MarksInARow` (`MARKS_IN_A_ROW`), with `bound` 30 and `index` the byte where the run's first
mark starts, under every form, `None` and `AsciiCasefold` included. A mark is a code point of
`General_Category` `Mn`, `Mc` or `Me`, or U+FF9E or U+FF9F; a default ignorable that is no mark
neither counts nor ends a run. A parser judges the input ceiling, then a byte that is no UTF-8, then
the marks in a row, then the form, then `min_length` and `max_length` on the value, then the
profile. The suite is pinned to the hub's commit that holds the family `choice-marks-in-a-row`.

Refs ltr8-io/ltr8-unicode-identifier#30, #62: `min_length` and `max_length` count the value after
its normalization form, and not the text. A text over 8,192 code points, counted before the form, is
refused as a limit, which no option moves: `IdentifierParserError::Limit { limit, bound, index }`,
with `limit` the new `Limit::InputLength` (`INPUT_LENGTH`), `bound` 8,192 and `index` the byte
where the 8,193rd code point starts. A parser judges the input ceiling, then a byte that is no
UTF-8, then the marks in a row (above), then the form, then `min_length` and `max_length` on the
value, then the profile. A text whose form is shorter than its length is read under a `max_length`
that the text passes, as `e` and U+0301 are one code point in NFC. The enum stays
`#[non_exhaustive]`, and a `match` on it keeps an arm for the new kind.

Refs ltr8-io/ltr8-unicode-identifier#62: the enum of a refusal is `IdentifierParserError`, the base
of a parse's two kinds, `Syntax` and `Constraint`, and was `IdentifierError`. It stays
`#[non_exhaustive]`. `Constraint` carries `bound: Option<usize>`, the figure the length was held to.

The first implementation, which the hub's issue
[ltr8-io/ltr8-unicode-identifier#43](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/43)
asks for. It answers UAX #31's identifier characters and profiles, UAX #15's normalization forms and
UTS #39's skeletons, confusable names and restriction levels, and reads an identifier with a parser
that refuses a text with a reason and an index. `General_Category` and `Bidi_Class` are public.
Every table is generated from the hub's `ucd/`, by a program in the repository. A parser takes
`min_length` and `max_length`, in code points, 256 by default and 2,048 at most: a character is one
however many octets it has, and so is each maximal subpart of octets that are no UTF-8 (Unicode
section 3.9). The library is `#![no_std]` with `alloc`, uses no `unsafe`, and has two dependencies,
`ltr8-unicode-units` 1.0, of the ltr8 family, which counts a length, and `unicode-normalization`.
A refusal holds nothing of the text but a violation's `code_point` and a refusal's `value`, which
the hub's cases state: a message gives the rule, the index and the option, and names no character
([ltr8-io/ltr8-unicode-identifier#55](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/55),
[#58](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/58)).
