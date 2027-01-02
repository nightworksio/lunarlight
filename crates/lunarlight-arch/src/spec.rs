//! The specification names exactly the components the table places, and
//! says truly which have twins.
//!
//! A reader learns what a workspace holds from its specification before its
//! code: the diagram of the layers, the table of what each binding and each
//! other language carries, and a section for each component. Written by
//! hand beside a table that the build reads, they drift with the first
//! component added or the first twin written. So [`findings`] holds each to
//! the table and to the tree:
//!
//! - the diagram of [`Spec::diagram`] names, on the line of each layer,
//!   every crate the table places in it and no other, an adapter in the
//!   `(+ …)` after its component, and a name such as `store-<backend>`
//!   standing for every crate of its layer that starts so and is not named.
//!   A mark such as `.1` gives the names after it that rank within the
//!   layer, up to the next mark or the next layer's line, the names before
//!   any mark are of rank 0, and each crate is named at the rank the table
//!   gives it, a name such as `store-<backend>` standing for the crates of
//!   the rank it is written at;
//! - each `## ` heading of a layer's files starts with the layer's word
//!   and names crates of that layer alone, every core crate of the layer in
//!   one of them across its files, and an adapter only beside the crate it adapts. A heading
//!   that ends in `(Rust only)` names crates no other language has a
//!   package of, and one whose crates have none says so; one that ends in
//!   `(Rust + TS, ext + wasm)` or a part of it says which languages
//!   have a package and which bindings carry each crate it names;
//! - the table of [`Spec::bindings`] names a component where it has a
//!   package in another language or a binding carries it, and says so in
//!   each column, and its row that names no component says `no` in each.
//!
//! The page of [`Spec::overview`], which sums the components up, is held
//! so too, as [`Overview`] says.
//!
//! A package is a directory of the component's short name under a
//! language's directory with that language's manifest in it; a binding
//! carries a component where it has a feature of the component's short
//! name.

use crate::layout::{Role, Table};
use crate::source::read;
use crate::workspace::{ReadError, Workspace};

mod overview;

pub use overview::{Overview, Says};

/// Where a workspace's specification names its components, and the words
/// it says which have twins in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec<L: 'static> {
    /// The file the diagram and the table are in, from the root.
    pub file: &'static str,
    /// The start of the heading of the section whose first fenced block
    /// is the diagram of the layers, such as `### 2.2`.
    pub diagram: &'static str,
    /// The start of the heading of the section whose table says which
    /// components have twins and which a binding carries.
    pub bindings: &'static str,
    /// Each line of the diagram, by its layer.
    pub parts: &'static [Part<L>],
    /// The languages a component may have a package in.
    pub languages: &'static [Language],
    /// The crates that carry components to another language.
    pub carriers: &'static [Binding],
    /// The page that sums the components up, if the workspace has one.
    pub overview: Option<Overview<L>>,
}

/// One layer as the specification writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part<L> {
    /// The layer.
    pub layer: L,
    /// What its line of the diagram starts with, such as `L0 base`. The
    /// first word starts each heading of its file.
    pub label: &'static str,
    /// The files that have a section for each of its components, from the
    /// root: none, one, or more where its sections together run past the
    /// cap on a file's lines, each holding some of them.
    pub files: &'static [&'static str],
}

/// A language a component may have a twin in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// The word a heading names it by, such as `TS`.
    pub word: &'static str,
    /// The header of its column in the table, such as `TypeScript`.
    pub column: &'static str,
    /// The directory its packages are in, from the root.
    pub directory: &'static str,
    /// The file that makes a directory there a package.
    pub manifest: &'static str,
}

/// A crate that carries components to another language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// The crate's package name.
    pub name: &'static str,
    /// The word a heading names it by, such as `ext`.
    pub word: &'static str,
    /// The header of its column in the table.
    pub column: &'static str,
}

