//! Where a U+200C or a U+200D is permitted: UTS #39 section 3.1.1.1.
//!
//! Each context is a pattern over the characters beside the joiner, and is read by walking away
//! from the joiner and stopping at the first character that no pattern could pass: no walk crosses
//! another joiner, so the walks of the joiners of a text cover each character a bounded number of
//! times and a text costs time in line with its length.

use crate::properties::{self, ZWJ, ZWNJ};
use crate::tables::{GeneralCategory, JoiningType, Script};

/// Whether the U+200C or U+200D that starts at the byte `index` of `text` stands where UTS #39
/// section 3.1.1.1 permits it.
///
/// The three contexts, in the section's terms, with the sequence that each matches required to be
/// of one script, Common and Inherited aside:
///
/// - **A1**, for U+200C: `$LJ $T* ZWNJ $T* $RJ`. UTS #39 took the second `$T*` out at 18.0, and
///   the library holds the older rule at every version until the hub says otherwise.
/// - **A2**, for U+200C: `$L $M* $V $M₁* ZWNJ $M₁* $L`.
/// - **B**, for U+200D: `$L $M* $V $M₁* ZWJ (?!$D)`. The end of the text satisfies the last part.
///
/// `$LJ` is a joining type of Dual or Left, `$RJ` one of Dual or Right and `$T` Transparent. `$L` is
/// a letter, `$M` a nonspacing mark, `$M₁` one whose combining class is not 0, `$V` any character
/// of the class Virama, and `$D` a `Vowel_Dependent` character. The text is in NFC, which is the
/// caller's to see to. Any other character at the index is not permitted, whatever stands around
/// it.
///
/// # Panics
///
/// Where `index` is not the start of a character of `text`, which includes an index at its end.
#[must_use]
pub fn joiner_permitted(text: &str, index: usize) -> bool {
    assert!(
        index < text.len() && text.is_char_boundary(index),
        "the index {index} is no character of the text"
    );
    let joiner = text[index..].chars().next().expect("a character");
    let before = &text[..index];
    let after = &text[index + joiner.len_utf8()..];
    match joiner {
        ZWNJ => connects(before, after) || conjunct(before, after, joiner),
        ZWJ => conjunct(before, after, joiner),
        _ => false,
    }
}

/// A1: a cursive connection that the joiner breaks.
fn connects(before: &str, after: &str) -> bool {
    let mut left = before
        .char_indices()
        .rev()
        .skip_while(|&(_, c)| is_transparent(c));
    let Some((at, c)) = left.next() else {
        return false;
    };
    if !matches!(
        properties::joining_type(c),
        JoiningType::DualJoining | JoiningType::LeftJoining
    ) {
        return false;
    }
    let mut right = after.char_indices().skip_while(|&(_, c)| is_transparent(c));
    let Some((to, c)) = right.next() else {
        return false;
    };
    if !matches!(
        properties::joining_type(c),
        JoiningType::DualJoining | JoiningType::RightJoining
    ) {
        return false;
    }
    one_script(
        before[at..]
            .chars()
            .chain(core::iter::once(ZWNJ))
            .chain(after[..to + c.len_utf8()].chars()),
    )
}

/// A2 and B: a conjunct, the letter and virama before the joiner and, for U+200C, a letter after
/// it, or, for U+200D, no dependent vowel.
fn conjunct(before: &str, after: &str, joiner: char) -> bool {
    // The marks right before the joiner that have a class: the virama is one of them or the
    // character before them.
    let mut run = before.len();
    for (at, c) in before.char_indices().rev() {
        if !is_marked(c) {
            break;
        }
        run = at;
    }
    // The end of the sequence, and whether the part after the joiner holds.
    let end = if joiner == ZWNJ {
        let mut tail = after.char_indices().skip_while(|&(_, c)| is_marked(c));
        match tail.next() {
            Some((to, c)) if is_letter(c) => to + c.len_utf8(),
            _ => return false,
        }
    } else {
        if after
            .chars()
            .next()
            .is_some_and(properties::is_vowel_dependent)
        {
            return false;
        }
        0
    };
    let tail = &after[..end];
    // Each place the virama can stand has a letter before the marks that come before it. The marks
    // before a virama inside the run are the same marks for each of those places, so the walk is
    // made once for them and once for a virama that stands right before the run.
    let in_run = before[run..].chars().any(properties::is_virama);
    if in_run && lettered(&before[..run]).is_some_and(|at| span(before, at, joiner, tail)) {
        return true;
    }
    let outside = before[..run]
        .chars()
        .next_back()
        .filter(|&c| properties::is_virama(c));
    match outside {
        Some(c) => {
            let upto = run - c.len_utf8();
            lettered(&before[..upto]).is_some_and(|at| span(before, at, joiner, tail))
        }
        None => false,
    }
}

/// The start of the letter that stands before the nonspacing marks that end `text`, if one does.
fn lettered(text: &str) -> Option<usize> {
    for (at, c) in text.char_indices().rev() {
        if is_nonspacing(c) {
            continue;
        }
        return is_letter(c).then_some(at);
    }
    None
}

/// Whether the characters from `from` in `before`, the joiner and `tail` are of one script.
fn span(before: &str, from: usize, joiner: char, tail: &str) -> bool {
    one_script(
        before[from..]
            .chars()
            .chain(core::iter::once(joiner))
            .chain(tail.chars()),
    )
}

/// Whether the characters are of one script, Common and Inherited characters aside.
fn one_script(chars: impl Iterator<Item = char>) -> bool {
    let mut found: Option<Script> = None;
    for c in chars {
        let script = Script::of(c);
        if script == Script::Common || script == Script::Inherited {
            continue;
        }
        match found {
            None => found = Some(script),
            Some(first) if first != script => return false,
            Some(_) => {}
        }
    }
    true
}

fn is_transparent(c: char) -> bool {
    properties::joining_type(c) == JoiningType::Transparent
}

fn is_nonspacing(c: char) -> bool {
    properties::general_category(c) == GeneralCategory::NonspacingMark
}

/// `$M₁`: a nonspacing mark whose combining class is not 0.
fn is_marked(c: char) -> bool {
    is_nonspacing(c) && properties::combining_class(c) != 0
}

fn is_letter(c: char) -> bool {
    matches!(
        properties::general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
    )
}
