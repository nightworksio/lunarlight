//! SPEC 2.1, principle 5: every public error of a crate converts into a
//! `Problem`, and nothing forces the crate of problems on a crate's user.
//!
//! A caller that maps each error it meets to a `Problem` meets an error
//! with no conversion as a hole it fills by hand, in words of its own. So a
//! crate with a public error, whether a core crate, a backend, an adapter or a
//! host, has a feature named `problem` that turns on the optional crate of problems, and
//! each of its public errors implements `Explain`.
//!
//! A crate of a layer below the crate of problems cannot name it, so the
//! crate of problems names the crate instead, either always or behind a
//! feature of the crate's short name that turns on nothing else, and explains
//! each of its public errors in a file of that name.

use std::path::Path;

use crate::source::{Finding, Rule, read};
use crate::workspace::{Kind, Package, ReadError, Workspace};

use super::{Implemented, Item, Surveyed, implemented, is_error};

/// The crate of problems, by its name without the table's prefix: the crate
/// that declares `Explain`, and the feature of a crate that converts its
/// errors.
const PROBLEM: &str = "problem";

/// The trait that converts an error into a `Problem`.
const EXPLAIN: &str = "Explain";

/// The crates whose errors need no conversion, each by its name
/// without the table's prefix, with the reason.
pub(super) const UNEXPLAINED: &[(&str, &str)] = &[
    (
        "testkit",
        "it is test tooling: its errors fail the test that meets them, and no user maps them to a problem",
    ),
    (
        PROBLEM,
        "it defines the model: `Explain` and `Problem` are its own, and an error of a problem's own making has nothing to convert into",
    ),
    (
        "bridge",
        "what it answers a binding with is a failure of another crate's, which that crate explains",
    ),
    (
        "php",
        "its errors are classes of PHP's, whose users read what is explained from the class",
    ),
    (
        "check",
        "it is a command: whoever runs it reads its errors where it prints them, and no program maps one",
    ),
    (
        "shots",
        "it is a command: whoever runs it reads its errors where it prints them, and no program maps one",
    ),
];