/// A crate of the table as the specification is judged by it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Crate {
    /// Its package name.
    name: &'static str,
    /// Its name without the table's prefix.
    short: &'static str,
    /// Which of the parts it is on.
    part: usize,
    /// Its rank within its layer.
    rank: u8,
    /// Its role.
    role: Role,
    /// The words of the languages it has a package in, in their order.
    packages: Vec<&'static str>,
    /// The words of the bindings that carry it, in their order.
    carried: Vec<&'static str>,
}

impl Crate {
    /// What a heading that names it says of it: `Rust only`, or the
    /// languages it has a package in, and after a comma the bindings that
    /// carry it.
    fn said(&self) -> String {
        if self.packages.is_empty() && self.carried.is_empty() {
            return "Rust only".to_owned();
        }
        let mut said = ["Rust"]
            .iter()
            .chain(&self.packages)
            .copied()
            .collect::<Vec<_>>()
            .join(" + ");
        if !self.carried.is_empty() {
            said.push_str(", ");
            said.push_str(&self.carried.join(" + "));
        }
        said
    }

    /// Whether it is a component another language could have: a core
    /// crate, a backend or an adapter.
    const fn component(&self) -> bool {
        self.role.is_component()
    }
}

/// What the rules know while they read the specification.
struct Known<'k> {
    crates: &'k [Crate],
    labels: Vec<&'static str>,
    languages: &'static [Language],
    carriers: &'static [Binding],
}

/// Every place the specification names a crate the table does not place
/// there, leaves one out, or says wrongly which languages and bindings
/// have one, each as a sentence.
///
/// # Errors
///
/// When the specification, a layer's file or a directory of packages
/// cannot be read.
pub fn findings<L: PartialEq>(
    table: &Table<L>,
    spec: &Spec<L>,
    workspace: &Workspace,
) -> Result<Vec<String>, ReadError> {
    let root = &workspace.root;
    let crates: Vec<Crate> = table
        .rows
        .iter()
        .filter_map(|row| {
            let part = spec.parts.iter().position(|part| part.layer == row.layer)?;
            let short = row.name.strip_prefix(table.prefix).unwrap_or(row.name);
            Some(Crate {
                name: row.name,
                short,
                part,
                rank: row.rank,
                role: row.role,
                packages: spec
                    .languages
                    .iter()
                    .filter(|language| {
                        root.join(language.directory)
                            .join(short)
                            .join(language.manifest)
                            .is_file()
                    })
                    .map(|language| language.word)
                    .collect(),
                carried: spec
                    .carriers
                    .iter()
                    .filter(|binding| {
                        workspace.packages.iter().any(|package| {
                            package.name == binding.name && package.features.contains_key(short)
                        })
                    })
                    .map(|binding| binding.word)
                    .collect(),
            })
        })
        .collect();
    let known = Known {
        crates: &crates,
        labels: spec.parts.iter().map(|part| part.label).collect(),
        languages: spec.languages,
        carriers: spec.carriers,
    };
    let text = read(&root.join(spec.file))?;
    let mut found = diagram(
        &known,
        spec.file,
        &section(&text, spec.diagram),
        spec.diagram,
    );
    found.extend(bindings(
        &known,
        spec.file,
        &section(&text, spec.bindings),
        spec.bindings,
    ));
    for (at, part) in spec.parts.iter().enumerate() {
        let mut texts = Vec::new();
        for file in part.files {
            texts.push((*file, read(&root.join(file))?));
        }
        let sources: Vec<(&str, &str)> = texts
            .iter()
            .map(|(file, text)| (*file, text.as_str()))
            .collect();
        if !sources.is_empty() {
            found.extend(headings(&known, at, &sources));
        }
    }
    if let Some(overview) = &spec.overview {
        let layers: Vec<(usize, &str)> = overview
            .rows
            .iter()
            .filter_map(|layer| {
                let (at, part) = spec
                    .parts
                    .iter()
                    .enumerate()
                    .find(|(_, part)| part.layer == *layer)?;
                Some((
                    at,
                    part.label
                        .rsplit_once(' ')
                        .map_or(part.label, |(_, word)| word),
                ))
            })
            .collect();
        let text = read(&root.join(overview.file))?;
        found.extend(overview::findings(&known, overview, &layers, &text));
    }
    Ok(found)
}

