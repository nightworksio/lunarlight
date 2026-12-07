//! A GitLab pattern, as Ruby's `File.fnmatch` reads it with `FNM_PATHNAME`
//! and `FNM_DOTMATCH`, written as the glob that matches the same paths.
//!
//! The two agree on most of it: `*` and `?` stay within a segment, `**/`
//! at the start of a segment is any number of directories, `\` escapes,
//! and a leading `.` is a character like any other. Where Ruby reads a
//! pattern its own way, the glob is written to match what Ruby matches:
//!
//! - `**` that is not followed by `/` is one `*`, so `/docs/**` takes only
//!   the files directly in `docs`;
//! - a class closes at its first `]`, so `[]` holds nothing and matches
//!   nothing, and `[!]` is any one character;
//! - a range whose end is below its start, `[z-a]`, takes its two ends;
//! - a class that never closes matches no path at all;
//! - a class runs past a `/`, which it never takes;
//! - a `\` before a `/` is a `/`, and a `\` that ends the pattern is
//!   nothing.

/// The characters a glob with classes and escapes reads as more than
/// themselves, outside a class.
const SPECIAL: [char; 4] = ['*', '?', '[', '\\'];

/// The glob GitLab's normalised `pattern` matches a path by, the path
/// written with no `/` before it; `None` where it matches no path.
pub(super) fn glob(pattern: &str) -> Option<String> {
    let characters: Vec<char> = pattern
        .strip_prefix('/')
        .unwrap_or(pattern)
        .chars()
        .collect();
    let mut glob = String::with_capacity(pattern.len().saturating_mul(2));
    let mut at = 0;
    // Whether `at` starts a segment, where `**/` is any directories.
    let mut start = true;
    while let Some(&character) = characters.get(at) {
        if start && deep(&characters, at) {
            while deep(&characters, at) {
                at = at.saturating_add(3);
            }
            glob.push_str("**/");
            continue;
        }
        start = false;
        at = at.saturating_add(1);
        match character {
            '/' => {
                glob.push('/');
                start = true;
            }
            '*' => {
                while characters.get(at) == Some(&'*') {
                    at = at.saturating_add(1);
                }
                glob.push('*');
            }
            '?' => glob.push('?'),
            '\\' => match characters.get(at) {
                None => {}
                Some('/') => {
                    at = at.saturating_add(1);
                    glob.push('/');
                    start = true;
                }
                Some(&escaped) => {
                    at = at.saturating_add(1);
                    literal(&mut glob, escaped);
                }
            },
            '[' => {
                let (negated, members, after) = bracket(&characters, at)?;
                at = after;
                class(&mut glob, negated, &members)?;
            }
            other => literal(&mut glob, other),
        }
    }
    Some(glob)
}

/// Whether `**/` starts at `at`.
fn deep(characters: &[char], at: usize) -> bool {
    characters.get(at..at.saturating_add(3)) == Some(&['*', '*', '/'])
}

/// `character` as a glob writes it to stand for itself.
fn literal(glob: &mut String, character: char) {
    if SPECIAL.contains(&character) {
        glob.push('\\');
    }
    glob.push(character);
}

/// A class as Ruby reads it: whether it is negated, its ranges, and where
/// it ends.
type Bracket = (bool, Vec<(char, char)>, usize);

/// The class `characters` hold from `at`, just after its `[`, as Ruby's
/// `bracket` reads one: `!` or `^` first negates it, its first `]` closes
/// it, a `\` takes the character after it, and `a-z` is a range unless the
/// `-` is followed by the `]`. Whether it is negated, its ranges, and where
/// it ends; `None` where it never closes.
fn bracket(characters: &[char], mut at: usize) -> Option<Bracket> {
    let negated = matches!(characters.get(at), Some('!' | '^'));
    if negated {
        at = at.saturating_add(1);
    }
    let mut members = Vec::new();
    loop {
        if *characters.get(at)? == ']' {
            return Some((negated, members, at.saturating_add(1)));
        }
        let (low, after) = member(characters, at)?;
        at = after;
        characters.get(at)?;
        let dash = characters.get(at) == Some(&'-');
        if dash && characters.get(at.saturating_add(1)) != Some(&']') {
            let (high, after) = member(characters, at.saturating_add(1))?;
            at = after;
            members.push((low, high));
        } else {
            members.push((low, low));
        }
    }
}

/// The member at `at`, a `\` taking the character after it, and where it
/// ends.
fn member(characters: &[char], at: usize) -> Option<(char, usize)> {
    let at = if characters.get(at) == Some(&'\\') {
        at.saturating_add(1)
    } else {
        at
    };
    characters
        .get(at)
        .map(|&character| (character, at.saturating_add(1)))
}

/// The class of `members`, written into `glob` as a glob reads it; `None`
/// where it takes nothing, so that the pattern matches no path.
///
/// Ruby takes a character equal to either end of a range before it asks
/// whether it lies between them, so a range whose end is below its start
/// takes its two ends. A `/` is never taken, so a member that is one is
/// left out.
fn class(glob: &mut String, negated: bool, members: &[(char, char)]) -> Option<()> {
    let mut ranges = Vec::new();
    for &(low, high) in members {
        if low <= high {
            ranges.push((low, high));
        } else {
            ranges.extend([(low, low), (high, high)]);
        }
    }
    ranges.retain(|&range| range != ('/', '/'));
    match (ranges.is_empty(), negated) {
        (true, false) => return None,
        (true, true) => {
            glob.push('?');
            return Some(());
        }
        (false, _) => {}
    }
    glob.push('[');
    if negated {
        glob.push('!');
    }
    for (low, high) in ranges {
        glob.push('\\');
        glob.push(low);
        if low != high {
            glob.push_str("-\\");
            glob.push(high);
        }
    }
    glob.push(']');
    Some(())
}

#[cfg(test)]
mod tests;
