//! Reads a hub's suite to the contract in its `README.md`, which every ltr8 hub shares. Nothing
//! here knows what a case asks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::{Map, Value};

const VERSION: &str = "The cases are written to version 2 of the case format.";
const VERSION_START: &str = "The cases are written to version ";

#[derive(Debug)]
pub struct Case {
    pub id: String,
    pub format: String,
    pub options: Map<String, Value>,
    pub asked: Asked,
    pub answer: Answer,
    /// Whether a text of the case, in any place, holds a lone surrogate, written as an array.
    pub lone_surrogates: bool,
}

#[derive(Debug)]
pub enum Asked {
    /// A text, whose UTF-8 is read.
    Text(String),
    /// Octets, which may be no UTF-8.
    Octets(Vec<u8>),
    /// A text that holds a lone surrogate, which no text of Rust's does: its code points.
    LoneSurrogates(Vec<u64>),
    /// Nothing but to make the parser.
    Options,
}

#[derive(Debug)]
pub enum Answer {
    /// The identifier read.
    Accepted(Value),
    /// A reason, its index, and the value that the read made of the text where it holds one.
    Reason(String, Option<usize>, Option<Value>),
    Constraint(String),
    Options,
}

pub struct Suite {
    pub files: usize,
    pub cases: Vec<Case>,
    /// The capabilities the README lists, each with the number of cases it says mark it.
    pub capabilities: BTreeMap<String, usize>,
    /// The rows of the README's `## The limits`: the refusal, what it reads, and its bound.
    pub limits: Vec<(String, String, i64)>,
    /// The rows of its table of `max_length` ceilings: what it is of, the default and the ceiling.
    pub ceilings: Vec<(String, usize, usize)>,
    /// What breaks the contract, each with its file.
    pub faults: Vec<String>,
}

/// The cases of the hub that the variable names a checkout of, or of the one that
/// `scripts/fetch-references.sh` fetched. One that is not there is a failure and not a skip.
pub fn directory(hub: &str, variable: &str) -> PathBuf {
    let root = env::var_os(variable).map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".references/hubs")
                .join(hub)
        },
        PathBuf::from,
    );
    cases_in(&root)
}

/// The cases of a checkout of the hub at `root`.
pub fn cases_in(root: &Path) -> PathBuf {
    let cases = root.join("conformance/cases");
    assert!(
        cases.is_dir(),
        "{} is not there: run scripts/fetch-references.sh",
        cases.display()
    );
    cases
}

/// The line that states the version of the case format, which must be the one this reader reads.
pub fn check_version(contract: &str) -> Result<(), String> {
    let mut stated = contract
        .lines()
        .filter(|line| line.starts_with(VERSION_START));
    match stated.next() {
        Some(VERSION) => Ok(()),
        Some(line) => {
            let found = line[VERSION_START.len()..].split(' ').next().unwrap_or("");
            Err(format!(
                "the suite is of version {found} of the case format, and this reader reads 2"
            ))
        }
        None => Err("the suite's README states no version of the case format".into()),
    }
}

pub fn read(directory: &Path) -> Suite {
    let contract = fs::read_to_string(directory.join("README.md")).expect("the suite's README");
    if let Err(fault) = check_version(&contract) {
        panic!("{fault}");
    }
    let mut suite = Suite {
        files: 0,
        cases: Vec::new(),
        capabilities: capabilities(&contract),
        limits: limits(&contract),
        ceilings: ceilings(&contract),
        faults: Vec::new(),
    };
    let mut ids = BTreeSet::new();
    let entries = fs::read_dir(directory).expect("the suite's directory");
    let names: BTreeMap<String, PathBuf> = entries
        .map(|entry| entry.expect("an entry of the suite"))
        .map(|entry| {
            (
                entry.file_name().into_string().expect("a name"),
                entry.path(),
            )
        })
        .filter(|(name, _)| name.ends_with(".json"))
        .collect();
    for (name, path) in names {
        suite.files += 1;
        if let Err(fault) = read_file(&name, &path, &mut ids, &mut suite.cases) {
            suite.faults.push(format!("{name}: {fault}"));
        }
    }
    if suite.cases.is_empty() {
        suite.faults.push("the suite holds no case".into());
    }
    suite
}