/// The lines of the section whose heading is `heading`, alone or before a
/// space and its title, each with its number, up to the next heading of its
/// level or a higher one. None where no heading is so. `### 2.2` opens
/// `### 2.2 Layers` and not `### 2.20 Other`, which merely starts with it.
fn section<'t>(text: &'t str, heading: &str) -> Vec<(usize, &'t str)> {
    let level = heading.len() - heading.trim_start_matches('#').len();
    let wanted = heading.trim_end();
    let opens = |line: &str| {
        line.strip_prefix(wanted)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    let mut lines = text.lines().enumerate().map(|(at, line)| (at + 1, line));
    if !lines.any(|(_, line)| opens(line)) {
        return Vec::new();
    }
    lines
        .take_while(|(_, line)| {
            let marks = line.len() - line.trim_start_matches('#').len();
            marks == 0 || marks > level
        })
        .collect()
}

/// The text between each pair of backticks in `text`.
fn spans(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

/// The names a line of the diagram lists after its label: parted by `·`,
/// `,` and white space, with what a `(+ …)` holds among them and any other
/// parenthesis left out, as `php (ext-lunarlight)` glosses its name.
fn listed(text: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('(') {
        kept.push(before);
        let (inside, after) = after.split_once(')').unwrap_or((after, ""));
        if let Some(adapters) = inside.trim_start().strip_prefix('+') {
            kept.push(adapters);
        }
        rest = after;
    }
    kept.push(rest);
    kept.iter()
        .flat_map(|part| part.split(|c: char| c.is_whitespace() || c == '·' || c == ','))
        .filter(|name| !name.is_empty())
        .collect()
}

/// A name of the diagram: the number of its line, the name, and the rank
/// it is written at.
type Named<'t> = (usize, &'t str, u8);

/// The rank a mark of the diagram gives the names after it: 1 for `.1`. A
/// mark is a `.` and digits alone that make a rank; anything else is a
/// name.
fn mark(name: &str) -> Option<u8> {
    let digits = name.strip_prefix('.')?;
    if digits.bytes().all(|byte| byte.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// Every way the diagram, the first fenced block of `lines`, differs from
/// the table.
fn diagram(known: &Known, file: &str, lines: &[(usize, &str)], heading: &str) -> Vec<String> {
    let heading = heading.trim();
    let block: Vec<&(usize, &str)> = lines
        .iter()
        .skip_while(|(_, line)| !line.starts_with("```"))
        .skip(1)
        .take_while(|(_, line)| !line.starts_with("```"))
        .collect();
    if block.is_empty() {
        return vec![format!(
            "{file} has no diagram of the layers under `{heading}`"
        )];
    }
    let mut found = Vec::new();
    let mut named: Vec<Vec<Named>> = vec![Vec::new(); known.labels.len()];
    let mut current = None;
    let mut rank = 0;
    for &&(number, line) in &block {
        let rest = if line.starts_with(char::is_whitespace) {
            Some(line)
        } else {
            current = known.labels.iter().position(|label| {
                line.strip_prefix(label)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
            });
            // A layer's line starts at the lowest rank again.
            rank = 0;
            current.and_then(|at| line.get(known.labels.get(at)?.len()..))
        };
        let (Some(rest), Some(part)) = (rest, current.and_then(|at| named.get_mut(at))) else {
            found.push(format!(
                "{file}:{number}: the diagram's line is of no layer"
            ));
            continue;
        };
        for name in listed(rest) {
            match mark(name) {
                Some(marked) => rank = marked,
                None => part.push((number, name, rank)),
            }
        }
    }
    for (at, names) in named.iter().enumerate() {
        found.extend(part_named(known, file, at, names));
    }
    found
}

/// Every way the names of one part of the diagram differ from the crates the
/// table places on it, each at its rank.
fn part_named(known: &Known, file: &str, part: usize, names: &[Named]) -> Vec<String> {
    let label = known.labels.get(part).copied().unwrap_or_default();
    let placed: Vec<&Crate> = known
        .crates
        .iter()
        .filter(|placed| placed.part == part)
        .collect();
    let mut found = Vec::new();
    for (index, &(number, name, rank)) in names.iter().enumerate() {
        if names
            .iter()
            .take(index)
            .any(|(_, before, _)| *before == name)
        {
            found.push(format!("{file}:{number}: the diagram names `{name}` twice"));
        } else if !name.contains('<') {
            match placed.iter().find(|placed| placed.short == name) {
                None => found.push(format!(
                    "{file}:{number}: the diagram names `{name}` in {label}, where the table places no such crate"
                )),
                Some(there) if there.rank != rank => found.push(format!(
                    "{file}:{number}: the diagram names `{name}` at rank {rank} of {label}, where the table places it at rank {}",
                    there.rank
                )),
                Some(_) => {}
            }
        } else if let Some(stem) = stem(name) {
            if !placed.iter().any(|placed| {
                placed.short.starts_with(stem)
                    && placed.rank == rank
                    && !names.iter().any(|(_, other, _)| *other == placed.short)
            }) {
                found.push(format!(
                    "{file}:{number}: the diagram's `{name}` stands for no crate of {label} the line leaves out"
                ));
            }
        } else {
            found.push(format!(
                "{file}:{number}: the diagram's `{name}` is neither a crate's name nor a component's name, a `-` and a placeholder, such as `store-<backend>`"
            ));
        }
    }
    for placed in placed {
        let covered = names.iter().any(|&(_, name, rank)| {
            name == placed.short
                || (placed.rank == rank
                    && stem(name).is_some_and(|stem| placed.short.starts_with(stem)))
        });
        if !covered {
            found.push(format!(
                "{file}: the diagram leaves `{}` out of {label}",
                placed.short
            ));
        }
    }
    found
}

/// What the crates a placeholder of the diagram stands for start with: the
/// `store-` of `store-<backend>`. A name is a placeholder only where a
/// component's name and a `-` come before one `<…>` that ends it, so that
/// `<all>` or `<backend>` alone stands for nothing and leaves every crate
/// to be named.
fn stem(name: &str) -> Option<&str> {
    let (stem, rest) = name.split_once('<')?;
    let inside = rest.strip_suffix('>')?;
    let named = stem.strip_suffix('-')?;
    (!named.is_empty() && !inside.is_empty() && !inside.contains(['<', '>'])).then_some(stem)
}

/// The cells of a row of a Markdown table, trimmed.
fn cells(line: &str) -> Vec<&str> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(str::trim).collect()
}

/// A column of the table of bindings, and how a component's cell in it
/// is read.
struct Column {
    /// Its header.
    header: &'static str,
    /// Where it is in a row.
    index: usize,
    /// The word of the language or the binding it is about.
    word: &'static str,
    /// Whether it is about a binding, whose cell starts with `yes` where
    /// the binding carries the component; a language's cell is `package`.
    binding: bool,
}

impl Column {
    /// Whether `placed` has what the column is about.
    fn holds(&self, placed: &Crate) -> bool {
        if self.binding {
            placed.carried.contains(&self.word)
        } else {
            placed.packages.contains(&self.word)
        }
    }

    /// The word its cell starts with for a component that has what it is
    /// about.
    const fn yes(&self) -> &'static str {
        if self.binding { "yes" } else { "package" }
    }

    /// Whether `cell` says what is true of `placed`: `no` where it has
    /// nothing, and otherwise [`yes`](Self::yes), which a binding's cell
    /// may say more after.
    fn says(&self, cell: &str, placed: &Crate) -> bool {
        match (self.holds(placed), self.binding) {
            (false, _) => cell == "no",
            (true, true) => cell.starts_with(self.yes()),
            (true, false) => cell == self.yes(),
        }
    }
}

/// Every way the table of `lines` says otherwise than the tree which
/// components have a package and which a binding carries, or leaves out one
/// that has either.
fn bindings(known: &Known, file: &str, lines: &[(usize, &str)], heading: &str) -> Vec<String> {
    let heading = heading.trim();
    let mut rows = lines.iter().filter(|(_, line)| line.starts_with('|'));
    let Some(header) = rows.next().map(|(_, line)| cells(line)) else {
        return vec![format!("{file} has no table under `{heading}`")];
    };
    let mut found = Vec::new();
    let wanted = known
        .languages
        .iter()
        .map(|language| (language.column, language.word, false))
        .chain(
            known
                .carriers
                .iter()
                .map(|binding| (binding.column, binding.word, true)),
        );
    let mut columns = Vec::new();
    for (header_of, word, binding) in wanted {
        match header.iter().position(|cell| *cell == header_of) {
            Some(index) => columns.push(Column {
                header: header_of,
                index,
                word,
                binding,
            }),
            None => found.push(format!(
                "{file}: the table under `{heading}` has no column {header_of}"
            )),
        }
    }
    let mut seen: Vec<&str> = Vec::new();
    for &(number, line) in rows {
        let row = cells(line);
        if row
            .iter()
            .all(|cell| !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':')))
        {
            continue;
        }
        let names = spans(row.first().copied().unwrap_or_default());
        found.extend(row_says(known, &columns, (file, number), &row, &names));
        for name in names {
            if seen.contains(&name) {
                found.push(format!("{file}:{number}: the table names `{name}` twice"));
            } else if !known
                .crates
                .iter()
                .any(|placed| placed.component() && placed.short == name)
            {
                found.push(format!(
                    "{file}:{number}: the table names `{name}`, which is no component of the table's"
                ));
            }
            seen.push(name);
        }
    }
    for placed in known.crates.iter().filter(|placed| placed.component()) {
        if (!placed.packages.is_empty() || !placed.carried.is_empty())
            && !seen.contains(&placed.short)
        {
            found.push(format!(
                "{file}: the table under `{heading}` leaves out `{}`, which is ({})",
                placed.short,
                placed.said()
            ));
        }
    }
    found
}

