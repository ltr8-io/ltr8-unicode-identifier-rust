//! Asks the library every case of the hub's conformance suite.
//!
//! The suite has one format, `identifier`: a text, or octets, read to the identifier it is. A case
//! names the options of a format, and the library's format is made with them and asked through each
//! way in that it has.

mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use std::cell::Cell;

use ltr8_unicode_identifier::{
    Base, Constraint, GeneralCategory, IdentifierFormat, IdentifierParserError, IdentifierProfile,
    Limit, Normalization, general_category, is_default_ignorable,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// The input ceiling, in code points.
const INPUT_CEILING: u64 = 8192;

/// The most marks in a row, in the text as written.
const MARKS_IN_A_ROW: u64 = 30;

/// What a read answers, in the suite's terms. An index is of bytes.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(String),
    Reason(&'static str, usize),
    Constraint(&'static str),
    /// A limit's name, its figure and its index in bytes.
    Limit(&'static str, u64, usize),
}

/// The cases of each family at the commit that the suite is pinned to.
const FAMILIES: [(&str, usize); 16] = [
    ("choice-ceiling", 38),
    ("choice-lengths", 101),
    ("choice-marks-in-a-row", 342),
    ("choice-octets", 257),
    ("choice-surrogates", 39),
    ("first-fault", 27),
    ("forms", 238),
    ("joiners", 107),
    ("long-runs", 98),
    ("no-joiners", 11),
    ("options", 108),
    ("profiles", 160),
    ("properties", 466),
    ("sampled", 60),
    ("shapes", 85),
    ("values", 74),
];

/// What the port declares it lacks, and the cases that each marks: its strings hold no lone
/// surrogate. The capabilities `octets` and `joiners` are not lacked, and are run.
const DECLARED: [(&str, usize); 1] = [("lone_surrogates", 55)];

/// The capabilities that the README lists, and the number of cases that mark each.
const CAPABILITIES: [(&str, usize); 3] =
    [("joiners", 110), ("lone_surrogates", 55), ("octets", 296)];

/// The capabilities that a case's content marks.
fn marks(case: &Case) -> Vec<&'static str> {
    let mut marked = Vec::new();
    if matches!(case.asked, Asked::Octets(_)) {
        marked.push("octets");
    }
    if case.lone_surrogates {
        marked.push("lone_surrogates");
    }
    let joiner = match &case.asked {
        Asked::Text(text) => text.contains(['\u{200C}', '\u{200D}']),
        Asked::LoneSurrogates(points) => points.iter().any(|p| [0x200C, 0x200D].contains(p)),
        _ => false,
    };
    if joiner {
        let option = |name: &str, default: &str| {
            case.options
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or(default)
                .to_owned()
        };
        let continues = option("continue_base", "XID");
        let form = option("normalization", "NFC");
        if (continues == "XID" || continues == "ID") && form != "NFKC_CASEFOLD" {
            marked.push("joiners");
        }
    }
    marked
}

/// What running cases found.
struct Run {
    ran: usize,
    /// The accepted cases whose value a write refuses, since its form lengthened a run of marks
    /// past 30.
    unwritten: usize,
    skipped: BTreeMap<&'static str, usize>,
    marked: BTreeMap<&'static str, usize>,
    families: BTreeMap<String, usize>,
    below_zero: usize,
    /// The cases that a limit refuses, which are run.
    limits: usize,
    options_refused: usize,
    /// The id of each case that failed, a colon and what differed.
    failures: Vec<String>,
}

/// Runs the cases as the suite is run: the port declares what it lacks and skips what that marks,
/// and every other case is asked of the library. Every test of the reader goes through here.
fn run(cases: &[Case]) -> Run {
    UNWRITTEN.set(0);
    let mut run = Run {
        ran: 0,
        unwritten: 0,
        skipped: BTreeMap::new(),
        marked: BTreeMap::new(),
        families: BTreeMap::new(),
        below_zero: 0,
        limits: 0,
        options_refused: 0,
        failures: Vec::new(),
    };
    for case in cases {
        let family = case.id.split('.').next().expect("a family");
        *run.families.entry(family.to_owned()).or_default() += 1;
        let capabilities = marks(case);
        for capability in &capabilities {
            *run.marked.entry(capability).or_default() += 1;
        }
        // The port declares that it lacks this one, and skips what it marks.
        if let Some(lacked) = capabilities.iter().find(|name| **name == "lone_surrogates") {
            *run.skipped.entry(lacked).or_default() += 1;
            continue;
        }
        run.ran += 1;
        if matches!(case.answer, Answer::Options) {
            run.options_refused += 1;
        }
        if matches!(&case.answer, Answer::Reason(name, ..) if limit_named(name).is_some()) {
            run.limits += 1;
        }
        if states_below_zero(&case.options) {
            run.below_zero += 1;
        }
        if let Err(what) = judge(case) {
            run.failures.push(format!("{}: {what}", case.id));
        }
    }
    run.unwritten = UNWRITTEN.get();
    run
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory(
        "ltr8-unicode-identifier",
        "LTR8_HUB_UNICODE_IDENTIFIER",
    ));
    let run = run(&suite.cases);
    let skips: usize = run.skipped.values().sum();
    println!(
        "{} files, {} cases run, {} passed, {skips} skipped ({:?}), {} faults",
        suite.files,
        run.ran,
        run.ran - run.failures.len(),
        run.skipped,
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        run.failures.is_empty(),
        "{} failed: {:#?}",
        run.failures.len(),
        run.failures
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    let families: BTreeMap<&str, usize> =
        run.families.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(families, BTreeMap::from(FAMILIES));
    assert_eq!(
        (suite.files, suite.cases.len(), run.ran, skips),
        (16, 2211, 2156, 55)
    );
    assert_eq!(
        run.options_refused, 108,
        "the cases of the options, each a refusal of them"
    );
    assert_eq!(
        run.unwritten, 66,
        "the accepted cases whose form lengthens a run of marks past 30, as the Java counts them"
    );
    // The README's table of capabilities is held to the cases that mark each: the table is what
    // the cases hold, a declaration that marks no case is a failure, and so is a skip that none
    // marks.
    let table: BTreeMap<&str, usize> = suite
        .capabilities
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    assert_eq!(
        table, run.marked,
        "the README's table is what the cases mark"
    );
    assert_eq!(table, BTreeMap::from(CAPABILITIES));
    assert_eq!(run.skipped, BTreeMap::from(DECLARED), "each skip is marked");
    assert_eq!(
        run.marked["octets"], 296,
        "the cases of octets are run, and none is skipped"
    );
    assert_eq!(
        run.marked["joiners"], 110,
        "the host has the joiners as XID_Continue: 109 of the 110 are run, and one is skipped for \
         a lone surrogate"
    );
    // The README lists exactly two limits, the input ceiling and the marks in a row, and the
    // ceiling of one `max_length`.
    assert_eq!(
        suite.limits,
        [
            (
                "INPUT_LENGTH".to_owned(),
                "identifier".to_owned(),
                i64::try_from(INPUT_CEILING).unwrap()
            ),
            (
                "MARKS_IN_A_ROW".to_owned(),
                "identifier".to_owned(),
                i64::try_from(MARKS_IN_A_ROW).unwrap()
            )
        ],
        "the hub lists two limits, each with its figure, and this port maps each to its kind"
    );
    assert_eq!(
        suite.ceilings,
        [("identifier".to_owned(), 256, 2048)],
        "the ceiling of `max_length` is eight times its default"
    );
    assert!(
        suite
            .limits
            .iter()
            .all(|(name, _, _)| limit_named(name).is_some()),
        "every limit the hub lists is a kind of this port's refusals"
    );
    assert_eq!(
        run.limits, 147,
        "the cases refused for a limit that are run: 30 of INPUT_LENGTH and 117 of MARKS_IN_A_ROW; \
         two of INPUT_LENGTH hold a lone surrogate"
    );
    assert_eq!(
        run.below_zero, 6,
        "the cases of a length below 0 are run, as refusals of the options"
    );
}

/// Whether the options state a length below 0, which no `u64` holds.
fn states_below_zero(options: &Map<String, Value>) -> bool {
    ["min_length", "max_length"].iter().any(|name| {
        options
            .get(*name)
            .and_then(Value::as_i64)
            .is_some_and(|n| n < 0)
    })
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Err("the suite is of version 3 of the case format, and this reader reads 2".into())
    );
    assert_eq!(
        suite::check_version("# The suite\n"),
        Err("the suite's README states no version of the case format".into())
    );
}

/// A suite that is not fetched fails the tests, and is never skipped.
#[test]
#[should_panic(expected = "run scripts/fetch-references.sh")]
fn a_suite_that_is_not_fetched_fails() {
    suite::cases_in(Path::new("/nonexistent/hub"));
}

fn text_case(input: &str, answer: Answer, options: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: "identifier".into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
        lone_surrogates: false,
    }
}

