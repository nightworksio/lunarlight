//! `hostname` and `idn-hostname`: a host name as RFC 1123 writes it, its
//! A-labels among them, and one in any script as IDNA2008 (RFC 5890 to
//! 5893) writes it.

use lunarlight_http::HostName;
use lunarlight_http::host::{MOST_BYTES, MOST_LABEL_BYTES};

use super::punycode;
use super::table::{Bidi, Joining, Tables};

/// What an A-label starts with, in either case (RFC 5890, section 2.3.2.1).
const ACE: &str = "xn--";

/// ZERO WIDTH NON-JOINER and ZERO WIDTH JOINER, which RFC 5892 takes in a
/// label only by their rules.
const ZWNJ: char = '\u{200c}';
const ZWJ: char = '\u{200d}';

/// What RFC 3490 reads as a dot between labels besides `.` itself: the
/// ideographic full stop and its fullwidth and halfwidth forms.
const DOTS: [char; 4] = ['.', '\u{3002}', '\u{ff0e}', '\u{ff61}'];

/// The canonical combining class of a virama.
const VIRAMA: u8 = 9;

/// `hostname`: RFC 1123's grammar (section 2.1), as `http`'s [`HostName`]
/// reads it, without the root's dot, each label that starts with `xn--` an
/// A-label, and, where a label is written right to left, every label held
/// to RFC 5893's Bidi rule.
pub(crate) fn hostname(text: &str) -> bool {
    let Ok(name) = HostName::new(text) else {
        return false;
    };
    if name.is_rooted() {
        return false;
    }
    let mut labels = Vec::new();
    for label in name.labels() {
        if label
            .get(..ACE.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(ACE))
        {
            match a_label(label) {
                Some(characters) => labels.push(characters),
                None => return false,
            }
        } else {
            labels.push(label.chars().collect());
        }
    }
    bidi_domain(&labels)
}

/// `idn-hostname`: labels parted by a dot or a full stop RFC 3490 reads as
/// one, each a U-label or written in ASCII, and the whole a host name once
/// each U-label is written as its A-label, within the lengths DNS takes.
///
/// A label's A-label is at least as long as it is in characters, so a text
/// of more characters than a name holds, or a label of more than a label
/// holds, is refused before any label is read, and reading one never takes
/// more than the few characters DNS takes.
pub(crate) fn idn_hostname(text: &str) -> bool {
    if text.chars().nth(MOST_BYTES).is_some() {
        return false;
    }
    let mut written = Vec::new();
    for label in text.split(DOTS) {
        if label.is_ascii() {
            written.push(label.to_owned());
            continue;
        }
        let characters: Vec<char> = label.chars().collect();
        if characters.len() > MOST_LABEL_BYTES || !u_label(&characters) {
            return false;
        }
        match punycode::encode(&characters) {
            Some(encoded) => written.push(format!("{ACE}{encoded}")),
            None => return false,
        }
    }
    hostname(&written.join("."))
}

/// The domain of a mailbox with SMTPUTF8 (RFC 6531, section 3.3): each
/// label past ASCII a U-label whose A-label DNS takes, and, where a label
/// is written right to left, every label held to the Bidi rule. Its ASCII
/// labels are SMTP's, which the caller reads.
pub(crate) fn idn_domain(domain: &str) -> bool {
    let mut labels = Vec::new();
    for label in domain.split('.') {
        let characters: Vec<char> = label.chars().collect();
        if !label.is_ascii() {
            // A label longer than DNS takes is refused before it is read.
            let encoded = (characters.len() <= MOST_LABEL_BYTES && u_label(&characters))
                .then(|| punycode::encode(&characters))
                .flatten();
            if encoded
                .is_none_or(|encoded| ACE.len().saturating_add(encoded.len()) > MOST_LABEL_BYTES)
            {
                return false;
            }
        }
        labels.push(characters);
    }
    bidi_domain(&labels)
}

/// The U-label the A-label `label` writes, where it writes one: its
/// Punycode, read in lower case as DNS reads it, is a U-label that holds a
/// character past ASCII and is written back as the same Punycode.
fn a_label(label: &str) -> Option<Vec<char>> {
    let lower = label.to_ascii_lowercase();
    let encoded = lower.get(ACE.len()..)?;
    let characters = punycode::decode(encoded)?;
    let written = punycode::encode(&characters)?;
    (written == encoded && !characters.iter().all(char::is_ascii) && u_label(&characters))
        .then_some(characters)
}

