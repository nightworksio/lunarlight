//! A README for every package, and for a crate the one its crate doc gives.
//!
//! Whoever takes one component reads its README first, on the registry or
//! in the repository, and its crate doc second, in the generated
//! documentation. Written twice by hand, the two say different things
//! within a month. A crate's README is therefore its crate doc as Markdown,
//! under the package's name and above one closing section, and
//! [`findings`] names a README that is missing or that says anything else.
//! [`packages`] names a TypeScript package, or the PHP stubs package,
//! without one.
//!
//! [`from_doc`] is the whole of the transform, and the binary writes its
//! answer: `lunarlight-arch readme <crate directory>`.

use std::path::Path;

use crate::layout::{Facts, Readme, Table};
use crate::source::read;
use crate::workspace::{ReadError, Workspace, entries};

/// The words a fence of a crate doc opens with that mean Rust: none, and
/// rustdoc's own.
const RUSTDOC: &[&str] = &[
    "",
    "rust",
    "ignore",
    "no_run",
    "should_panic",
    "compile_fail",
];

/// The fence that opens and closes a block of code.
const FENCE: &str = "```";

/// The README of the crate `name`, whose root source is `lib` and whose
/// directory is `depth` directories below the repository's root.
///
/// It is `# name`, the crate doc as Markdown, and a closing section whose
/// links climb to the root: a component's says it is taken alone, and a
/// crate of the `framework` says whose it is and that no component names
/// it. The crate doc becomes Markdown so:
///
/// 1. it is the leading `//!` lines of `lib`, without `//!` and one space;
/// 2. a heading gains one `#`, since the title is the README's only
///    first-level one;
/// 3. a fence that opens with no language, or with one of rustdoc's own
///    words, opens as a Rust one, and inside it a line that is `#` or starts
///    with `# ` is left out, as rustdoc hides it;
/// 4. outside a fence, a link whose target is no `http` or `https` address
///    is a link into the documentation, and keeps its text alone.
#[must_use]
pub fn from_doc(name: &str, lib: &str, depth: usize, framework: bool) -> String {
    let doc: Vec<&str> = lib
        .lines()
        .map_while(|line| line.strip_prefix("//!"))
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect();
    let up = "../".repeat(depth);
    let closing = if framework {
        format!(
            "## Moth\n\nA crate of [Moth]({up}.docs/spec/moth.md), the framework built over\n[Lunarlight]({up}README.md)'s components, none of which names it. It is\nsource-available under the [Hippocratic License 3.0]({up}LICENSE.md), which\nis not an open-source licence; [NOTICE.md]({up}NOTICE.md) says why.\n"
        )
    } else {
        format!(
            "## Lunarlight\n\nOne of [Lunarlight]({up}README.md)'s independent components: take it alone,\nand it brings only the components below it. It is source-available under the\n[Hippocratic License 3.0]({up}LICENSE.md), which is not an open-source\nlicence; [NOTICE.md]({up}NOTICE.md) says why.\n"
        )
    };
    format!("# {name}\n\n{}\n{closing}", markdown(&doc))
}

/// The lines of a crate doc as the Markdown of a README, ending in one line
/// end.
fn markdown(lines: &[&str]) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut fenced, mut rust) = (false, false);
    for line in lines {
        if line.trim_start().starts_with(FENCE) {
            let mut written = (*line).to_owned();
            if !fenced {
                let opening = line.trim();
                let word = opening.get(FENCE.len()..).unwrap_or_default().trim();
                rust = RUSTDOC.contains(&word);
                let indent = line.split(FENCE).next().unwrap_or_default();
                written = if rust {
                    format!("{indent}{FENCE}rust")
                } else {
                    format!("{indent}{opening}")
                };
            }
            fenced = !fenced;
            out.push(written);
        } else if fenced {
            let hidden = line.trim() == "#" || line.trim_start().starts_with("# ");
            if !(rust && hidden) {
                out.push((*line).to_owned());
            }
        } else if line.starts_with('#') {
            out.push(format!("#{line}"));
        } else {
            out.push((*line).to_owned());
        }
    }
    format!("{}\n", outside_fences(&out.join("\n")).trim_matches('\n'))
}

/// `text` with its links rewritten outside fences only, and over the whole
/// text between two fences, since a link's text may run over a line end.
fn outside_fences(text: &str) -> String {
    let mut written = String::new();
    let mut rest = text;
    while let Some((before, (inside, after))) = rest
        .split_once(FENCE)
        .and_then(|(before, from)| Some((before, from.split_once(FENCE)?)))
    {
        written.push_str(&links(before));
        written.push_str(FENCE);
        written.push_str(inside);
        written.push_str(FENCE);
        rest = after;
    }
    written.push_str(&links(rest));
    written
}

/// `text` with every link into the documentation written as its text alone:
/// ``[`Kv`]`` and ``[`Kv`](crate::Kv)`` are `` `Kv` ``, and `[put](Kv::put)`
/// is `put`. A link to an `http` or `https` address is kept.
fn links(text: &str) -> String {
    let code_to = |from| code(from).and_then(|(kept, after)| Some((kept, target(after)?)));
    let words_to = |from| words(from).and_then(|(kept, after)| Some((kept, target(after)?)));
    let code_alone =
        |from| code(from).filter(|(_, after): &(&str, &str)| !after.starts_with(['(', '[']));
    let text = rewritten(text, &code_to);
    let text = rewritten(&text, &words_to);
    rewritten(&text, &code_alone)
}