fn octets_case(octets: &[u8], answer: Answer) -> Case {
    Case {
        id: "an-octets-case".into(),
        format: "identifier".into(),
        options: Map::new(),
        asked: Asked::Octets(octets.to_vec()),
        answer,
        lone_surrogates: false,
    }
}

fn accepted(value: &str) -> Answer {
    Answer::Accepted(Value::String(value.into()))
}

fn reason(reason: &str, index: usize) -> Answer {
    Answer::Reason(reason.into(), Some(index), None)
}

fn reason_with_value(reason: &str, index: usize, value: &str) -> Answer {
    Answer::Reason(
        reason.into(),
        Some(index),
        Some(Value::String(value.into())),
    )
}

fn constraint(name: &str) -> Answer {
    Answer::Constraint(name.into())
}

fn options_case(options: Value) -> Case {
    Case {
        id: "an-options-case".into(),
        format: "identifier".into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Options,
        answer: Answer::Options,
        lone_surrogates: false,
    }
}

/// An option that the contract does not list, or of the wrong kind, is a fault, and no format is
/// made for it.
#[test]
fn a_case_of_an_option_not_known_fails() {
    assert_eq!(
        judge(&options_case(json!({ "max_length": 0 }))),
        Ok(()),
        "options that make no format, as the case says"
    );
    let fault =
        judge(&options_case(json!({ "max_length": 5, "allow_idn": true }))).expect_err("a fault");
    assert!(
        fault.contains("does not know the option allow_idn"),
        "{fault}"
    );
    let fault = judge(&options_case(json!({ "max_length": "5" }))).expect_err("a fault");
    assert!(fault.contains("no whole number"), "{fault}");
    let fault = judge(&options_case(json!({ "medial": 5 }))).expect_err("a fault");
    assert!(fault.contains("no text"), "{fault}");
    let fault = judge(&options_case(json!({ "start_base": "UNICODE" }))).expect_err("a fault");
    assert!(fault.contains("names no base"), "{fault}");
    let fault = judge(&options_case(json!({ "normalization": "NFX" }))).expect_err("a fault");
    assert!(fault.contains("names no form"), "{fault}");
    // A text of a case with a lone surrogate cannot be an option of a case that is run.
    let fault = judge(&options_case(json!({ "medial": [55296] }))).expect_err("a fault");
    assert!(fault.contains("no text"), "{fault}");
}

