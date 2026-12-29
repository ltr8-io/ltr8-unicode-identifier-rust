//! What ltr8-unicode-identifier states to the shared reader of case format version 3: its one
//! format, how it is made from a case's options, every entry point of it, its refusals, and the
//! figures of a run of the hub's suite. This is the one file of the suite's reader that names the
//! library.

use std::borrow::Cow;

use ltr8_unicode_identifier::{
    Base, IdentifierFormat, IdentifierParserError, IdentifierProfile, Normalization,
};
use serde_json::{Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Options, Pin, PortError, Refusal, Said,
    Section, Shape, Unstated, WriteText, handing, integer_shape, text_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-unicode-identifier",
        source: &["src"],
        crate_name: "ltr8_unicode_identifier",
        variable: "LTR8_HUB_UNICODE_IDENTIFIER",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![identifier()],
        declared: vec![(
            "lone_surrogates",
            "a Rust string is UTF-8, which holds no lone surrogate",
        )],
        own: vec![("joiners", joiners)],
        sections: vec![
            (
                "The format",
                Section::Nothing(
                    "it names the one format and the order a text is judged in, which each case's \
                     answer holds",
                ),
            ),
            (
                "The reasons",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways; \
                     the index of each reason is each case's answer",
                ),
            ),
            (
                "The value",
                Section::Nothing(
                    "it says that `accepted` is the identifier, equal code point by code point, \
                     which the reader holds of every accepted case",
                ),
            ),
            (
                "A write",
                Section::Asked(&[
                    ("identifier: write(a str, String)", 2364),
                    ("identifier: write(a str, Vec<u8>)", 2364),
                    ("identifier: read again", 68),
                ]),
            ),
            (
                "The options",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways; \
                     the options that make no parser are the cases of the family options",
                ),
            ),
            (
                "The version of Unicode",
                Section::Nothing(
                    "it states that each answer is the same on five versions of Unicode, and what \
                     is left out; the port's tables are of 18.0 alone, so a run asks one version",
                ),
            ),
            (
                "Allowed differences",
                Section::Nothing(
                    "it allows a port to take a greatest length of 0 for one not set, which this \
                     port does not: it refuses the options, as the three cases state",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its table names the cases that rest on a choice, each judged by its stated \
                     answer as every case is",
                ),
            ),
            (
                "How the answers are worked out",
                Section::Nothing("it states how the hub works out its answers"),
            ),
            (
                "Disputed cases",
                Section::Nothing(
                    "it names the directory of the cases a port disputes, of which there are \
                     none, and which is no part of the suite",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![
            ("BidiClass", PROPERTY),
            ("GeneralCategory", PROPERTY),
            ("JoiningType", PROPERTY),
            ("Script", PROPERTY),
            ("ZWJ", PROPERTY),
            ("ZWNJ", PROPERTY),
            ("bidi_class", PROPERTY),
            ("general_category", PROPERTY),
            ("is_default_ignorable", PROPERTY),
            ("is_id_continue", PROPERTY),
            ("is_id_start", PROPERTY),
            ("is_pattern_whitespace", PROPERTY),
            ("is_virama", PROPERTY),
            ("is_whitespace", PROPERTY),
            ("is_xid_continue", PROPERTY),
            ("is_xid_start", PROPERTY),
            ("joining_type", PROPERTY),
            ("joiner_permitted", PROPERTY),
            ("Violation", VIOLATION),
            ("Unicode", SECURITY),
            ("UnicodeVersion", SECURITY),
            ("RestrictionLevel", SECURITY),
            ("ConfusableScope", SECURITY),
            ("Collision", SECURITY),
            (
                "ParseScriptError",
                "the refusal of a script's name, which no option of the format takes",
            ),
            (
                "ParseVersionError",
                "the refusal of a version's name, which no option of the format takes",
            ),
        ],
        debug_by_hand: vec![(
            "IdentifierParserError",
            "its Debug writes each variant by its name with debug_struct, and every field of the \
             variant by its name, as a derive would",
        )],
        debug_in_macro: vec![],
        port_tests: vec![],
        value_members: vec![],
    }
}

/// A property of a code point, which the one format of the suite does not answer.
const PROPERTY: &str = "a property of a code point, which the suite's one format does not answer";

/// What a profile judges of a text as it stands, which the format does not answer.
const VIOLATION: &str =
    "what a profile judges of a text as it stands, which the suite's one format does not answer";

