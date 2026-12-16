//! What the crate promises of its types: they are plain data where they can be, `Send` and `Sync`,
//! unwind safely; its enums may grow; its one dependency is `unicode-normalization` with the
//! `tinyvec` that it brings, and it holds no `unsafe`.

use std::collections::BTreeSet;
use std::panic::{RefUnwindSafe, UnwindSafe};

use ltr8_unicode_identifier::{
    Base, BidiClass, Collision, ConfusableScope, Constraint, GeneralCategory, IdentifierParser,
    IdentifierParserBuilder, IdentifierParserError, IdentifierProfile, IdentifierProfileBuilder,
    IncoherentProfile, JoiningType, Normalization, ParseScriptError, ParseVersionError,
    ParserBuildError, RestrictionLevel, Rule, Script, Unicode, UnicodeVersion, Violation,
};

fn plain<
    T: Clone
        + Eq
        + core::hash::Hash
        + core::fmt::Debug
        + Send
        + Sync
        + Unpin
        + UnwindSafe
        + RefUnwindSafe,
>() {
}
fn copied<T: Copy + plain_bound::Plain>() {}

mod plain_bound {
    pub trait Plain {}
    impl<T: Clone + Eq + core::hash::Hash + core::fmt::Debug + Send + Sync> Plain for T {}
}

#[test]
fn each_type_is_plain_data() {
    plain::<IdentifierProfile>();
    plain::<IdentifierParser>();
    plain::<IncoherentProfile>();
    plain::<IdentifierParserError>();
    plain::<Violation>();
    plain::<Collision>();
    copied::<Base>();
    copied::<Normalization>();
    copied::<Rule>();
    copied::<Constraint>();
    copied::<RestrictionLevel>();
    copied::<UnicodeVersion>();
    copied::<Unicode>();
    copied::<Script>();
    copied::<GeneralCategory>();
    copied::<BidiClass>();
    copied::<JoiningType>();
    copied::<ParserBuildError>();
    copied::<ParseScriptError>();
    copied::<ParseVersionError>();
    // The builders and the scope are for one thread at a time, and may move between them.
    fn sendable<T: Clone + core::fmt::Debug + Send + Sync + UnwindSafe>() {}
    sendable::<IdentifierProfileBuilder>();
    sendable::<IdentifierParserBuilder>();
    sendable::<ConfusableScope>();
}