/// A member of an answer that the contract does not name is a fault, and not left unread.
#[test]
fn an_unknown_member_of_an_answer_fails() {
    let file = |case: &str| {
        let text =
            format!("{{\"family\": \"shapes\", \"about\": \"A.\", \"cases\": [\n{case}\n]}}\n");
        let directory =
            std::env::temp_dir().join(format!("ltr8-uid-reader-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("shapes.json");
        std::fs::write(&path, text).unwrap();
        let outcome = suite::read_one(&path);
        std::fs::remove_dir_all(&directory).unwrap();
        outcome
    };
    let right = r#"{"id": "shapes.a", "format": "identifier", "input": "a", "accepted": "a"}"#;
    assert!(file(right).is_ok());
    let extra = r#"{"id": "shapes.a", "format": "identifier", "input": "a", "accepted": "a", "written": "a"}"#;
    assert!(file(extra).expect_err("a fault").contains("does not name"));
    let refusal = r#"{"id": "shapes.a", "format": "identifier", "input": "", "refused": {"reason": "EMPTY", "index": 0, "extra": 1}}"#;
    assert!(file(refusal).expect_err("a fault").contains("extra"));
    let value = r#"{"id": "shapes.a", "format": "identifier", "value": {}, "written": "a"}"#;
    assert!(file(value).is_err());
    let both = r#"{"id": "shapes.a", "format": "identifier", "input": "a", "octets": "61", "accepted": "a"}"#;
    assert!(file(both).expect_err("a fault").contains("two things"));
    let neither = r#"{"id": "shapes.a", "format": "identifier", "input": "a"}"#;
    assert!(file(neither).expect_err("a fault").contains("no answer"));
    let id = r#"{"id": "forms.a", "format": "identifier", "input": "a", "accepted": "a"}"#;
    assert!(
        file(id)
            .expect_err("a fault")
            .contains("no id of the family")
    );
    let array = r#"{"id": "shapes.a", "format": "identifier", "input": [97], "accepted": "a"}"#;
    assert!(file(array).expect_err("a fault").contains("no text"));
    let null = r#"{"id": "shapes.a", "format": "identifier", "input": "a", "accepted": null}"#;
    assert!(file(null).expect_err("a fault").contains("null"));
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| text_case("a-", reason("NOT_IDENTIFIER_CHARACTER", index), json!({}));
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    // An index counts code points, and is held to the text's own length.
    let case = |index| {
        text_case(
            "a\u{e9}-",
            reason("NOT_IDENTIFIER_CHARACTER", index),
            json!({}),
        )
    };
    assert!(judge(&case(2)).is_ok());
    let fault = judge(&case(4)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    // An index of octets is held to the octets.
    let case = |index| octets_case(b"a\xFF", reason("NOT_IDENTIFIER_CHARACTER", index));
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each member that a case can state, is found by the reader: the
/// cases are run as the suite is, and exactly the wrong ones fail. The same is done to a copy of
/// the whole suite by `scripts/test-planted.sh`, which runs the reader through its entry point.
#[test]
fn a_wrong_answer_fails() {
    let none = || json!({});
    // The right answers, so that each wrong one below fails for what it plants.
    let rights = vec![
        text_case("ab", accepted("ab"), none()),
        text_case("e\u{301}", accepted("\u{e9}"), none()),
        text_case("1a", reason("NOT_START_CHARACTER", 0), none()),
        text_case("a-", reason("NOT_IDENTIFIER_CHARACTER", 1), none()),
        text_case("a\u{e9}-", reason("NOT_IDENTIFIER_CHARACTER", 2), none()),
        // Under NFKC the value is `a--`, refused at its 2nd character, which U+FF0D makes: the
        // index is the text's 2nd character, and the text holds no other.
        text_case(
            "a\u{ff0d}-",
            reason("NOT_IDENTIFIER_CHARACTER", 1),
            json!({ "normalization": "NFKC" }),
        ),
        text_case("abc", constraint("max_length"), json!({ "max_length": 2 })),
        text_case("a", constraint("min_length"), json!({ "min_length": 2 })),
        text_case("a", Answer::Options, json!({ "max_length": 0 })),
        octets_case(b"a\xFF", reason("NOT_IDENTIFIER_CHARACTER", 1)),
        octets_case(b"\xFFa", reason("NOT_START_CHARACTER", 0)),
        octets_case(b"ab", accepted("ab")),
        text_case(
            "a\u{2d}b",
            reason("NOT_IDENTIFIER_CHARACTER", 1),
            json!({ "medial": "" }),
        ),
        text_case("a-", reason("MEDIAL_AT_END", 1), json!({ "medial": "-" })),
        text_case(
            "a--b",
            reason("MEDIAL_AFTER_MEDIAL", 2),
            json!({ "medial": "-" }),
        ),
        text_case(
            "a-b",
            accepted("a-b"),
            json!({ "medial": "-", "exclude": "q" }),
        ),
    ];
    let mut cases: Vec<Case> = Vec::new();
    for (n, right) in rights.iter().enumerate() {
        let mut copy = copy_of(right);
        copy.id = format!("right.{n}");
        cases.push(copy);
    }
    let right = run(&cases);
    assert_eq!(right.failures, Vec::<String>::new());
    let mut planted: Vec<String> = Vec::new();
    let mut plant = |mutate: &dyn Fn(&mut Case), from: usize| {
        let mut case = copy_of(&rights[from]);
        mutate(&mut case);
        case.id = format!("wrong.{}", planted.len());
        planted.push(case.id.clone());
        cases.push(case);
    };
    // The value read: the last character, the first, and one that is nothing.
    plant(&|c| c.answer = accepted("ac"), 0);
    plant(&|c| c.answer = accepted("bb"), 0);
    plant(&|c| c.answer = accepted("e\u{301}"), 1);
    plant(&|c| c.answer = accepted(""), 0);
    // The verdict, each way.
    plant(&|c| c.answer = reason("EMPTY", 0), 0);
    plant(&|c| c.answer = accepted("a-"), 3);
    plant(&|c| c.answer = accepted("a"), 6);
    plant(&|c| c.answer = accepted("a"), 7);
    plant(&|c| c.answer = Answer::Options, 0);
    plant(&|c| c.answer = accepted("a"), 8);
    plant(&|c| c.answer = accepted("a"), 9);
    // A reason, of each kind that the rights have.
    plant(&|c| c.answer = reason("NOT_START_CHARACTER", 1), 3);
    plant(&|c| c.answer = reason("MEDIAL_AT_END", 0), 2);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 0), 2);
    plant(&|c| c.answer = reason("MEDIAL_AFTER_MEDIAL", 1), 13);
    plant(&|c| c.answer = reason("MEDIAL_AT_END", 2), 14);
    plant(&|c| c.answer = reason("JOINER_OUT_OF_CONTEXT", 1), 13);
    // An index: one on, one before, past a character beyond ASCII, of octets, and of octets before.
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 2), 3);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 0), 3);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 1), 4);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 3), 4);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 0), 9);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 2), 9);
    plant(&|c| c.answer = reason("NOT_START_CHARACTER", 1), 10);
    // The index of a refusal after a form, which is 1 for `a`, U+FF0D and `-` under NFKC: one on,
    // and one before.
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 2), 5);
    plant(&|c| c.answer = reason("NOT_IDENTIFIER_CHARACTER", 0), 5);
    // A case that states a value of a refusal, which no refusal holds.
    plant(
        &|c| c.answer = reason_with_value("NOT_IDENTIFIER_CHARACTER", 1, "a--"),
        5,
    );
    // A constraint, and each option's name for it.
    plant(&|c| c.answer = constraint("min_length"), 6);
    plant(&|c| c.answer = constraint("max_length"), 7);
    // The options of a case: one that makes no format, said to make one, and the reverse.
    plant(&|c| c.options = Map::new(), 8);
    plant(
        &|c| c.options = json!({ "max_length": 2 }).as_object().unwrap().clone(),
        7,
    );
    plant(
        &|c| c.options = json!({ "min_length": 2 }).as_object().unwrap().clone(),
        6,
    );
    // What is asked: the octets, and the text.
    plant(&|c| c.asked = Asked::Octets(b"a".to_vec()), 9);
    plant(&|c| c.asked = Asked::Text("a".into()), 3);
    let found = run(&cases);
    let failed: Vec<&str> = found
        .failures
        .iter()
        .map(|failure| failure.split(':').next().expect("an id"))
        .collect();
    assert_eq!(failed, planted, "exactly the wrong answers fail, in order");
    assert_eq!(found.ran, cases.len());
}

