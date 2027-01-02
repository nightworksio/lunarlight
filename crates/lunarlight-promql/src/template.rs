//! What `label_replace` puts in a label, as Go expands it.

use crate::matcher::Matched;

/// A part of a replacement.
#[derive(Debug, PartialEq, Eq)]
enum Part<'t> {
    /// A text as it is.
    Plain(&'t str),
    /// What the group of this number matched.
    Numbered(usize),
    /// What the group of this name matched.
    Named(&'t str),
}

/// A replacement: a text, with `$1`, `${1}`, `$name` and `${name}` for what
/// a group matched, and `$$` for a `$`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Template<'t>(Vec<Part<'t>>);

impl<'t> Template<'t> {
    /// The template `text` is. A `$` that no group follows is a `$`.
    pub(crate) fn new(text: &'t str) -> Self {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some((plain, after)) = rest.split_once('$') {
            parts.push(Part::Plain(plain));
            rest = if let Some(escaped) = after.strip_prefix('$') {
                parts.push(Part::Plain("$"));
                escaped
            } else if let Some((name, left)) = group(after) {
                parts.push(numbered(name));
                left
            } else {
                parts.push(Part::Plain("$"));
                after
            };
        }
        parts.push(Part::Plain(rest));
        Self(parts)
    }

    /// What each part is for a match, one that matched nothing being empty.
    fn texts<'a>(&'a self, matched: &'a Matched<'_, 'a>) -> impl Iterator<Item = &'a str> {
        self.0.iter().map(|part| {
            let group = match part {
                Part::Plain(text) => return *text,
                Part::Numbered(number) => matched.numbered(*number),
                Part::Named(name) => matched.named(name),
            };
            group.unwrap_or_default()
        })
    }

    /// How many bytes the replacement is for `matched`.
    pub(crate) fn length(&self, matched: &Matched<'_, '_>) -> usize {
        self.texts(matched)
            .fold(0, |sum, text| sum.saturating_add(text.len()))
    }

    /// The replacement for `matched`.
    pub(crate) fn filled(&self, matched: &Matched<'_, '_>) -> String {
        self.texts(matched).collect()
    }
}

/// The name of the group `after` a `$` starts with, in braces or not, and
/// what follows it.
fn group(after: &str) -> Option<(&str, &str)> {
    let (braced, text) = match after.strip_prefix('{') {
        Some(text) => (true, text),
        None => (false, after),
    };
    let ends = |character: char| !(character.is_alphanumeric() || character == '_');
    let (name, rest) = text.split_at_checked(text.find(ends).unwrap_or(text.len()))?;
    if name.is_empty() {
        return None;
    }
    let rest = if braced {
        rest.strip_prefix('}')?
    } else {
        rest
    };
    Some((name, rest))
}

/// The group `name` is: a number, but for one that starts with a zero, which
/// Go looks up as a name.
fn numbered(name: &str) -> Part<'_> {
    let padded = name.len() > 1 && name.starts_with('0');
    match name.parse() {
        Ok(number) if !padded => Part::Numbered(number),
        _ => Part::Named(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matcher::Expression;

    const MOST: usize = 1024 * 1024;

    #[test]
    fn a_replacement_is_filled_as_go_fills_it() {
        let expression = Expression::whole("(?P<first>a+)(b)?(?P<last>c+)", MOST).unwrap();
        let matched = expression.captures("aacc").unwrap();
        for (template, filled) in [
            ("", ""),
            ("x", "x"),
            ("$1-$3", "aa-cc"),
            ("${1}1", "aa1"),
            ("$11", ""),
            ("$1x", ""),
            ("$first $last", "aa cc"),
            ("${first}st", "aast"),
            ("$2", ""),
            ("$0", "aacc"),
            ("$01", ""),
            ("$$1", "$1"),
            ("$", "$"),
            ("a$-b", "a$-b"),
            ("${1", "${1"),
            ("${}", "${}"),
            ("${1-}", "${1-}"),
            ("$none", ""),
        ] {
            let template = Template::new(template);
            assert_eq!(template.filled(&matched), filled, "{template:?}");
            assert_eq!(template.length(&matched), filled.len(), "{template:?}");
        }
    }

    #[test]
    fn a_name_is_found_as_go_finds_it_among_the_groups() {
        // A name given twice is the first of its groups that took part, and
        // a name Rust refuses, as `01`, is one Go takes.
        let expression = Expression::whole("(?P<n>a)|(?P<n>b)(?P<01>c)", MOST).unwrap();
        for (text, template, filled) in [
            ("a", "$n", "a"),
            ("bc", "$n", "b"),
            ("bc", "${01}", "c"),
            ("bc", "$01", "c"),
            ("a", "$01", ""),
            ("bc", "$1-$2", "-b"),
        ] {
            let matched = expression.captures(text).unwrap();
            let template = Template::new(template);
            assert_eq!(template.filled(&matched), filled, "{text} {template:?}");
            assert_eq!(template.length(&matched), filled.len());
        }
    }
}
