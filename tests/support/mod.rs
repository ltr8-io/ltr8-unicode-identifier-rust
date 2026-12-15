//! A second reading of the hub's data files, for the tests: it is written apart from
//! `examples/generate.rs` and shares no line with it. A property is read into one answer for each
//! code point, with the names that the files use.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const LAST: usize = 0x10FFFF;

/// The versions of the hub's `ucd/`, oldest first, as its directories name them.
pub const VERSIONS: [&str; 5] = ["15.0.0", "15.1.0", "16.0.0", "17.0.0", "18.0.0"];

/// The `ucd/` of the checkout of the hub that `scripts/fetch-references.sh` made, or of the one
/// that `LTR8_HUB_UNICODE_IDENTIFIER` names. One that is not there fails the test.
pub fn ucd() -> PathBuf {
    let root = std::env::var_os("LTR8_HUB_UNICODE_IDENTIFIER").map_or_else(
        || {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(".references/hubs/ltr8-unicode-identifier")
        },
        PathBuf::from,
    );
    let ucd = root.join("ucd");
    assert!(
        ucd.is_dir(),
        "{} is not there: run scripts/fetch-references.sh",
        ucd.display()
    );
    ucd
}

pub fn file(version: &str, name: &str) -> String {
    let path = ucd().join(version).join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.strip_prefix('\u{feff}')
        .map_or(text.clone(), str::to_owned)
}

/// A line of data: the code points it covers and its fields, trimmed, the comment gone.
pub fn rows(text: &str) -> Vec<(usize, usize, Vec<String>)> {
    let mut found = Vec::new();
    for line in text.lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let mut fields = data.split(';').map(|field| field.trim().to_owned());
        let range = fields.next().expect("a range");
        let (low, high) = match range.split_once("..") {
            Some((low, high)) => (low, high),
            None => (range.as_str(), range.as_str()),
        };
        let parse = |text: &str| usize::from_str_radix(text, 16).expect("a code point");
        found.push((parse(low), parse(high), fields.collect()));
    }
    found
}

/// The `@missing` lines, in the order of the file: a range and a value.
pub fn missing(text: &str) -> Vec<(usize, usize, String)> {
    text.lines()
        .filter_map(|line| line.strip_prefix("# @missing:"))
        .map(|rest| {
            let (range, value) = rest.split_once(';').expect("two fields");
            let range = range.trim();
            let (low, high) = range.split_once("..").expect("a range");
            let parse = |text: &str| usize::from_str_radix(text, 16).expect("a code point");
            (parse(low), parse(high), value.trim().to_owned())
        })
        .collect()
}

/// The code points that a file lists for a property, in the layout of `DerivedCoreProperties.txt`.
pub fn flagged(version: &str, name: &str, property: &str) -> Vec<bool> {
    let mut found = vec![false; LAST + 1];
    for (low, high, fields) in rows(&file(version, name)) {
        if fields.first().map(String::as_str) == Some(property) {
            found[low..=high].fill(true);
        }
    }
    found
}

/// The names of a property's values in `PropertyValueAliases.txt`: from each name it has to its
/// long name.
pub fn long_names(property: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in file("18.0.0", "PropertyValueAliases.txt").lines() {
        let data = line.split('#').next().unwrap_or("");
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        if fields.len() >= 3 && fields[0] == property {
            for name in &fields[1..] {
                found.insert((*name).to_owned(), fields[2].to_owned());
            }
        }
    }
    found
}

/// A long name as the library spells a variant: `Old_Italic` is `OldItalic`.
pub fn camel(long: &str) -> String {
    long.replace('_', "")
}

/// What a code point is called by the file that names it: a value for each code point.
pub fn valued(
    version: &str,
    name: &str,
    default: &str,
    names: &BTreeMap<String, String>,
) -> Vec<String> {
    let text = file(version, name);
    let mut found = vec![names[default].clone(); LAST + 1];
    for (low, high, value) in missing(&text) {
        found[low..=high].fill(names[&value].clone());
    }
    for (low, high, fields) in rows(&text) {
        found[low..=high].fill(names[&fields[0]].clone());
    }
    found
}

/// Every scalar value: the code points that a `char` is.
pub fn chars() -> impl Iterator<Item = (usize, char)> {
    (0..=LAST).filter_map(|cp| char::from_u32(cp as u32).map(|c| (cp, c)))
}