/// A copy of a case, which `Case` has no `Clone` for.
fn copy_of(from: &Case) -> Case {
    Case {
        id: from.id.clone(),
        format: from.format.clone(),
        options: from.options.clone(),
        asked: match &from.asked {
            Asked::Text(text) => Asked::Text(text.clone()),
            Asked::Octets(octets) => Asked::Octets(octets.clone()),
            other => panic!("{other:?}"),
        },
        answer: match &from.answer {
            Answer::Accepted(value) => Answer::Accepted(value.clone()),
            Answer::Reason(name, index, value) => {
                Answer::Reason(name.clone(), *index, value.clone())
            }
            Answer::Constraint(name) => Answer::Constraint(name.clone()),
            Answer::Options => Answer::Options,
        },
        lone_surrogates: false,
    }
}

/// How the library is asked of a text, and what each way in answers.
#[derive(Debug)]
enum Way {
    Str,
    Bytes,
    Owned,
    Vector,
}

fn said(result: Result<std::borrow::Cow<'_, str>, IdentifierParserError>) -> Said {
    match result {
        Ok(value) => Said::Accepted(value.into_owned()),
        Err(IdentifierParserError::Syntax { rule, index, .. }) => Said::Reason(rule.name(), index),
        Err(IdentifierParserError::Length { constraint, .. }) => {
            Said::Constraint(constraint.name())
        }
        Err(IdentifierParserError::Limit {
            limit,
            bound,
            index,
            ..
        }) => Said::Limit(limit.name(), bound, index),
        Err(other) => panic!("an error that the contract does not name: {other:?}"),
    }
}