fn read_file(
    name: &str,
    path: &Path,
    ids: &mut BTreeSet<String>,
    cases: &mut Vec<Case>,
) -> Result<(), String> {
    if !fs::symlink_metadata(path).is_ok_and(|found| found.is_file()) {
        return Err("is no regular file".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if !bytes
        .iter()
        .all(|&byte| byte == b'\n' || (b' '..=b'~').contains(&byte))
    {
        return Err("holds a byte that is neither printable ASCII nor a line feed".into());
    }
    let mut file = object(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)?;
    let family = string(take(&mut file, "family")?)?;
    if name.strip_suffix(".json") != Some(&family) {
        return Err(format!("is of the family {family}"));
    }
    string(take(&mut file, "about")?)?;
    let Value::Array(stated) = take(&mut file, "cases")? else {
        return Err("`cases` is no array".into());
    };
    nothing_left(&file)?;
    for (at, case) in stated.into_iter().enumerate() {
        let case = read_case(&family, case).map_err(|fault| format!("case {at}: {fault}"))?;
        if !ids.insert(case.id.clone()) {
            return Err(format!("{} appears twice", case.id));
        }
        cases.push(case);
    }
    Ok(())
}

fn read_case(family: &str, case: Value) -> Result<Case, String> {
    if holds_null(&case) {
        return Err("holds null".into());
    }
    // An array is a text with a lone surrogate, and the contract holds it to that anywhere.
    let lone_surrogates = holds_array(&case)?;
    let mut case = object(case)?;
    let id = string(take(&mut case, "id")?)?;
    if !id
        .strip_prefix(family)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(is_name)
    {
        return Err(format!("{id} is no id of the family"));
    }
    let format = string(take(&mut case, "format")?)?;
    let options = case.remove("options").map_or(Ok(Map::new()), object)?;
    let asked = match (
        case.remove("input"),
        case.remove("octets"),
        case.remove("value"),
    ) {
        (None, Some(octets), None) => Asked::Octets(base16(&string(octets)?)?),
        (Some(text), None, None) => match text {
            Value::String(text) => Asked::Text(text),
            points if is_lone(&points) => Asked::LoneSurrogates(code_points(&points)),
            _ => return Err(format!("{id}: `input` is no text")),
        },
        (None, None, None) => Asked::Options,
        _ => {
            return Err(format!(
                "{id} asks two things, or a value, which this suite has none of"
            ));
        }
    };
    let answers = (case.remove("refused"), case.remove("accepted"));
    let answer = match (answers, &asked) {
        ((Some(refused), None), asked) => {
            let answer = read_refusal(refused).map_err(|fault| format!("{id}: {fault}"))?;
            if matches!(asked, Asked::Options) && !matches!(answer, Answer::Options) {
                return Err(format!(
                    "{id} reads nothing and refuses more than its options"
                ));
            }
            if !matches!(asked, Asked::Options) && matches!(answer, Answer::Options) {
                return Err(format!("{id} reads a text and refuses only its options"));
            }
            answer
        }
        ((None, Some(value)), Asked::Text(_) | Asked::Octets(_) | Asked::LoneSurrogates(_)) => {
            Answer::Accepted(value)
        }
        _ => return Err(format!("{id} states no answer, or too many")),
    };
    nothing_left(&case).map_err(|fault| format!("{id}: {fault}"))?;
    Ok(Case {
        id,
        format,
        options,
        asked,
        answer,
        lone_surrogates,
    })
}

/// Octets written as lower-case base16.
fn base16(text: &str) -> Result<Vec<u8>, String> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(format!(
            "`octets` holds {} and is no lower-case base16",
            byte as char
        )),
    };
    if text.len() % 2 != 0 {
        return Err("`octets` has an odd number of digits".into());
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| Ok((digit(pair[0])? << 4) | digit(pair[1])?))
        .collect()
}

/// The rows of the README's table of capabilities: a name in backquotes, then a number of cases.
fn capabilities(contract: &str) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    let mut lines = contract
        .lines()
        .skip_while(|line| *line != "## The capabilities");
    lines.next();
    for line in lines.take_while(|line| !line.starts_with("## ")) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let name = cells.get(1).and_then(|cell| cell.strip_prefix('`'));
        let count = cells.get(2).and_then(|cell| cell.parse().ok());
        if let (Some(name), Some(count)) = (name.and_then(|n| n.strip_suffix('`')), count) {
            found.insert(name.to_owned(), count);
        }
    }
    found
}