/// Whether `label` is a U-label (RFC 5891, section 5.4): not empty, no
/// hyphen at its start, its end or its third and fourth places, no
/// combining mark first, every character PVALID or taken by its rule, and
/// in Normalization Form C.
pub(crate) fn u_label(label: &[char]) -> bool {
    let tables = Tables::get();
    let (Some(first), Some(last)) = (label.first(), label.last()) else {
        return false;
    };
    if *first == '-' || *last == '-' || (label.get(2) == Some(&'-') && label.get(3) == Some(&'-')) {
        return false;
    }
    if tables.marks.contains(*first) {
        return false;
    }
    let holds = Holds::of(tables, label);
    let taken = (0..label.len()).all(|at| {
        label.get(at).is_some_and(|character| {
            tables.pvalid.contains(*character) || contextual(tables, &holds, label, at, *character)
        })
    });
    taken && normalized(tables, label)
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
        ZWNJ => {
            before.is_some_and(|before| tables.class(before) == VIRAMA) || joins(tables, label, at)
        }
        ZWJ => before.is_some_and(|before| tables.class(before) == VIRAMA),
        '\u{b7}' => before == Some('l') && after == Some('l'),
        '\u{375}' => after.is_some_and(|after| tables.script(after, "Greek")),
        '\u{5f3}' | '\u{5f4}' => before.is_some_and(|before| tables.script(before, "Hebrew")),
        '\u{30fb}' => holds.kana,
        '\u{660}'..='\u{669}' => !holds.extended,
        '\u{6f0}'..='\u{6f9}' => !holds.arabic_indic,
        _ => false,
    }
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

/// Whether `label` is in Normalization Form C: written as NFC writes it,
/// every composite taken apart, its marks in canonical order and put
/// together again. A Hangul syllable, which Unicode composes by arithmetic
/// rather than by its tables, is left whole: the jamo it is written with
/// are none of them PVALID, so a label that holds one is refused first.
fn normalized(tables: &Tables, label: &[char]) -> bool {
    let mut decomposed = Vec::with_capacity(label.len());
    for character in label {
        let mut pending = vec![*character];
        while let Some(next) = pending.pop() {
            match tables.decomposed.get(&next) {
                Some((first, second)) => pending.extend([*second, *first]),
                None => decomposed.push(next),
            }
        }
    }
    for end in 1..decomposed.len() {
        let mut at = end;
        while let Some(previous) = at.checked_sub(1) {
            let (Some(before), Some(here)) = (decomposed.get(previous), decomposed.get(at)) else {
                break;
            };
            let class = tables.class(*here);
            if class == 0 || tables.class(*before) <= class {
                break;
            }
            decomposed.swap(previous, at);
            at = previous;
        }
    }
    composed(tables, &decomposed) == label
}

/// `decomposed`, in canonical order, put together as NFC puts it.
fn composed(tables: &Tables, decomposed: &[char]) -> Vec<char> {
    let mut output: Vec<char> = Vec::with_capacity(decomposed.len());
    let mut starter: Option<usize> = None;
    let mut last: u16 = 0;
    for character in decomposed {
        let class = u16::from(tables.class(*character));
        if let Some(at) = starter
            && (last < class || last == 0)
            && let Some(starting) = output.get_mut(at)
            && let Some(composite) = tables.composed.get(&(*starting, *character))
        {
            *starting = *composite;
            continue;
        }
        if class == 0 {
            starter = Some(output.len());
        } else if starter.is_none() {
            // A mark before any starter composes with nothing.
            last = 256;
            output.push(*character);
            continue;
        }
        last = class;
        output.push(*character);
    }
    output
}

/// Whether the labels of a name meet RFC 5893: where any holds a
/// character written right to left or an Arabic digit, each label meets
/// the Bidi rule.
fn bidi_domain(labels: &[Vec<char>]) -> bool {
    let tables = Tables::get();
    let bidi = labels
        .iter()
        .flatten()
        .any(|character| matches!(tables.bidi(*character), Bidi::R | Bidi::Al | Bidi::An));
    !bidi || labels.iter().all(|label| bidi_rule(tables, label))
}

/// RFC 5893's Bidi rule (section 2): a label begins with a character
/// written left to right or right to left; one written right to left
/// holds no character written left to right, ends with one written right
/// to left or a digit, marks aside, and holds digits of one kind; one
/// written left to right holds none written right to left and ends with
/// one written left to right or a European digit, marks aside.
fn bidi_rule(tables: &Tables, label: &[char]) -> bool {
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