/// The text of a value of the case: a string. An array is a lone surrogate, which a case that is
/// run does not hold.
fn text_of(value: &Value, what: &str) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        other => Err(format!("{what} is no text: {other}")),
    }
}

/// The byte index of an index of code points into a text, which is held to the text's length.
fn byte_index(text: &str, index: usize) -> Result<usize, String> {
    let mut at = 0;
    let mut chars = text.chars();
    for _ in 0..index {
        match chars.next() {
            Some(c) => at += c.len_utf8(),
            None => return Err(format!("the index {index} is past the end of the text")),
        }
    }
    Ok(at)
}

/// The format that a case's options make, or that they make none.
fn make(options: &Map<String, Value>) -> Result<Option<IdentifierFormat>, String> {
    let base = |name: &str, value: &Value| match value.as_str() {
        Some("XID") => Ok(Base::Xid),
        Some("ID") => Ok(Base::Id),
        Some("ASCII") => Ok(Base::Ascii),
        Some("NONE") => Ok(Base::None),
        _ => Err(format!("{name}: {value} names no base")),
    };
    let form = |value: &Value| {
        Ok(match value.as_str() {
            Some("NONE") => Normalization::None,
            Some("NFC") => Normalization::Nfc,
            Some("NFD") => Normalization::Nfd,
            Some("NFKC") => Normalization::Nfkc,
            Some("NFKD") => Normalization::Nfkd,
            Some("NFKC_CASEFOLD") => Normalization::NfkcCasefold,
            Some("ASCII_CASEFOLD") => Normalization::AsciiCasefold,
            _ => return Err(format!("normalization: {value} names no form")),
        })
    };
    let mut profile = IdentifierProfile::builder();
    let (mut min_length, mut max_length) = (None, None);
    for (name, value) in options {
        let set = || text_of(value, &format!("the option {name}"));
        match name.as_str() {
            "start_base" => profile = profile.start_base(base(name, value)?),
            "continue_base" => profile = profile.continue_base(base(name, value)?),
            "start_add" => profile = profile.start_add(&set()?),
            "continue_add" => profile = profile.continue_add(&set()?),
            "medial" => profile = profile.medial(&set()?),
            "exclude" => profile = profile.exclude(&set()?),
            "normalization" => profile = profile.normalization(form(value)?),
            "min_length" | "max_length" => {
                let Some(n) = value.as_i64() else {
                    return Err(format!("{name}: {value} is no whole number"));
                };
                let slot = if name == "min_length" {
                    &mut min_length
                } else {
                    &mut max_length
                };
                *slot = Some(n);
            }
            other => return Err(format!("this reader does not know the option {other}")),
        }
    }
    // A length below 0 is none that a `u64` holds, and that is the port's refusal.
    if [min_length, max_length].iter().flatten().any(|n| *n < 0) {
        return Ok(None);
    }
    let Ok(profile) = profile.build() else {
        return Ok(None);
    };
    let mut format = IdentifierFormat::builder().profile(profile);
    if let Some(n) = min_length {
        format = format.min_length(u64::try_from(n).expect("a length"));
    }
    if let Some(n) = max_length {
        format = format.max_length(u64::try_from(n).expect("a length"));
    }
    Ok(format.build().ok())
}