/// UTS #39, which the suite of identifiers does not state.
const SECURITY: &str =
    "UTS #39's skeletons and restriction levels, which no case of the suite states";

/// The accessors and the builder of the format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

/// Whether a case is one the capability `joiners` marks: its input holds U+200C or U+200D, its
/// `continue_base` is `XID` or `ID`, set or by default, and its form is not `NFKC_CASEFOLD`.
fn joiners(case: &crate::reader::suite::Case) -> bool {
    // The input's code points, a lone surrogate among them: the hub marks such a case too.
    let joiner = case
        .input
        .as_ref()
        .is_some_and(|t| t.points.iter().any(|p| *p == 0x200C || *p == 0x200D));
    let base = case
        .option("continue_base")
        .and_then(Json::as_str)
        .is_none_or(|b| b == "XID" || b == "ID");
    let form = case.option("normalization").and_then(Json::as_str) != Some("NFKC_CASEFOLD");
    joiner && base && form
}

impl PortError for IdentifierParserError {
    fn said(&self) -> Said {
        match *self {
            IdentifierParserError::Syntax { rule, index, .. } => {
                Said::new(Kind::Syntax, rule.name()).index(index)
            }
            IdentifierParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint.name())
                .count(Some(count))
                .bound(json!(bound)),
            IdentifierParserError::Limit {
                limit,
                bound,
                index,
                ..
            } => Said::new(Kind::Limit, limit.name())
                .index(index)
                .bound(json!(bound)),
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

fn base(value: &Json) -> Base {
    match value.as_str() {
        Some("XID") => Base::Xid,
        Some("ID") => Base::Id,
        Some("ASCII") => Base::Ascii,
        Some("NONE") => Base::None,
        _ => panic!("a base is {value}, which is none of the four"),
    }
}

fn form(value: &Json) -> Normalization {
    match value.as_str() {
        Some("NONE") => Normalization::None,
        Some("NFC") => Normalization::Nfc,
        Some("NFD") => Normalization::Nfd,
        Some("NFKC") => Normalization::Nfkc,
        Some("NFKD") => Normalization::Nfkd,
        Some("NFKC_CASEFOLD") => Normalization::NfkcCasefold,
        Some("ASCII_CASEFOLD") => Normalization::AsciiCasefold,
        _ => panic!("a form is {value}, which is none of the seven"),
    }
}

/// The format of a case's options, or the refusal of them.
fn make(options: Option<&Options>) -> Made<IdentifierFormat> {
    let mut profile = IdentifierProfile::builder();
    let mut format = IdentifierFormat::builder();
    for (name, value) in options.into_iter().flatten() {
        let text = || value.as_str();
        match name.as_str() {
            "start_base" => profile = profile.start_base(base(value)),
            "continue_base" => profile = profile.continue_base(base(value)),
            "normalization" => profile = profile.normalization(form(value)),
            "start_add" | "continue_add" | "medial" | "exclude" => {
                let Some(chars) = text() else {
                    return Made::Unstated(Unstated::OfType {
                        option: match name.as_str() {
                            "start_add" => "start_add",
                            "continue_add" => "continue_add",
                            "medial" => "medial",
                            _ => "exclude",
                        },
                        why: "a text of a lone surrogate, which no str holds",
                    });
                };
                profile = match name.as_str() {
                    "start_add" => profile.start_add(chars),
                    "continue_add" => profile.continue_add(chars),
                    "medial" => profile.medial(chars),
                    _ => profile.exclude(chars),
                };
            }
            "min_length" | "max_length" => {
                let n = value
                    .as_i64()
                    .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
                let Ok(n) = u64::try_from(n) else {
                    return Made::Unstated(Unstated::BelowZero { ty: "u64" });
                };
                format = if name == "min_length" {
                    format.min_length(n)
                } else {
                    format.max_length(n)
                };
            }
            other => panic!("the option {other} is none this adapter knows"),
        }
    }
    let profile = match profile.build() {
        Ok(profile) => profile,
        Err(error) => return Made::Refused(MadeRefusal::of_step("profile", &error)),
    };
    match format.profile(profile).build() {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of(&error)),
    }
}

/// The fields of a value read, which is the identifier: the reader hands it as the format's value
/// type, `String`, so the parameter is a `&String`.
#[allow(clippy::ptr_arg)]
fn text_fields(value: &String) -> Json {
    Value::String(value.clone())
}

fn identifier() -> Box<dyn Asks> {
    let mut l = Listing {
        options: vec![
            ("start_base", text_shape as Shape),
            ("continue_base", text_shape),
            ("start_add", text_shape),
            ("continue_add", text_shape),
            ("medial", text_shape),
            ("exclude", text_shape),
            ("normalization", text_shape),
            ("min_length", integer_shape),
            ("max_length", integer_shape),
        ],
        reasons: [
            "EMPTY",
            "INPUT_LENGTH",
            "MARKS_IN_A_ROW",
            "NOT_START_CHARACTER",
            "JOINER_OUT_OF_CONTEXT",
            "MEDIAL_AFTER_MEDIAL",
            "NOT_IDENTIFIER_CHARACTER",
            "MEDIAL_AT_END",
        ]
        .iter()
        .map(|r| (*r, true))
        .collect(),
        constraints: vec!["min_length", "max_length"],
        value: Some(text_shape),
        reads_text: true,
        ..Listing::default()
    };
    l.value_lengths = vec!["min_length", "max_length"];
    l.limits = vec!["INPUT_LENGTH", "MARKS_IN_A_ROW"];
    let mut f = Format::new(
        "identifier",
        l,
        make,
        |_| Err("an identifier is a text, and no case states a value"),
        text_fields,
    );
    f.options_refusal = "ParserBuildError";
    f.step_refusals = vec![("profile", "IncoherentProfile")];
    // The format of no option set, which is `Default` and no `const`: it holds its profile, whose
    // sets are on the heap.
    f.standard = Some(("default", IdentifierFormat::default()));
    // A value written again is read with the case's options but the two lengths, and with a
    // `max_length` of 2,048, the greatest (the README's A write, A value written again).
    f.read_again = |mut options| {
        options.insert("max_length".into(), json!(2048));
        options
    };
    f.rebuilt = Some(|f| {
        IdentifierFormat::builder()
            .profile(f.profile().clone())
            .min_length(f.min_length())
            .max_length(f.max_length())
            .build()
            .expect("the options of a format make it again")
    });
    f.reads = vec![
        asks!(read_str, text_fields => |f, t| f.read(t).map(Cow::into_owned)),
        asks!(read_octets, text_fields => |f, t| f.read(t).map(Cow::into_owned)),
        asks!(quiet_str, text_fields => |f, t| f.try_read(t).map(Cow::into_owned)),
        asks!(quiet_octets, text_fields => |f, t| f.try_read(t).map(Cow::into_owned)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
    ];
    f.reads.push(
        asks!(by_value_str(Handed::Text) => |f, t, k| f.read_value(t, |given, identifier| {
            k(handing(json!(identifier), given.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(by_value_octets(Handed::Text) => |f, t, k| f.read_value(t, |given, identifier| {
            k(handing(json!(identifier), given.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::Text) => |f, t, k| f.try_read_value(t, |given, identifier| {
            k(handing(json!(identifier), given.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::Text) => |f, t, k| f.try_read_value(t, |given, identifier| {
            k(handing(json!(identifier), given.as_bytes()))
        })),
    );
    let text: WriteText<IdentifierFormat> = asks!(text | f, t, s | f.write(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable(t)));
    f.refusals = vec![
        Refusal {
            kind: Kind::Syntax,
            type_name: "IdentifierParserError",
            variant: "Syntax",
            names: &[],
            stands: false,
        },
        Refusal {
            kind: Kind::Constraint,
            type_name: "IdentifierParserError",
            variant: "Length",
            names: &[],
            stands: false,
        },
        Refusal {
            kind: Kind::Limit,
            type_name: "IdentifierParserError",
            variant: "Limit",
            names: &[],
            stands: false,
        },
    ];
    f.unasked = ["builder", "profile", "min_length", "max_length"]
        .iter()
        .map(|m| (*m, MADE_BY))
        .collect();
    f.reaches = vec![
        "IdentifierFormatBuilder",
        "IdentifierProfile",
        "IdentifierProfileBuilder",
        "Base",
        "Normalization",
        "IncoherentProfile",
        "ParserBuildError",
        "Sink",
        "Rule",
        "Constraint",
        "Limit",
    ];
    Box::new(f)
}