/// Every place a crate's public errors are not explained.
///
/// A crate of the table's prefix and [`PROBLEM`] is the crate of problems;
/// a workspace without one has nothing to explain into, and nothing is
/// found. A crate in [`UNEXPLAINED`] is passed over, and so is tooling.
///
/// The `impl`s are matched to an error by the type's last name, so two
/// public errors of one crate that share a name are explained by one
/// `impl` as far as this rule sees. Whether an `impl` is compiled only with
/// the feature is not looked at: the crate of problems is an optional
/// dependency, which the graph's rules hold, so an `impl` outside the
/// feature does not build without it.
///
/// # Errors
///
/// When a crate's source or manifest cannot be read.
pub(super) fn findings(
    workspace: &Workspace,
    crates: &[Surveyed<'_>],
    prefix: &str,
) -> Result<Vec<Finding>, ReadError> {
    let problem = format!("{prefix}{PROBLEM}");
    let Some(explaining) = crates.iter().find(|read| read.package.name == problem) else {
        return Ok(Vec::new());
    };
    let (explainer, rank) = (explaining.package, explaining.row.rank);
    let mut found = Vec::new();
    for Surveyed {
        package,
        row,
        items,
        ..
    } in crates
    {
        let short = package.name.strip_prefix(prefix).unwrap_or(&package.name);
        if UNEXPLAINED.iter().any(|(name, _)| *name == short) {
            continue;
        }
        let impls: Vec<(&Item, Implemented)> = items
            .iter()
            .filter(|item| item.keyword == "impl")
            .map(|item| (item, implemented(item)))
            .collect();
        let errors: Vec<&Item> = items
            .iter()
            .filter(|item| item.public && matches!(item.keyword.as_str(), "struct" | "enum"))
            .filter(|item| is_error(item, &impls))
            .collect();
        if errors.is_empty() {
            continue;
        }
        if row.rank < rank {
            found.extend(named_by(workspace, explainer, package, short)?);
            let file = Path::new("src").join(short);
            let own = |item: &&Item| {
                let written = Path::new(&item.file);
                written
                    .strip_prefix(workspace.label(&explainer.directory))
                    .is_ok_and(|inner| inner.with_extension("") == file || inner.starts_with(&file))
            };
            let theirs: Vec<&Item> = explaining.items.iter().filter(own).collect();
            let place = format!("`{problem}`'s `src/{short}.rs`");
            found.extend(unexplained(&errors, &theirs, &place));
        } else {
            found.extend(featured(workspace, package, &problem)?);
            let place = "this crate, under its `problem` feature".to_owned();
            found.extend(unexplained(
                &errors,
                &items.iter().collect::<Vec<_>>(),
                &place,
            ));
        }
    }
    Ok(found)
}

/// A finding for each of `errors` that no `impl Explain` among `items`
/// is for, which says to write one in `place`.
fn unexplained(errors: &[&Item], items: &[&Item], place: &str) -> Vec<Finding> {
    let explained: Vec<String> = items
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(|item| implemented(item))
        .filter(|implemented| implemented.trait_name.as_deref() == Some(EXPLAIN))
        .map(|implemented| implemented.self_name)
        .collect();
    errors
        .iter()
        .filter(|error| !explained.contains(&error.name))
        .map(|error| {
            let name = &error.name;
            error.finding(Rule::Explained, format!(
                "`{name}` is a public error that does not convert into a problem; implement `{EXPLAIN}` for it in {place}, so a caller that maps every error to a problem finds no hole"
            ))
        })
        .collect()
}

/// What is wrong with a crate's `problem` feature: it is missing, it
/// does not turn on the crate of problems, or it turns on more than that
/// and the same feature of the crate's dependencies.
fn featured(
    workspace: &Workspace,
    package: &Package,
    problem: &str,
) -> Result<Vec<Finding>, ReadError> {
    let wanted = format!("dep:{problem}");
    let what = match package.features.get(PROBLEM) {
        None => format!(
            "has public errors and no `{PROBLEM}` feature; add `{PROBLEM} = [\"{wanted}\"]` with `{problem}` an optional dependency, and explain each error under it"
        ),
        Some(turned) if !turned.contains(&wanted) => format!(
            "has a `{PROBLEM}` feature that does not turn on `{wanted}`; the feature is where the crate's errors convert into a problem"
        ),
        Some(turned) => {
            let other: Vec<&str> = turned
                .iter()
                .filter(|entry| **entry != wanted && !turns_on_problem(entry))
                .map(String::as_str)
                .collect();
            if other.is_empty() {
                return Ok(Vec::new());
            }
            format!(
                "has a `{PROBLEM}` feature that turns on `{}`; it turns on `{wanted}` and the `{PROBLEM}` feature of the crate's dependencies, nothing else, so explaining a problem brings in nothing more",
                other.join("`, `")
            )
        }
    };
    Ok(vec![at_feature(workspace, package, PROBLEM, &what)?])
}

/// Whether a feature's entry turns on the feature of the same name in a
/// dependency: `<crate>/problem`, or `<crate>?/problem`.
fn turns_on_problem(entry: &str) -> bool {
    entry
        .split_once('/')
        .is_some_and(|(_, feature)| feature == PROBLEM)
}

/// What is wrong with how the crate of problems names a crate of a layer
/// below it: not at all, or behind a feature that is not the crate's short
/// name turning on the crate alone.
fn named_by(
    workspace: &Workspace,
    explainer: &Package,
    package: &Package,
    short: &str,
) -> Result<Vec<Finding>, ReadError> {
    let name = &package.name;
    let wanted = format!("dep:{name}");
    let Some(dependency) = explainer
        .dependencies
        .iter()
        .find(|dependency| dependency.name == *name && dependency.kind == Kind::Normal)
    else {
        let what = format!(
            "names no `{name}`, whose public errors it explains; add it as an optional dependency, turned on by a feature `{short} = [\"{wanted}\"]`"
        );
        return Ok(vec![at_feature(workspace, explainer, short, &what)?]);
    };
    if !dependency.optional
        || explainer
            .features
            .get(short)
            .is_some_and(|turned| *turned == [wanted.clone()])
    {
        return Ok(Vec::new());
    }
    let what = format!(
        "turns on `{name}` without a feature `{short} = [\"{wanted}\"]`; a feature of the crate's short name turning on the crate alone is how a caller explains its errors and nothing more"
    );
    Ok(vec![at_feature(workspace, explainer, short, &what)?])
}

/// A finding in `package`'s manifest, at the line that declares `feature`
/// or at its first line when none does.
fn at_feature(
    workspace: &Workspace,
    package: &Package,
    feature: &str,
    what: &str,
) -> Result<Finding, ReadError> {
    let manifest = package.directory.join("Cargo.toml");
    let text = read(&manifest)?;
    let line = text
        .lines()
        .position(|line| {
            line.split_once('=')
                .is_some_and(|(name, _)| name.trim() == feature)
        })
        .map_or(1, |at| at + 1);
    Ok(Finding {
        file: workspace.label(&manifest),
        line,
        rule: Rule::Explained,
        what: format!("`{}` {what}", package.name),
    })
}

#[cfg(test)]
mod tests;