/// Asks the library what the case asks, and holds each answer to the case.
fn judge(case: &Case) -> Result<(), String> {
    if case.format != "identifier" {
        return Err(format!(
            "the format {} is not one the suite lists",
            case.format
        ));
    }
    let made = make(&case.options)?;
    let format = match (&case.answer, made) {
        (Answer::Options, None) => return Ok(()),
        (Answer::Options, Some(_)) => return Err("the options make a format".into()),
        (_, None) => return Err("the options make no format".into()),
        (_, Some(format)) => format,
    };
    // What each way in answers.
    let answers: Vec<(Way, Said)> = match &case.asked {
        Asked::Text(text) => {
            let owned = text.clone();
            vec![
                (Way::Str, said(format.read(text.as_str()))),
                (Way::Bytes, said(format.read(text.as_bytes()))),
                (Way::Owned, said(format.read(&owned))),
                (Way::Vector, said(format.read(&text.as_bytes().to_vec()))),
            ]
        }
        Asked::Octets(octets) => vec![
            (Way::Bytes, said(format.read(octets.as_slice()))),
            (Way::Vector, said(format.read(octets))),
        ],
        other => return Err(format!("{other:?} is a case that this port does not run")),
    };
    // A refusal's index is in code points of the text as given, and in octets for a case of
    // octets. The library answers in bytes of it, and the value that a form makes is not asked.
    let expected = match &case.answer {
        Answer::Accepted(value) => Said::Accepted(text_of(value, "`accepted`")?),
        Answer::Constraint(name) => match name.as_str() {
            "min_length" => Said::Constraint(Constraint::MinLength.name()),
            "max_length" => Said::Constraint(Constraint::MaxLength.name()),
            other => return Err(format!("the constraint {other} is none the contract lists")),
        },
        Answer::Reason(name, index, value) => {
            let Some(index) = index else {
                return Err("a refusal of a reason states no index".into());
            };
            // A refusal holds no value, and no case states one: every index is into the text.
            if value.is_some() {
                return Err("a refusal holds no value, and a case states one".into());
            }
            if let Some(limit) = limit_named(name) {
                let index = match &case.asked {
                    Asked::Octets(octets) if *index > octets.len() => {
                        return Err(format!("the index {index} is past the end of the octets"));
                    }
                    Asked::Octets(_) => *index,
                    Asked::Text(text) => byte_index(text, *index)?,
                    _ => return Err("a case that asks nothing refuses a limit".into()),
                };
                Said::Limit(limit.name(), figure_of(limit), index)
            } else {
                let name = reason_named(name)?;
                let index = match &case.asked {
                    Asked::Octets(octets) => {
                        if *index > octets.len() {
                            return Err(format!("the index {index} is past the end of the octets"));
                        }
                        *index
                    }
                    Asked::Text(text) => byte_index(text, *index)?,
                    _ => return Err("a case that asks nothing refuses a reason".into()),
                };
                Said::Reason(name, index)
            }
        }
        Answer::Options => return Err("unreachable".into()),
    };
    for (way, said) in answers {
        if said != expected {
            return Err(format!(
                "{way:?} answered {said:?}, and the case states {expected:?}"
            ));
        }
    }
    match &case.asked {
        Asked::Text(text) => ask_the_rest(&format, text.as_bytes()),
        Asked::Octets(octets) => ask_the_rest(&format, octets),
        _ => Ok(()),
    }
}