/// Every way `row`, the table's row at line `number` of `file`, which
/// names the components `names`, says under `columns` otherwise than the
/// tree. A row that names no component says `no` in every column.
fn row_says(
    known: &Known,
    columns: &[Column],
    (file, number): (&str, usize),
    row: &[&str],
    names: &[&str],
) -> Vec<String> {
    let mut found = Vec::new();
    let placed: Vec<&Crate> = names
        .iter()
        .filter_map(|name| {
            known
                .crates
                .iter()
                .find(|placed| placed.component() && placed.short == *name)
        })
        .collect();
    for column in columns {
        let cell = row.get(column.index).copied().unwrap_or_default();
        if names.is_empty() && cell != "no" {
            found.push(format!(
                "{file}:{number}: the row of no component says `{cell}` under {}",
                column.header
            ));
        }
        for placed in placed.iter().filter(|placed| !column.says(cell, placed)) {
            let should = if column.holds(placed) {
                column.yes()
            } else {
                "no"
            };
            found.push(format!(
                "{file}:{number}: the table says `{cell}` under {} for `{}`, which is `{should}`",
                column.header, placed.short
            ));
        }
    }
    found
}

/// The names a heading's `rest`, after its part's word, gives, and what it
/// says of their languages where it ends in `(Rust…)`.
fn heading_said(rest: &str) -> (&str, Option<String>) {
    rest.trim_end()
        .strip_suffix(')')
        .and_then(|open| open.rsplit_once("(Rust"))
        .map_or((rest, None), |(names, said)| {
            (names, Some(format!("Rust{said}")))
        })
}

