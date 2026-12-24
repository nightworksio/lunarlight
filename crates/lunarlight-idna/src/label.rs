//! A label as IDNA2008 (RFC 5890 to 5893) takes one: a U-label, the
//! A-label that writes one, and the Bidi rule a name's labels are held to.

use lunarlight_unicode::idna::{Bidi, Joining, Tables};

use crate::normal::is_nfc;
use crate::punycode;

/// What an A-label starts with, in either case (RFC 5890, section
/// 2.3.2.1).
pub const ACE: &str = "xn--";

/// ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER, which RFC 5892 takes in a
/// label only by their rules.
const ZWNJ: char = '\u{200c}';
const ZWJ: char = '\u{200d}';

/// The canonical combining class of a virama.
const VIRAMA: u8 = 9;

/// Whether `label` is a U-label (RFC 5891, section 5.4): not empty, no
/// hyphen at its start, its end or its third and fourth places, no
/// combining mark first, every character PVALID or taken by its rule, and
/// in Normalization Form C.
///
/// Its rules read the whole label for some characters, so a caller holds a
/// stranger's label to a length first, as DNS holds one to 63 bytes.
///
/// ```
/// use lunarlight_idna::u_label;
///
/// assert!(u_label(&"b\u{fc}cher".chars().collect::<Vec<_>>()));
/// assert!(!u_label(&"B\u{fc}cher".chars().collect::<Vec<_>>()));
/// ```
#[must_use]
pub fn u_label(label: &[char]) -> bool {
    let tables = Tables::get();
    let (Some(first), Some(last)) = (label.first(), label.last()) else {
        return false;
    };
    if *first == '-' || *last == '-' || hyphens_third_and_fourth(label) {
        return false;
    }
    if tables.is_mark(*first) {
        return false;
    }
    let holds = Holds::of(tables, label);
    let taken = (0..label.len()).all(|at| {
        label.get(at).is_some_and(|character| {
            tables.is_pvalid(*character) || contextual(tables, &holds, label, at, *character)
        })
    });
    taken && is_nfc(label)
}

/// Whether `label` holds a hyphen in its third place and its fourth, as
/// only a label in an encoding such as `xn--` may.
pub(crate) fn hyphens_third_and_fourth(label: &[char]) -> bool {
    label.get(2) == Some(&'-') && label.get(3) == Some(&'-')
}

/// The U-label the A-label `label` writes, where it writes one: its
/// Punycode, read in lower case as DNS reads it, is a U-label that holds a
/// character past ASCII and is written back as the same Punycode.
///
/// ```
/// use lunarlight_idna::a_label;
///
/// assert_eq!(a_label("XN--BCHER-KVA"), Some("b\u{fc}cher".chars().collect()));
/// assert_eq!(a_label("xn--abc-"), None);
/// ```
#[must_use]
pub fn a_label(label: &str) -> Option<Vec<char>> {
    let lower = label.to_ascii_lowercase();
    let encoded = lower.strip_prefix(ACE)?;
    let characters = punycode::decode(encoded)?;
    let written = punycode::encode(&characters)?;
    (written == encoded && !characters.iter().all(char::is_ascii) && u_label(&characters))
        .then_some(characters)
}

/// What the rules of a few characters ask of the whole label they are in,
/// read once for the label rather than once for each such character.
struct Holds {
    /// Whether it holds an Arabic-Indic digit, and an extended one.
    arabic_indic: bool,
    extended: bool,
    /// Whether it holds a character of Hiragana, Katakana or Han.
    kana: bool,
}

impl Holds {
    fn of(tables: &Tables, label: &[char]) -> Self {
        Self {
            arabic_indic: label.iter().any(|c| ('\u{660}'..='\u{669}').contains(c)),
            extended: label.iter().any(|c| ('\u{6f0}'..='\u{6f9}').contains(c)),
            kana: label.iter().any(|c| {
                ["Hiragana", "Katakana", "Han"]
                    .iter()
                    .any(|script| tables.script(*c, script))
            }),
        }
    }
}

/// Whether the character at `at` of `label`, which is not PVALID, is taken
/// by its rule (RFC 5892, appendix A).
fn contextual(tables: &Tables, holds: &Holds, label: &[char], at: usize, character: char) -> bool {
    let before = at.checked_sub(1).and_then(|at| label.get(at)).copied();
    let after = label.get(at.saturating_add(1)).copied();
    match character {
        ZWNJ | ZWJ => joiner(tables, label, at, character),
        '\u{b7}' => before == Some('l') && after == Some('l'),
        '\u{375}' => after.is_some_and(|after| tables.script(after, "Greek")),
        '\u{5f3}' | '\u{5f4}' => before.is_some_and(|before| tables.script(before, "Hebrew")),
        '\u{30fb}' => holds.kana,
        '\u{660}'..='\u{669}' => !holds.extended,
        '\u{6f0}'..='\u{6f9}' => !holds.arabic_indic,
        _ => false,
    }
}

