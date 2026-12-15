# Changelog

What each version of `ltr8-unicode-identifier` changed. The versions are the project's, the same in
every port.

## Unreleased

The first implementation, which the hub's issue
[ltr8-io/ltr8-unicode-identifier#43](https://github.com/ltr8-io/ltr8-unicode-identifier/issues/43)
asks for. It answers UAX #31's identifier characters and profiles, UAX #15's normalization forms and
UTS #39's skeletons, confusable names and restriction levels, and reads an identifier with a parser
that refuses a text with a reason and an index. `General_Category` and `Bidi_Class` are public.
Every table is generated from the hub's `ucd/`, by a program in the repository. A parser takes
`min_length` and `max_length`, 256 bytes by default and 2,048 at most. The library is `#![no_std]`
with `alloc`, uses no `unsafe`, and has one dependency, `unicode-normalization`.