#[test]
fn the_levels_are_ordered_from_the_tightest() {
    let all = RestrictionLevel::ALL;
    assert!(all.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(all.len(), 6);
    assert!(UnicodeVersion::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(UnicodeVersion::ALL.len(), 5);
    // Each script has a name of its own, and its name reads back as it.
    let mut seen = BTreeSet::new();
    for cp in (0..0x30000u32).filter_map(char::from_u32) {
        let script = Script::of(cp);
        if seen.insert(script) {
            assert_eq!(script.name().parse::<Script>().unwrap(), script);
        }
    }
    assert!(seen.len() > 100, "{}", seen.len());
}

/// A `match` outside the crate must have a case for what a later version may add. This holds the
/// types in which that is the case: a function that matches each without one does not compile,
/// which the doctests of the library show, and here the wildcard is what is allowed.
#[test]
fn the_enums_that_may_grow_are_non_exhaustive() {
    let matched = |rule: Rule| match rule {
        Rule::Empty => 0,
        _ => 1,
    };
    assert_eq!((matched(Rule::Empty), matched(Rule::MedialAtEnd)), (0, 1));
    // The doctests of `src/lib.rs` hold a `compile_fail` for each, which `cargo test --doc` runs.
    let doctests =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    assert_eq!(doctests.matches("```compile_fail,E").count(), 11);
    // Beside each is a doctest that compiles, with the same import, so that it fails on
    // exhaustiveness alone.
    assert_eq!(
        doctests
            .matches("//! ```\n//! use ltr8_unicode_identifier::")
            .count(),
        11
    );
    assert_eq!(twins(&doctests, "//! "), 8);
    // And the four enums that the generator writes hold one each.
    let tables =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/tables.rs")).unwrap();
    assert_eq!(tables.matches("/// ```compile_fail,E0004").count(), 4);
    assert_eq!(
        tables
            .matches("/// ```\n/// use ltr8_unicode_identifier::")
            .count(),
        4
    );
}

#[test]
fn the_version_asked_of_the_library_is_the_one_of_the_tables() {
    assert_eq!(Unicode::latest().version(), UnicodeVersion::V18_0);
    assert_eq!(Unicode::latest(), Unicode::of(UnicodeVersion::V18_0));
    assert_eq!(UnicodeVersion::V15_1.to_string(), "15.1");
    assert_eq!(
        "15.1".parse::<UnicodeVersion>().unwrap(),
        UnicodeVersion::V15_1
    );
}

/// The names of the normal dependencies of a lock, which `cargo` writes in a form that is read here
/// without a parser: a `[[package]]` block, a name, and a `dependencies` list of names.
fn lock_packages(lock: &str) -> Vec<(String, Vec<String>)> {
    lock.split("[[package]]")
        .skip(1)
        .map(|block| {
            let name = block
                .lines()
                .find_map(|line| line.strip_prefix("name = \""))
                .and_then(|rest| rest.strip_suffix('"'))
                .expect("a name")
                .to_owned();
            let mut dependencies = Vec::new();
            let mut inside = false;
            for line in block.lines() {
                if line == "dependencies = [" {
                    inside = true;
                } else if inside && line == "]" {
                    inside = false;
                } else if inside {
                    let name = line.trim().trim_end_matches(',').trim_matches('"');
                    dependencies.push(name.split(' ').next().unwrap().to_owned());
                }
            }
            (name, dependencies)
        })
        .collect()
}

/// The manifest names `ltr8-unicode-units`, of the family, and `unicode-normalization`, and nothing
/// else as a dependency of the library, the lock holds them, the second with its own `tinyvec`, and
/// the dev-dependencies' packages, and the library holds the line that forbids `unsafe`.
#[test]
fn the_crate_depends_on_the_family_and_unicode_normalization_alone_and_holds_no_unsafe() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let mut table = String::new();
    let mut normal = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            table = line.to_owned();
            // A table that names dependencies in any form is refused but the two plain ones.
            assert!(
                !table.contains("dependencies")
                    || table == "[dependencies]"
                    || table == "[dev-dependencies]",
                "a table of dependencies: {table}"
            );
        } else if table == "[dependencies]" && !line.is_empty() && !line.starts_with('#') {
            normal.push(line.to_owned());
        }
        assert!(
            !line.starts_with("dependencies"),
            "a key of dependencies: {line}"
        );
    }
    assert_eq!(
        normal,
        [
            "ltr8-unicode-units = \"1.0\"",
            "unicode-normalization = { version = \"0.1.26\", default-features = false }"
        ]
    );
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock")).unwrap();
    let packages = lock_packages(&lock);
    let find = |name: &str| {
        packages
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name}"))
    };
    // The crate's own list is its one dependency and the one of its tests, `serde_json`, whose
    // tree the lock holds as well. What the library reaches without the tests is the first alone.
    let own = &find("ltr8-unicode-identifier").1;
    assert_eq!(
        own,
        &["ltr8-unicode-units", "serde_json", "unicode-normalization"]
    );
    let reached = |root: &str| {
        let mut seen = BTreeSet::new();
        let mut stack = vec![root.to_owned()];
        while let Some(name) = stack.pop() {
            if seen.insert(name.clone()) {
                stack.extend(find(&name).1.iter().cloned());
            }
        }
        seen
    };
    // ltr8-unicode-units has none.
    assert!(find("ltr8-unicode-units").1.is_empty());
    // `tinyvec` has no dependency of its own in its newest versions, and the oldest that the
    // lowest-version run takes holds `tinyvec_macros`, which is its own.
    let tree = reached("unicode-normalization");
    let allowed = BTreeSet::from(["tinyvec", "tinyvec_macros", "unicode-normalization"]);
    assert!(
        tree.iter().all(|name| allowed.contains(name.as_str())),
        "{tree:?}"
    );
    assert!(tree.contains("tinyvec"), "{tree:?}");
    // The lock has no package that neither tree needs.
    let mut all = reached("unicode-normalization");
    all.extend(reached("ltr8-unicode-units"));
    all.extend(reached("serde_json"));
    all.insert("ltr8-unicode-identifier".to_owned());
    assert_eq!(
        all,
        packages
            .iter()
            .map(|(n, _)| n.clone())
            .collect::<BTreeSet<_>>()
    );
    // The packages that the library's own build reaches are those of the first tree alone, so a
    // new dependency of the library is a change of this test.
    let lib = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    assert!(lib.lines().any(|line| line == "#![forbid(unsafe_code)]"));
    assert!(lib.lines().any(|line| line == "#![no_std]"));
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            let code = line.split("//").next().unwrap().replace("unsafe_code", "");
            assert!(!code.contains("unsafe"), "{}: {line}", path.display());
        }
    }
}

/// The version of Unicode of the library's tables is that of the library it normalizes with.
#[test]
fn the_normalization_is_of_the_version_of_the_tables() {
    assert_eq!(Unicode::latest().version().to_string(), "18.0");
    assert_eq!(
        unicode_normalization::UNICODE_VERSION,
        (18, 0, 0),
        "the dependency of the lock is of the version of the tables"
    );
    let generated =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/tables.rs")).unwrap();
    assert!(generated.contains("pub(crate) const UNICODE_VERSION: (u8, u8, u8) = (18, 0, 0);"));
}

/// Each `compile_fail,E0004` doctest is the same code as the one before it, which compiles, but
/// for its fence and the wildcard arm. It can then fail on exhaustiveness alone: a misspelt name
/// would fail the twin too. Answers how many pairs hold.
fn twins(source: &str, prefix: &str) -> usize {
    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    let mut open: Option<(String, Vec<String>)> = None;
    for line in source.lines() {
        let Some(line) = line.trim_start().strip_prefix(prefix.trim_end()) else {
            continue;
        };
        let line = line.strip_prefix(' ').unwrap_or(line);
        if let Some(fence) = line.strip_prefix("```") {
            match open.take() {
                Some(block) => blocks.push(block),
                None => open = Some((fence.to_string(), Vec::new())),
            }
        } else if let Some((_, body)) = open.as_mut() {
            body.push(line.to_string());
        }
    }
    let mut pairs = 0;
    for at in 1..blocks.len() {
        if blocks[at].0 != "compile_fail,E0004" {
            continue;
        }
        let before = &blocks[at - 1];
        assert_eq!(before.0, "", "a doctest that compiles comes first");
        let without: Vec<&String> = before
            .1
            .iter()
            .filter(|line| !line.trim_start().starts_with("_ =>"))
            .collect();
        assert_eq!(
            without,
            blocks[at].1.iter().collect::<Vec<_>>(),
            "the same code, but for the wildcard arm"
        );
        assert!(before.1.len() == blocks[at].1.len() + 1, "one wildcard arm");
        pairs += 1;
    }
    pairs
}