/// Whether every ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER of `label` is
/// taken by its rule (RFC 5892, appendix A.1 and A.2), as UTS #46 checks
/// the joiners: what follows a virama, or a non-joiner between a character
/// that joins on its left and one that joins on its right.
pub(crate) fn joiners(label: &[char]) -> bool {
    let tables = Tables::get();
    label
        .iter()
        .enumerate()
        .filter(|(_, character)| matches!(**character, ZWNJ | ZWJ))
        .all(|(at, character)| joiner(tables, label, at, *character))
}

/// Whether the joiner `character` at `at` of `label` is taken by its rule.
fn joiner(tables: &Tables, label: &[char], at: usize, character: char) -> bool {
    let before = at.checked_sub(1).and_then(|at| label.get(at)).copied();
    let virama = before.is_some_and(|before| tables.class(before) == VIRAMA);
    virama || (character == ZWNJ && joins(tables, label, at))
}

/// Whether the ZERO WIDTH NON-JOINER at `at` is between a character that
/// joins on its left and one that joins on its right, with only
/// transparent ones between them.
fn joins(tables: &Tables, label: &[char], at: usize) -> bool {
    let joined = |characters: &mut dyn Iterator<Item = &char>, sides: [Joining; 2]| {
        characters
            .map(|character| tables.joining(*character))
            .find(|joining| *joining != Joining::Transparent)
            .is_some_and(|joining| sides.contains(&joining))
    };
    let before = label.get(..at).unwrap_or_default();
    let after = label.get(at.saturating_add(1)..).unwrap_or_default();
    joined(&mut before.iter().rev(), [Joining::Left, Joining::Dual])
        && joined(&mut after.iter(), [Joining::Right, Joining::Dual])
}

/// Whether the labels of a name meet RFC 5893: where any holds a
/// character written right to left or an Arabic digit, each label meets
/// the Bidi rule.
///
/// ```
/// use lunarlight_idna::bidi_domain;
///
/// let labels = |names: &[&str]| -> Vec<Vec<char>> {
///     names.iter().map(|name| name.chars().collect()).collect()
/// };
/// assert!(bidi_domain(&labels(&["abc1", "\u{5d0}1"])));
/// assert!(!bidi_domain(&labels(&["1abc", "\u{5d0}"])));
/// ```
#[must_use]
pub fn bidi_domain(labels: &[Vec<char>]) -> bool {
    let tables = Tables::get();
    !is_bidi(tables, labels) || labels.iter().all(|label| bidi_rule(tables, label))
}

/// Whether a name is one RFC 5893 holds to its rule: any of its labels
/// holds a character written right to left or an Arabic digit.
pub(crate) fn is_bidi(tables: &Tables, labels: &[Vec<char>]) -> bool {
    labels
        .iter()
        .flatten()
        .any(|character| matches!(tables.bidi(*character), Bidi::R | Bidi::Al | Bidi::An))
}

/// RFC 5893's Bidi rule (section 2): a label begins with a character
/// written left to right or right to left; one written right to left
/// holds no character written left to right, ends with one written right
/// to left or a digit, marks aside, and holds digits of one kind; one
/// written left to right holds none written right to left and ends with
/// one written left to right or a European digit, marks aside.
pub(crate) fn bidi_rule(tables: &Tables, label: &[char]) -> bool {
    let classes: Vec<Bidi> = label
        .iter()
        .map(|character| tables.bidi(*character))
        .collect();
    let end = classes.iter().rev().find(|class| **class != Bidi::Nsm);
    let neutral = |class: &Bidi| {
        matches!(
            class,
            Bidi::Es | Bidi::Cs | Bidi::Et | Bidi::On | Bidi::Bn | Bidi::Nsm
        )
    };
    match classes.first() {
        Some(Bidi::R | Bidi::Al) => {
            classes.iter().all(|class| {
                neutral(class) || matches!(class, Bidi::R | Bidi::Al | Bidi::An | Bidi::En)
            }) && matches!(end, Some(Bidi::R | Bidi::Al | Bidi::En | Bidi::An))
                && !(classes.contains(&Bidi::En) && classes.contains(&Bidi::An))
        }
        Some(Bidi::L) => {
            classes
                .iter()
                .all(|class| neutral(class) || matches!(class, Bidi::L | Bidi::En))
                && matches!(end, Some(Bidi::L | Bidi::En))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