/// The scripts a file of `Script_Extensions` lists for each code point, as long names.
pub fn extensions(version: &str) -> BTreeMap<usize, Vec<String>> {
    let names = long_names("sc");
    let mut found = BTreeMap::new();
    for (low, high, fields) in rows(&file(version, "ScriptExtensions.txt")) {
        let mut set: Vec<String> = fields[0]
            .split_whitespace()
            .map(|name| names[name].clone())
            .collect();
        set.sort();
        for cp in low..=high {
            found.insert(cp, set.clone());
        }
    }
    found
}

/// What `confusables.txt` of a version maps each source to: a string of target code points.
pub fn confusables(version: &str) -> BTreeMap<char, String> {
    let mut found = BTreeMap::new();
    for line in file(version, "confusables.txt").lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let source = char::from_u32(u32::from_str_radix(fields[0], 16).unwrap()).unwrap();
        let target: String = fields[1]
            .split_whitespace()
            .map(|cp| char::from_u32(u32::from_str_radix(cp, 16).unwrap()).unwrap())
            .collect();
        assert!(
            found.insert(source, target).is_none(),
            "{source:?} is listed twice"
        );
    }
    found
}

/// A small generator of numbers, so that the random texts are the same on every host.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The values of the properties that the joiners' contexts read, for each code point, from the
/// files: category, joining type, combining class, script, and whether a vowel sign is dependent.
pub struct Joining {
    pub category: Vec<String>,
    pub joining: Vec<String>,
    pub class: Vec<u8>,
    pub script: Vec<String>,
    pub dependent: Vec<bool>,
}

pub fn joining() -> Joining {
    let category = valued(
        "18.0.0",
        "DerivedGeneralCategory.txt",
        "Cn",
        &long_names("gc"),
    );
    let types = long_names("jt");
    let mut joining: Vec<String> = category
        .iter()
        .map(|c| {
            let t = ["Nonspacing_Mark", "Enclosing_Mark", "Format"].contains(&c.as_str());
            types[if t { "T" } else { "U" }].clone()
        })
        .collect();
    for line in file("18.0.0", "ArabicShaping.txt").lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        joining[usize::from_str_radix(fields[0], 16).unwrap()] = types[fields[2]].clone();
    }
    let mut class = vec![0u8; LAST + 1];
    for (low, high, fields) in rows(&file("18.0.0", "DerivedCombiningClass.txt")) {
        class[low..=high].fill(fields[0].parse().unwrap());
    }
    let mut dependent = vec![false; LAST + 1];
    for (low, high, fields) in rows(&file("18.0.0", "IndicSyllabicCategory.txt")) {
        if fields[0] == "Vowel_Dependent" {
            dependent[low..=high].fill(true);
        }
    }
    Joining {
        category,
        joining,
        class,
        script: valued("18.0.0", "Scripts.txt", "Unknown", &long_names("sc")),
        dependent,
    }
}

/// `NFKC_CF` of each code point that the file maps to anything but itself: the target string.
pub fn nfkc_cf() -> BTreeMap<u32, String> {
    let mut found = BTreeMap::new();
    for (low, high, fields) in rows(&file("18.0.0", "DerivedNormalizationProps.txt")) {
        if fields.first().map(String::as_str) != Some("NFKC_CF") {
            continue;
        }
        let target: String = fields
            .get(1)
            .map(|targets| {
                targets
                    .split_whitespace()
                    .map(|cp| char::from_u32(u32::from_str_radix(cp, 16).unwrap()).unwrap())
                    .collect()
            })
            .unwrap_or_default();
        for cp in low..=high {
            found.insert(cp as u32, target.clone());
        }
    }
    found
}

/// `NormalizationTest.txt`, which `scripts/fetch-references.sh` fetches: a part number and the
/// five columns of each line, as strings.
pub fn normalization_test() -> Vec<(u8, [String; 5])> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(".references/unicode/18.0.0/NormalizationTest.txt");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "{} is not there: run scripts/fetch-references.sh",
            path.display()
        )
    });
    let mut part = 0;
    let mut found = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("@Part") {
            part = rest.split_whitespace().next().unwrap().parse().unwrap();
            continue;
        }
        let data = line.split('#').next().unwrap().trim();
        if data.is_empty() {
            continue;
        }
        let columns: Vec<String> = data
            .split(';')
            .take(5)
            .map(|column| {
                column
                    .split_whitespace()
                    .map(|cp| char::from_u32(u32::from_str_radix(cp, 16).unwrap()).unwrap())
                    .collect()
            })
            .collect();
        found.push((part, columns.try_into().unwrap()));
    }
    found
}