/// Every way the heading at line `number` of `file` says otherwise than
/// the tree of `crates`, the crates it names: an adapter or a backend named
/// without what it carries out, where that is on the same part, and
/// languages, `said`, that are not a crate's. An adapter of a crate of a
/// lower layer has a heading of its own on its layer's part.
fn heading_crates(
    known: &Known,
    (file, number): (&str, usize),
    crates: &[&Crate],
    said: Option<&str>,
) -> Vec<String> {
    let mut found = Vec::new();
    for placed in crates {
        let beside = |of: &str| {
            known
                .crates
                .iter()
                .any(|other| other.name == of && other.part == placed.part)
        };
        if let Some(of) = placed.role.of().filter(|of| beside(of))
            && !crates.iter().any(|other| other.name == of)
        {
            found.push(format!(
                "{file}:{number}: the heading names `{}` without `{of}`, which it adapts",
                placed.name
            ));
        }
        match said {
            Some(said) if said != placed.said() => found.push(format!(
                "{file}:{number}: the heading says ({said}) of `{}`, which is ({})",
                placed.name,
                placed.said()
            )),
            None if crates.iter().all(|placed| placed.said() == "Rust only") => {
                found.push(format!(
                    "{file}:{number}: the heading says nothing of `{}`, which is (Rust only)",
                    placed.name
                ));
            }
            Some(_) | None => {}
        }
    }
    found
}