/// The cells of the rows of the tables under `## The limits`, each row's cells trimmed, with the
/// empty cell on either side of its bars left out.
fn limit_rows(contract: &str) -> Vec<Vec<String>> {
    let mut lines = contract.lines().skip_while(|line| *line != "## The limits");
    lines.next();
    lines
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            cells[1..cells.len() - 1]
                .iter()
                .map(|cell| (*cell).to_owned())
                .collect()
        })
        .collect()
}

fn unquoted(cell: &str) -> Option<String> {
    cell.strip_prefix('`')
        .and_then(|cell| cell.strip_suffix('`'))
        .map(str::to_owned)
}

fn number(cell: &str) -> Option<i64> {
    cell.replace(',', "").parse().ok()
}

/// The README's list of limits: the rows of four cells whose first is a name in backquotes.
fn limits(contract: &str) -> Vec<(String, String, i64)> {
    limit_rows(contract)
        .into_iter()
        .filter(|cells| cells.len() == 4)
        .filter_map(|cells| {
            Some((
                unquoted(&cells[0])?,
                unquoted(&cells[1])?,
                number(&cells[3])?,
            ))
        })
        .collect()
}

/// The README's table of ceilings: what it is of in backquotes, a default and a ceiling.
fn ceilings(contract: &str) -> Vec<(String, usize, usize)> {
    limit_rows(contract)
        .into_iter()
        .filter(|cells| cells.len() == 3)
        .filter_map(|cells| {
            Some((
                unquoted(&cells[0])?,
                usize::try_from(number(&cells[1])?).ok()?,
                usize::try_from(number(&cells[2])?).ok()?,
            ))
        })
        .collect()
}

fn read_refusal(refused: Value) -> Result<Answer, String> {
    let mut refused = object(refused)?;
    let answer = if let Some(reason) = refused.remove("reason") {
        let index = refused
            .remove("index")
            .map(|index| index.as_u64().ok_or("`index` is no index"))
            .transpose()?;
        let value = refused.remove("value");
        Answer::Reason(string(reason)?, index.map(|index| index as usize), value)
    } else if let Some(constraint) = refused.remove("constraint") {
        Answer::Constraint(string(constraint)?)
    } else if take(&mut refused, "options")? == Value::Bool(true) {
        Answer::Options
    } else {
        return Err("`options` is not true".into());
    };
    nothing_left(&refused)?;
    Ok(answer)
}

fn is_name(name: &str) -> bool {
    name.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn code_points(points: &Value) -> Vec<u64> {
    points
        .as_array()
        .map(|points| points.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

fn is_lone(points: &Value) -> bool {
    let Value::Array(points) = points else {
        return false;
    };
    let points: Option<Vec<u64>> = points.iter().map(Value::as_u64).collect();
    points.is_some_and(|points| {
        points.iter().all(|&point| point <= 0x10_FFFF)
            && points.iter().any(|point| (0xD800..0xE000).contains(point))
    })
}

/// Whether the value holds an array, which is a text of code points where it holds a lone
/// surrogate, and a fault where it holds none.
fn holds_array(value: &Value) -> Result<bool, String> {
    match value {
        Value::Array(_) if is_lone(value) => Ok(true),
        Value::Array(_) => Err("holds an array that is no text with a lone surrogate".into()),
        Value::Object(members) => {
            let mut found = false;
            for member in members.values() {
                found |= holds_array(member)?;
            }
            Ok(found)
        }
        _ => Ok(false),
    }
}

fn holds_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(values) => values.iter().any(holds_null),
        Value::Object(values) => values.values().any(holds_null),
        _ => false,
    }
}

fn take(object: &mut Map<String, Value>, key: &str) -> Result<Value, String> {
    object.remove(key).ok_or(format!("has no `{key}`"))
}

fn nothing_left(object: &Map<String, Value>) -> Result<(), String> {
    match object.keys().next() {
        Some(key) => Err(format!(
            "has the key `{key}`, which the contract does not name"
        )),
        None => Ok(()),
    }
}

fn object(value: Value) -> Result<Map<String, Value>, String> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(format!("{other} is no object")),
    }
}

fn string(value: Value) -> Result<String, String> {
    match value {
        Value::String(string) => Ok(string),
        other => Err(format!("{other} is no string")),
    }
}

/// The cases of one file, as a fault of the suite where the file breaks the contract.
pub fn read_one(path: &Path) -> Result<Vec<Case>, String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a name")
        .to_owned();
    let mut cases = Vec::new();
    read_file(&name, path, &mut BTreeSet::new(), &mut cases)?;
    Ok(cases)
}
