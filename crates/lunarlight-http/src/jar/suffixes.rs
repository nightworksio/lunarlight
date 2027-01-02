//! The public suffixes a jar refuses a `Domain` of, read as the Public
//! Suffix List writes them.
//!
//! The list is not a list of names. Beside the names it holds wildcard
//! rules (`*.ck`: every name of one label under `ck`), exceptions to them
//! (`!www.ck`: not this one), comments, and names in Unicode (`公司.cn`),
//! where a request's host is written in ASCII. Each is read here as the
//! list means it, and held in a set, so a lookup asks a few names and
//! never walks the ten thousand rules.

use std::collections::HashSet;

use lunarlight_idna::{ACE, punycode, u_label};

/// The rules of a public suffix list, each name in ASCII, lower case, and
/// without a dot at either end.
#[derive(Default)]
pub(super) struct Suffixes {
    /// The names that are a public suffix: `co.uk`.
    names: HashSet<String>,
    /// The names every name of one label under is one: `ck`, of `*.ck`.
    wildcards: HashSet<String>,
    /// The names that are none, and nor is a name under them, though a
    /// wildcard would make them one: `www.ck`, of `!www.ck`.
    exceptions: HashSet<String>,
}

impl Suffixes {
    /// The rule `line` writes, held, as the list's own format reads a line:
    /// up to its first white space, a comment where it starts with `//`,
    /// nothing where it is blank. A rule whose label past ASCII is no
    /// U-label, as the list's never are, names no host and is left out.
    pub(super) fn add(&mut self, line: &str) {
        let Some(rule) = line.split_ascii_whitespace().next() else {
            return;
        };
        if rule.starts_with("//") {
            return;
        }
        let rule = rule.strip_prefix('.').unwrap_or(rule);
        let (set, name) = if let Some(name) = rule.strip_prefix('!') {
            (&mut self.exceptions, name)
        } else if let Some(name) = rule.strip_prefix("*.") {
            (&mut self.wildcards, name)
        } else {
            (&mut self.names, rule)
        };
        // The dot of the root is taken off the name, so that `*.` is a
        // wildcard of nothing.
        let name = name.strip_suffix('.').unwrap_or(name);
        if let Some(name) = ascii(name) {
            set.insert(name);
        }
    }

    /// How many rules it holds.
    pub(super) fn len(&self) -> usize {
        self.names
            .len()
            .saturating_add(self.wildcards.len())
            .saturating_add(self.exceptions.len())
    }

    /// Whether `domain`, in lower case, is a public suffix as the list's
    /// algorithm finds one: a name of one label always is, as the list's
    /// implicit `*` rule says; another is where a name or a wildcard rule
    /// names it whole, and no exception names it or a name it is under.
    pub(super) fn public(&self, domain: &str) -> bool {
        let bare = domain.strip_suffix('.').unwrap_or(domain);
        let Some((_, parent)) = bare.split_once('.') else {
            return true;
        };
        // An exception prevails over every other rule, and makes the
        // public suffix the name it is directly under: shorter than
        // `bare`, whichever name of `bare` it names.
        let excepted = under(bare).any(|name| self.exceptions.contains(name));
        !excepted && (self.names.contains(bare) || self.wildcards.contains(parent))
    }
}

/// `name` and each name it is under, while it has two labels or more:
/// `a.b.c` and `b.c`.
fn under(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| {
        name.split_once('.').map(|(_, rest)| rest)
    })
    .take_while(|name| name.contains('.'))
}

/// `name` written in ASCII, as a request's host is: each label of ASCII in
/// lower case, and each past it, where it is a U-label, as its A-label.
/// Nothing where it is empty, or a label past ASCII is no U-label.
fn ascii(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let labels = name
        .split('.')
        .map(|label| {
            if label.is_ascii() {
                return Some(label.to_ascii_lowercase());
            }
            let characters: Vec<char> = label.chars().collect();
            if !u_label(&characters) {
                return None;
            }
            punycode::encode(&characters).map(|encoded| format!("{ACE}{encoded}"))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(labels.join("."))
}

#[cfg(test)]
mod tests;
