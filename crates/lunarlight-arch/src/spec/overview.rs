//! The page that sums the components up names every one the table places,
//! and says truly which other languages have each.
//!
//! A reader who is choosing what to take reads a short page before the
//! specification: a table of the layers and a table of which languages
//! have each component. Written by hand, it is the first page to drift when
//! a component is added, so [`findings`] holds it to the table and to the
//! tree as the specification is held:
//!
//! - the table of [`Overview::layers`] has a row for each layer it lists,
//!   by the last word of the layer's label, and names in it every crate the
//!   table places there that is no adapter, and no other. An adapter is
//!   described beside its component, inside a parenthesis, which is passed
//!   over.
//! - the table of [`Overview::languages`] names each component where it
//!   has what one of its columns is about, and says in each column the
//!   words of what it has, in the column's order.

use super::{Crate, Known, cells, section, spans};
use crate::layout::Role;

/// A page that sums the components up, and how it says what each has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overview<L: 'static> {
    /// The page, from the root.
    pub file: &'static str,
    /// The heading of the section whose table names the components of each
    /// layer, such as `## By layer`.
    pub layers: &'static str,
    /// The layers that table has a row for, each named by the last word
    /// of its label.
    pub rows: &'static [L],
    /// The heading of the section whose table says which languages have
    /// each component.
    pub languages: &'static str,
    /// The columns of that table, each after the first, which names the
    /// components.
    pub columns: &'static [Says],
}

/// A column of the table of languages, and the words its cells say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Says {
    /// Its header.
    pub column: &'static str,
    /// Each word a cell may say, with the word of the language a component
    /// has a package in or of the binding that carries it, which makes the
    /// cell say it. A cell says its words in this order, parted by `, `,
    /// and is empty where it says none.
    pub words: &'static [(&'static str, &'static str)],
}

impl Says {
    /// What a cell of the column says of `placed`.
    fn of(&self, placed: &Crate) -> String {
        self.words
            .iter()
            .filter(|(_, has)| placed.packages.contains(has) || placed.carried.contains(has))
            .map(|(word, _)| *word)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The names in backticks of `text`, outside any parenthesis, which
/// describes what goes with a name rather than naming a component.
fn named(text: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('(') {
        kept.extend(spans(before));
        rest = after.split_once(')').map_or("", |(_, after)| after);
    }
    kept.extend(spans(rest));
    kept
}

/// A table's header, and each row of its body with its number, as cells.
type Rows<'t> = (Vec<&'t str>, Vec<(usize, Vec<&'t str>)>);

/// The rows of the table in `lines`, each with its number, without its
/// header and the line under it. None where `lines` hold no table.
fn rows<'t>(lines: &[(usize, &'t str)]) -> Option<Rows<'t>> {
    let mut rows = lines
        .iter()
        .filter(|(_, line)| line.starts_with('|'))
        .map(|&(number, line)| (number, cells(line)));
    let (_, header) = rows.next()?;
    let body = rows
        .filter(|(_, row)| {
            !row.iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':')))
        })
        .collect();
    Some((header, body))
}

/// Every way the page of `overview` differs from the crates of `known`,
/// where `layers` are the parts the table of layers has a row for, each
/// with the word it is named by.
pub(super) fn findings<L>(
    known: &Known,
    overview: &Overview<L>,
    layers: &[(usize, &str)],
    text: &str,
) -> Vec<String> {
    let mut found = by_layer(known, overview, layers, &section(text, overview.layers));
    found.extend(by_language(
        known,
        overview,
        &section(text, overview.languages),
    ));
    found
}

/// Every way the table of layers in `lines` differs from the crates of
/// `known` that are no adapter.
fn by_layer<L>(
    known: &Known,
    overview: &Overview<L>,
    layers: &[(usize, &str)],
    lines: &[(usize, &str)],
) -> Vec<String> {
    let file = overview.file;
    let heading = overview.layers.trim();
    let Some((_, body)) = rows(lines) else {
        return vec![format!("{file} has no table under `{heading}`")];
    };
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut named_in: Vec<(usize, &str)> = Vec::new();
    for (number, row) in body {
        let first = row.first().copied().unwrap_or_default();
        let Some(&(part, word)) = layers.iter().find(|(_, word)| *word == first) else {
            found.push(format!("{file}:{number}: the row `{first}` is of no layer"));
            continue;
        };
        if seen.contains(&word) {
            found.push(format!(
                "{file}:{number}: the table has a row for `{word}` twice"
            ));
        }
        seen.push(word);
        for name in named(row.get(1).copied().unwrap_or_default()) {
            if named_in.iter().any(|(_, before)| *before == name) {
                found.push(format!("{file}:{number}: the table names `{name}` twice"));
            } else if !known
                .crates
                .iter()
                .any(|placed| placed.part == part && placed.short == name && !is_adapter(placed))
            {
                found.push(format!(
                    "{file}:{number}: the table names `{name}` in {word}, where the table of crates places no such component"
                ));
            }
            named_in.push((part, name));
        }
    }
    for &(part, word) in layers {
        for placed in known
            .crates
            .iter()
            .filter(|placed| placed.part == part && !is_adapter(placed))
        {
            if !named_in.contains(&(part, placed.short)) {
                found.push(format!(
                    "{file}: the table under `{heading}` leaves `{}` out of {word}",
                    placed.short
                ));
            }
        }
    }
    found
}

/// Whether `placed` is an adapter, which the table of layers describes
/// beside its component rather than names.
const fn is_adapter(placed: &Crate) -> bool {
    matches!(placed.role, Role::Adapter { .. })
}

/// Every way the table of languages in `lines` says otherwise than the
/// tree what a component has, or leaves out one that has anything.
fn by_language<L>(known: &Known, overview: &Overview<L>, lines: &[(usize, &str)]) -> Vec<String> {
    let file = overview.file;
    let heading = overview.languages.trim();
    let Some((header, body)) = rows(lines) else {
        return vec![format!("{file} has no table under `{heading}`")];
    };
    let mut found = Vec::new();
    let mut columns = Vec::new();
    for says in overview.columns {
        match header.iter().position(|cell| *cell == says.column) {
            Some(index) => columns.push((index, says)),
            None => found.push(format!(
                "{file}: the table under `{heading}` has no column {}",
                says.column
            )),
        }
    }
    let mut seen: Vec<&str> = Vec::new();
    for (number, row) in body {
        let names = named(row.first().copied().unwrap_or_default());
        if names.is_empty() {
            found.push(format!("{file}:{number}: the row names no component"));
        }
        for name in names {
            if seen.contains(&name) {
                found.push(format!("{file}:{number}: the table names `{name}` twice"));
            }
            seen.push(name);
            let Some(placed) = known
                .crates
                .iter()
                .find(|placed| placed.component() && placed.short == name)
            else {
                found.push(format!(
                    "{file}:{number}: the table names `{name}`, which is no component of the table's"
                ));
                continue;
            };
            for &(index, says) in &columns {
                let cell = row.get(index).copied().unwrap_or_default();
                let should = says.of(placed);
                if cell != should {
                    found.push(format!(
                        "{file}:{number}: the table says `{cell}` under {} for `{name}`, which is `{should}`",
                        says.column
                    ));
                }
            }
        }
    }
    for placed in known.crates.iter().filter(|placed| placed.component()) {
        let has = overview
            .columns
            .iter()
            .any(|says| !says.of(placed).is_empty());
        if has && !seen.contains(&placed.short) {
            found.push(format!(
                "{file}: the table under `{heading}` leaves out `{}`, which is ({})",
                placed.short,
                placed.said()
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests;
