//! The figures of a run of the hub's suite at its pin, as the reader counts them.
//!
//! No figure here holds an adapter that answers for the library itself, as an
//! entry that calls the value function in its own code and not the library's
//! read: that is the port's assessor's to read in `adapter.rs`.

use crate::reader::adapter::Counts;

/// What the adapter leaves out, by cause, first; then the cases judged, those each
/// declaration skips, and each question asked.
pub const COUNTS: Counts = Counts {
    run: 2423,
    left_out: &[(
        "held by no format: an option below 0, which no u64 holds, so that no program can give it",
        6,
    )],
    skipped: &[("lone_surrogates", 55)],
    asked: &[
        ("identifier: default", 619),
        ("identifier: held by an altered read", 10044),
        ("identifier: held by an altered write", 4904),
        ("identifier: held by no altered read", 84),
        ("identifier: held by no altered write", 56),
        (
            "identifier: held by no format: an option below 0, which no u64 holds, so that no program can give it",
            6,
        ),
        (
            "identifier: is_valid(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: is_valid(a range of a str)", 2364),
        (
            "identifier: is_valid(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: is_valid(a range of octets)", 2934),
        ("identifier: is_valid(octets)", 2934),
        ("identifier: is_valid(str)", 2364),
        ("identifier: is_writable(a range of a str)", 2364),
        ("identifier: is_writable(a str)", 2364),
        ("identifier: make", 2491),
        ("identifier: nothing to alter", 6656),
        ("identifier: nothing to alter of a write", 3968),
        ("identifier: options refused at the step profile", 91),
        ("identifier: read again", 68),
        ("identifier: read again, nothing read", 24),
        (
            "identifier: read(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: read(a range of a str)", 2364),
        (
            "identifier: read(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: read(a range of octets)", 2934),
        ("identifier: read(octets)", 2934),
        ("identifier: read(str)", 2364),
        (
            "identifier: read_str(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: read_str(a range of a str)", 2364),
        (
            "identifier: read_str(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: read_str(a range of octets)", 2934),
        ("identifier: read_str(octets)", 2934),
        ("identifier: read_str(str)", 2364),
        (
            "identifier: read_value(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: read_value(a range of a str)", 2364),
        (
            "identifier: read_value(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: read_value(a range of octets)", 2934),
        ("identifier: read_value(octets)", 2934),
        ("identifier: read_value(str)", 2364),
        ("identifier: rebuilt from its accessors", 2383),
        (
            "identifier: try_read(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: try_read(a range of a str)", 2364),
        (
            "identifier: try_read(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: try_read(a range of octets)", 2934),
        ("identifier: try_read(octets)", 2934),
        ("identifier: try_read(str)", 2364),
        (
            "identifier: try_read_str(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: try_read_str(a range of a str)", 2364),
        (
            "identifier: try_read_str(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: try_read_str(a range of octets)", 2934),
        ("identifier: try_read_str(octets)", 2934),
        ("identifier: try_read_str(str)", 2364),
        (
            "identifier: try_read_value(a range of a str in its own characters)",
            2357,
        ),
        ("identifier: try_read_value(a range of a str)", 2364),
        (
            "identifier: try_read_value(a range of octets in its own characters)",
            2927,
        ),
        ("identifier: try_read_value(a range of octets)", 2934),
        ("identifier: try_read_value(octets)", 2934),
        ("identifier: try_read_value(str)", 2364),
        (
            "identifier: write(a range of a str, String with room)",
            2364,
        ),
        ("identifier: write(a range of a str, String)", 2364),
        (
            "identifier: write(a range of a str, Vec<u8> with room)",
            2364,
        ),
        ("identifier: write(a range of a str, Vec<u8>)", 2364),
        ("identifier: write(a str, String with room)", 2364),
        ("identifier: write(a str, String)", 2364),
        ("identifier: write(a str, Vec<u8> with room)", 2364),
        ("identifier: write(a str, Vec<u8>)", 2364),
    ],
};