/// Every way the headings of the files of `part`, each `sources` as its
/// name and its text, differ from the crates the table places on it, or say
/// otherwise than the tree which languages and bindings have each.
fn headings(known: &Known, part: usize, sources: &[(&str, &str)]) -> Vec<String> {
    let label = known.labels.get(part).copied().unwrap_or_default();
    let word = label.split_whitespace().next().unwrap_or_default();
    let mut found = Vec::new();
    let mut seen: Vec<(&str, &str, usize)> = Vec::new();
    for (file, number, line) in sources.iter().flat_map(|(file, text)| {
        text.lines()
            .enumerate()
            .map(move |(at, line)| (*file, at + 1, line))
            .filter(|(_, _, line)| line.starts_with("## "))
    }) {
        let Some(rest) = line
            .strip_prefix("## ")
            .and_then(|rest| rest.strip_prefix(word))
            .filter(|rest| rest.starts_with(' '))
        else {
            found.push(format!("{file}:{number}: the heading is not of {label}"));
            continue;
        };
        let (names, said) = heading_said(rest);
        let crates: Vec<&Crate> = spans(names)
            .into_iter()
            .filter_map(|name| {
                let placed = known
                    .crates
                    .iter()
                    .find(|placed| placed.name == name && placed.part == part);
                if placed.is_none() {
                    found.push(format!(
                        "{file}:{number}: the heading names `{name}`, which the table does not place in {label}"
                    ));
                } else if let Some((_, there, first)) =
                    seen.iter().find(|(before, _, _)| *before == name)
                {
                    let place = if *there == file {
                        format!("line {first}")
                    } else {
                        format!("{there}:{first}")
                    };
                    found.push(format!(
                        "{file}:{number}: the heading names `{name}`, which {place} names"
                    ));
                } else {
                    seen.push((name, file, number));
                }
                placed
            })
            .collect();
        if crates.is_empty() {
            found.push(format!(
                "{file}:{number}: the heading names no crate of {label}"
            ));
        }
        found.extend(heading_crates(
            known,
            (file, number),
            &crates,
            said.as_deref(),
        ));
    }
    // A backend and an adapter are described beside the crate whose port
    // they carry out, so only a core crate is owed a heading.
    for placed in known
        .crates
        .iter()
        .filter(|placed| placed.part == part && placed.role == Role::Core)
    {
        if !seen.iter().any(|(name, _, _)| *name == placed.name) {
            let files: Vec<&str> = sources.iter().map(|(file, _)| *file).collect();
            found.push(format!(
                "{}: no heading names `{}`, which the table places in {label}",
                files.join(" or "),
                placed.name
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests;
