//! Normalization Form C (UAX #15), for the characters a label may hold:
//! every composite taken apart, its marks put in canonical order, and put
//! together again.
//!
//! The tables hold each canonical composition whose composite or both of
//! whose parts a label may hold, which is every one NFC makes of a label's
//! characters. A Hangul syllable is composed and taken apart by arithmetic,
//! as Unicode writes it (section 3.12), rather than by the tables.

use crate::table::Tables;

/// The first Hangul syllable, and the first leading consonant, vowel and
/// trailing consonant of the conjoining jamo.
const S_BASE: u32 = 0xac00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11a7;
/// How many of each there are, and how many syllables one leading
/// consonant starts.
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = 588;
const S_COUNT: u32 = 11_172;

/// `text` in Normalization Form C.
///
/// ```
/// use lunarlight_idna::nfc;
///
/// let written: Vec<char> = "bu\u{308}cher".chars().collect();
/// assert_eq!(nfc(&written), "b\u{fc}cher".chars().collect::<Vec<_>>());
/// ```
#[must_use]
pub fn nfc(text: &[char]) -> Vec<char> {
    let tables = Tables::get();
    composed(tables, &ordered(tables, decomposed(tables, text)))
}

/// Whether `text` is in Normalization Form C: written as NFC writes it.
///
/// ```
/// use lunarlight_idna::is_nfc;
///
/// assert!(is_nfc(&"b\u{fc}cher".chars().collect::<Vec<_>>()));
/// assert!(!is_nfc(&"bu\u{308}cher".chars().collect::<Vec<_>>()));
/// ```
#[must_use]
pub fn is_nfc(text: &[char]) -> bool {
    nfc(text) == text
}

/// `text` with every composite taken apart, each part in turn.
fn decomposed(tables: &Tables, text: &[char]) -> Vec<char> {
    let mut decomposed = Vec::with_capacity(text.len());
    for character in text {
        if let Some(jamo) = syllable(*character) {
            decomposed.extend(jamo.into_iter().flatten());
            continue;
        }
        let mut pending = vec![*character];
        while let Some(next) = pending.pop() {
            match tables.decomposed.get(&next) {
                Some((first, second)) => pending.extend([*second, *first]),
                None => decomposed.push(next),
            }
        }
    }
    decomposed
}

/// The jamo a Hangul syllable is written with: a leading consonant, a
/// vowel and, where it has one, a trailing consonant.
fn syllable(character: char) -> Option<[Option<char>; 3]> {
    let index = u32::from(character).checked_sub(S_BASE)?;
    if index >= S_COUNT {
        return None;
    }
    let jamo = |base: u32, offset: Option<u32>| {
        offset
            .and_then(|offset| base.checked_add(offset))
            .and_then(char::from_u32)
    };
    let trailing = index.checked_rem(T_COUNT).filter(|trailing| *trailing > 0);
    Some([
        jamo(L_BASE, index.checked_div(N_COUNT)),
        jamo(
            V_BASE,
            index
                .checked_rem(N_COUNT)
                .and_then(|rest| rest.checked_div(T_COUNT)),
        ),
        jamo(T_BASE, trailing),
    ])
}

/// `text` with each run of marks in canonical order: by their combining
/// classes, those of one class in the order they were written. A stable
/// sort does it in time that grows no faster than the run, however long a
/// stranger writes it.
fn ordered(tables: &Tables, mut text: Vec<char>) -> Vec<char> {
    let mut start = 0;
    while start < text.len() {
        let run = text
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(|character| tables.class(**character) != 0)
            .count();
        if let Some(marks) = text.get_mut(start..start.saturating_add(run)) {
            marks.sort_by_cached_key(|character| tables.class(*character));
        }
        start = start.saturating_add(run.max(1));
    }
    text
}

/// `decomposed`, in canonical order, put together as NFC puts it.
fn composed(tables: &Tables, decomposed: &[char]) -> Vec<char> {
    let mut output: Vec<char> = Vec::with_capacity(decomposed.len());
    let mut starter: Option<usize> = None;
    let mut last: u16 = 0;
    for character in decomposed {
        let class = u16::from(tables.class(*character));
        // Two jamo or a syllable and a jamo compose only side by side.
        let beside = starter.is_some_and(|at| at.saturating_add(1) == output.len());
        if let Some(at) = starter
            && let Some(starting) = output.get_mut(at)
        {
            if let Some(composite) = beside.then(|| hangul(*starting, *character)).flatten() {
                *starting = composite;
                continue;
            }
            if (last < class || last == 0)
                && let Some(composite) = tables.composed.get(&(*starting, *character))
            {
                *starting = *composite;
                continue;
            }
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

/// The Hangul syllable `first` and `second` make: a leading consonant and
/// a vowel, or a syllable without a trailing consonant and one.
fn hangul(first: char, second: char) -> Option<char> {
    let (first, second) = (u32::from(first), u32::from(second));
    let leading = first.checked_sub(L_BASE).filter(|at| *at < L_COUNT);
    let vowel = second.checked_sub(V_BASE).filter(|at| *at < V_COUNT);
    if let (Some(leading), Some(vowel)) = (leading, vowel) {
        let index = leading
            .checked_mul(N_COUNT)?
            .checked_add(vowel.checked_mul(T_COUNT)?)?;
        return char::from_u32(S_BASE.checked_add(index)?);
    }
    let index = first.checked_sub(S_BASE).filter(|at| *at < S_COUNT)?;
    let trailing = second
        .checked_sub(T_BASE)
        .filter(|at| *at > 0 && *at < T_COUNT)?;
    if index.checked_rem(T_COUNT)? != 0 {
        return None;
    }
    char::from_u32(first.checked_add(trailing)?)
}

#[cfg(test)]
mod tests;
