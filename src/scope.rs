//! A set of names that reports a look-alike of one it holds.

use alloc::collections::BTreeMap;
use alloc::string::String;

use crate::unicode::Unicode;

/// Two names whose skeletons are the same.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Collision {
    /// The name that the set kept.
    pub first: String,
    /// The name that was added, and is another text.
    pub second: String,
}

/// A set of names that keeps the first name added of each skeleton, and tells where a later name
/// looks like one it kept.
///
/// It keeps each name once, with its skeleton, so it holds as much as the names it was given.
#[derive(Clone, Debug)]
pub struct ConfusableScope {
    unicode: Unicode,
    kept: BTreeMap<String, String>,
}

impl ConfusableScope {
    pub(crate) fn new(unicode: Unicode) -> Self {
        ConfusableScope {
            unicode,
            kept: BTreeMap::new(),
        }
    }

    /// Adds a name. Where a name with the same skeleton is kept already and is another text, the
    /// answer is that name and the one added, and the one added is not kept. A repeat of the name
    /// kept answers nothing.
    pub fn add(&mut self, name: &str) -> Option<Collision> {
        let skeleton = self.unicode.skeleton(name);
        match self.kept.get(&skeleton) {
            Some(first) if first == name => None,
            Some(first) => Some(Collision {
                first: first.clone(),
                second: String::from(name),
            }),
            None => {
                self.kept.insert(skeleton, String::from(name));
                None
            }
        }
    }

    /// The name that is kept and that the name looks like, where it is another text. Nothing is
    /// added.
    #[must_use]
    pub fn look_alike(&self, name: &str) -> Option<&str> {
        self.kept
            .get(&self.unicode.skeleton(name))
            .map(String::as_str)
            .filter(|first| *first != name)
    }

    /// The number of names kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// Whether no name is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}