thread_local! {
    /// The values read, on this thread, whose form lengthened a run of marks past 30, which a write
    /// refuses.
    static UNWRITTEN: Cell<usize> = const { Cell::new(0) };
}

/// The longest run of marks in a text as written, counted as the hub's `docs/answers.md` counts
/// it: `Mn`, `Mc`, `Me`, U+FF9E and U+FF9F count one, and a default ignorable that is no mark
/// neither counts nor ends a run.
fn longest_run(text: &str) -> usize {
    let (mut run, mut longest) = (0, 0);
    for c in text.chars() {
        let mark = matches!(c, '\u{ff9e}' | '\u{ff9f}')
            || matches!(
                general_category(c),
                GeneralCategory::NonspacingMark
                    | GeneralCategory::SpacingMark
                    | GeneralCategory::EnclosingMark
            );
        if mark {
            run += 1;
            longest = longest.max(run);
        } else if !is_default_ignorable(c) {
            run = 0;
        }
    }
    longest
}

/// Every other read, and the write where the text is a `str`, each held to what `read` answered:
/// the same text read or the same error, and a write that appends the text as given or refuses
/// it with the read's error and appends nothing. A value that is read is written and read back,
/// to itself, unless its form lengthened a run of marks past 30 where the text's run did not
/// pass it, which a write refuses as `MARKS_IN_A_ROW` (the owner's choice, the hub's
/// `docs/answers.md`, Marks in a row).
fn ask_the_rest(format: &IdentifierFormat, octets: &[u8]) -> Result<(), String> {
    let read = format.read(octets);
    let as_given = || core::str::from_utf8(octets).expect("a text that reads is UTF-8");
    if format.try_read(octets) != read.clone().ok() {
        return Err("try_read answered other than read".into());
    }
    if format.is_valid(octets) != read.is_ok() {
        return Err("is_valid answered other than read".into());
    }
    let read_str = format.read_str(octets);
    match (&read, &read_str) {
        (Ok(_), Ok(text)) if *text == as_given() => {}
        (Err(error), Err(other)) if error == other => {}
        _ => return Err(format!("read_str answered {read_str:?}, and read {read:?}")),
    }
    if format.try_read_str(octets) != read_str.ok() {
        return Err("try_read_str answered other than read_str".into());
    }
    let valued = format.read_value(octets, |text, value| (text, value));
    match (&read, &valued) {
        (Ok(value), Ok((text, made))) if *text == as_given() && made == value => {}
        (Err(error), Err(other)) if error == other => {}
        _ => return Err(format!("read_value answered {valued:?}, and read {read:?}")),
    }
    if format.try_read_value(octets, |text, value| (text, value)) != valued.clone().ok() {
        return Err("try_read_value answered other than read_value".into());
    }
    let Ok(text) = core::str::from_utf8(octets) else {
        return Ok(());
    };
    let mut string = String::from("<");
    let mut vector = b"<".to_vec();
    let written = (
        format.write_str(&mut string, text),
        format.write_str(&mut vector, text),
    );
    match (&read, &written) {
        (Ok(_), (Ok(()), Ok(())))
            if string == format!("<{text}") && vector == string.as_bytes() => {}
        (Err(error), (Err(one), Err(other)))
            if error == one && error == other && string == "<" && vector == b"<" => {}
        _ => return Err(format!("write_str answered {written:?}, and read {read:?}")),
    }
    if format.is_writable_str(text) != read.is_ok() {
        return Err("is_writable_str answered other than read".into());
    }
    if let Ok(value) = &read {
        let mut again = String::new();
        match format.write_str(&mut again, value) {
            Ok(()) if again == **value && format.read(&again).as_ref() == Ok(value) => {}
            Err(IdentifierParserError::Limit {
                limit: Limit::MarksInARow,
                ..
            }) if longest_run(value) > 30 && longest_run(text) <= 30 => {
                UNWRITTEN.set(UNWRITTEN.get() + 1);
            }
            other => return Err(format!("the value read is written as {other:?}")),
        }
    }
    Ok(())
}

/// The limit that a reason of the contract's table names, if it names one.
fn limit_named(name: &str) -> Option<Limit> {
    [Limit::InputLength, Limit::MarksInARow]
        .into_iter()
        .find(|limit| limit.name() == name)
}

/// The figure that a limit carries.
fn figure_of(limit: Limit) -> u64 {
    match limit {
        Limit::InputLength => INPUT_CEILING,
        Limit::MarksInARow => MARKS_IN_A_ROW,
        other => panic!("a limit that this reader holds no figure of: {other:?}"),
    }
}

/// The name of a reason of the contract's table, as the library spells it.
fn reason_named(name: &str) -> Result<&'static str, String> {
    [
        "EMPTY",
        "NOT_START_CHARACTER",
        "JOINER_OUT_OF_CONTEXT",
        "MEDIAL_AFTER_MEDIAL",
        "NOT_IDENTIFIER_CHARACTER",
        "MEDIAL_AT_END",
    ]
    .into_iter()
    .find(|known| *known == name)
    .ok_or_else(|| format!("the reason {name} is none the contract lists"))
}