/// `text` with each link that `link` reads replaced by what it keeps.
/// `link` is handed the text from a `[` on, and answers what to keep and
/// the text after the link. A `[` within a code span, as in `` `[` ``, is
/// a character shown and starts no link.
fn rewritten<'a>(text: &'a str, link: &dyn Fn(&'a str) -> Option<(&'a str, &'a str)>) -> String {
    let spans = code_spans(text);
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let place = text.len().saturating_sub(from.len());
        if spans.iter().any(|span| span.contains(&place)) {
            out.push('[');
            rest = from.get(1..).unwrap_or_default();
        } else if let Some((kept, after)) = link(from) {
            out.push_str(kept);
            rest = after;
        } else {
            out.push('[');
            rest = from.get(1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    out
}

/// The bytes of `text` within code spans, as `CommonMark` reads them: a run
/// of backticks opens one that the next run of the same length closes, and
/// a run that nothing closes is backticks shown.
fn code_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut runs = Vec::new();
    let mut at = 0;
    while let Some(start) = text.get(at..).and_then(|rest| rest.find('`')) {
        let start = at + start;
        let length = text
            .get(start..)
            .map_or(0, |rest| rest.len() - rest.trim_start_matches('`').len());
        runs.push((start, length));
        at = start + length;
    }
    let mut spans = Vec::new();
    let mut open = 0;
    while let Some(&(start, length)) = runs.get(open) {
        let close = runs
            .iter()
            .enumerate()
            .skip(open + 1)
            .find(|(_, run)| run.1 == length);
        if let Some((index, &(end, _))) = close {
            spans.push(start..end + length);
            open = index + 1;
        } else {
            open += 1;
        }
    }
    spans
}

/// The code a link's text is, with its marks, and what follows the `]`:
/// ``[`Kv`]``.
fn code(from: &str) -> Option<(&str, &str)> {
    let inner = from.strip_prefix("[`")?;
    let end = inner.find(['`', ']']).filter(|end| *end > 0)?;
    let after = inner.get(end..)?.strip_prefix("`]")?;
    Some((from.get(1..end + 3)?, after))
}

/// The words a link's text is, and what follows the `]`: `[put]`.
fn words(from: &str) -> Option<(&str, &str)> {
    let inner = from.strip_prefix('[')?;
    let end = inner.find([']', '`']).filter(|end| *end > 0)?;
    let after = inner.get(end..)?.strip_prefix(']')?;
    Some((inner.get(..end)?, after))
}

/// What follows a link's target, when the target is written and is no
/// `http` or `https` address: `(crate::Kv)`.
fn target(after: &str) -> Option<&str> {
    let inside = after.strip_prefix('(')?;
    if inside.starts_with("http://") || inside.starts_with("https://") {
        return None;
    }
    inside.split_once(')').map(|(_, rest)| rest)
}

/// Every crate with a library that has no README, and every crate whose
/// README is not what [`from_doc`] makes of its crate doc, one sentence for
/// each. A crate whose row says its README is written by hand is asked only
/// to have one. A crate with no library, a fuzz harness or a probe, is a
/// program nobody takes, and is asked for none.
///
/// # Errors
///
/// When a README or a root source cannot be read.
pub fn findings<L: Ord>(table: &Table<L>, workspace: &Workspace) -> Result<Vec<String>, ReadError> {
    findings_by(&table.ranked(), workspace)
}

/// [`findings`], over the table's facts.
fn findings_by(table: &Facts, workspace: &Workspace) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let Some(library) = &package.library else {
            continue;
        };
        let directory = workspace.label(&package.directory);
        let readme = package.directory.join("README.md");
        if !readme.is_file() {
            found.push(format!(
                "{directory}/README.md is missing; every crate with a library has a README"
            ));
            continue;
        }
        let row = table.row(&package.name);
        if row.is_some_and(|row| row.readme == Readme::ByHand) {
            continue;
        }
        let depth = Path::new(&directory).components().count();
        let framework = row.is_some_and(|row| row.framework);
        if read(&readme)? != from_doc(&package.name, &read(library)?, depth, framework) {
            found.push(format!(
                "{directory}/README.md is not what the crate doc of {} says; write it again with `cargo run -p lunarlight-arch -- readme {directory}`",
                workspace.label(library)
            ));
        }
    }
    Ok(found)
}

/// The one PHP package, which declares the classes of ext-lunarlight for an
/// analysis and an editor. PHP has the components through the extension
/// alone, so `packages/php` holds no other package.
const STUBS: &str = "packages/php/lunarlight";

/// Each package someone installs that has no README beside its manifest,
/// one sentence for each: the PHP stubs package, beside its
/// `composer.json`, and every TypeScript package under `packages/ts` that is
/// not private, beside its `package.json`. This is Lunarlight's layout; a
/// repository without either has none.
///
/// # Errors
///
/// When a directory or a file cannot be read.
pub fn packages(root: &Path) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    let stubs = root.join(STUBS);
    if stubs.join("composer.json").is_file() && !stubs.join("README.md").is_file() {
        found.push(missing(root, &stubs));
    }
    let typescript = root.join("packages").join("ts");
    if !typescript.is_dir() {
        return Ok(found);
    }
    for package in entries(&typescript)? {
        let described = package.join("package.json");
        if !described.is_file() || package.join("README.md").is_file() {
            continue;
        }
        if published(&read(&described)?) {
            found.push(missing(root, &package));
        }
    }
    Ok(found)
}

/// The sentence that names `package`'s missing README by its path from `root`.
fn missing(root: &Path, package: &Path) -> String {
    format!(
        "{}/README.md is missing; every package that is installed has a README",
        package.strip_prefix(root).unwrap_or(package).display()
    )
}

/// Whether a `package.json` describes a package someone installs: one that
/// is not private. A file that is not JSON describes nothing.
fn published(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|described| {
        described
            .get("private")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
    })
}

#[cfg(test)]
mod tests;
