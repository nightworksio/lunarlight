//! The gate before a live test: one that reaches a real service runs only
//! where what it needs is there, and is otherwise skipped, naming what was
//! missing.
//!
//! A live test needs credentials and a service it can reach, which a
//! contributor's machine and a fork's CI do not have. Failing there says
//! nothing about the code; passing there says what is not so. So each check
//! names what it needs, [`Gate::verdict`] says whether it runs, and a skip
//! carries the names of what was missing: the variables, and the hosts that
//! could not be reached. Where a run must not skip, as in the CI job whose
//! purpose is the live checks, [`Gate::strict`] turns a skip into a refusal.
//!
//! Nothing here reads the environment or the network. The variables are a
//! map the caller hands over, read once at the start of the run, and
//! whether a host is reachable is a function the caller hands over too, so
//! the gate itself is tested with neither.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

/// The variables a run of live checks was started with, read once.
///
/// A variable set empty counts as unset, as CI sets a secret its
/// environment does not hold. The values are often credentials, so its
/// `Debug` shows the names alone.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Variables {
    vars: BTreeMap<String, String>,
}

impl Variables {
    /// The variables `vars`, with every one whose value is empty left out.
    #[must_use]
    pub fn of<N: Into<String>, V: Into<String>>(vars: impl IntoIterator<Item = (N, V)>) -> Self {
        Self {
            vars: vars
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .filter(|(_, value)| !value.is_empty())
                .collect(),
        }
    }

    /// Each of `needs` that is not set, in the order they are named.
    #[must_use]
    pub fn missing<'a>(&self, needs: &[&'a str]) -> Vec<&'a str> {
        needs
            .iter()
            .copied()
            .filter(|name| !self.vars.contains_key(*name))
            .collect()
    }

    /// The value of `name`, where it is set. It may be a credential: it is
    /// for the request the check sends, and for nothing it prints.
    #[must_use]
    pub fn expose(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }
}

/// Shows the names of the variables, never their values.
impl fmt::Debug for Variables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Variables")
            .field(&self.vars.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// One live check: its name, the variables it needs and the hosts it
/// reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Check<'a> {
    /// The name a filter matches and a summary shows, such as
    /// `<service>::<what it proves>`.
    pub name: &'a str,
    /// The variables it needs, each a secret or a setting; it is skipped
    /// where any is unset or empty.
    pub needs: &'a [&'a str],
    /// The hosts it reaches; it is skipped where any cannot be reached.
    pub hosts: &'a [&'a str],
}

/// What a check that did not run was missing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Missing<'a> {
    /// The variables that were not set.
    pub vars: Vec<&'a str>,
    /// The hosts that could not be reached.
    pub hosts: Vec<&'a str>,
}

/// `B, C not set; db.example not reachable`: what was missing, and nothing
/// of any value.
impl fmt::Display for Missing<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.vars.is_empty() {
            write!(f, "{} not set", self.vars.join(", "))?;
        }
        if !self.vars.is_empty() && !self.hosts.is_empty() {
            f.write_str("; ")?;
        }
        if !self.hosts.is_empty() {
            write!(f, "{} not reachable", self.hosts.join(", "))?;
        }
        Ok(())
    }
}

/// Whether a check runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict<'a> {
    /// Everything it needs is there.
    Run,
    /// It is skipped, for want of what [`Missing`] names.
    Skip(Missing<'a>),
    /// It cannot run and must: the gate is strict. A test fails with it.
    Refuse(Missing<'a>),
}

impl fmt::Display for Verdict<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run => f.write_str("runs"),
            Self::Skip(missing) => write!(f, "skipped: {missing}"),
            Self::Refuse(missing) => write!(f, "cannot run, and must: {missing}"),
        }
    }
}

/// What decides whether each check of a run runs.
pub struct Gate<'g> {
    vars: &'g Variables,
    reachable: &'g dyn Fn(&str) -> bool,
    strict: bool,
}

impl<'g> Gate<'g> {
    /// A gate over `vars`, which asks `reachable` whether a host can be
    /// reached. A check that cannot run is skipped.
    #[must_use]
    pub fn new(vars: &'g Variables, reachable: &'g dyn Fn(&str) -> bool) -> Self {
        Self {
            vars,
            reachable,
            strict: false,
        }
    }

    /// The same gate, refusing a check that cannot run where `strict`, so
    /// that a run whose purpose is the live checks fails rather than
    /// passes with none of them run.
    #[must_use]
    pub const fn strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Whether `check` runs. A host is asked after the variables, and only
    /// where every variable is set, so a run without credentials reaches
    /// out to nothing.
    #[must_use]
    pub fn verdict<'a>(&self, check: &Check<'a>) -> Verdict<'a> {
        let vars = self.vars.missing(check.needs);
        let hosts = if vars.is_empty() {
            check
                .hosts
                .iter()
                .copied()
                .filter(|host| !(self.reachable)(host))
                .collect()
        } else {
            Vec::new()
        };
        if vars.is_empty() && hosts.is_empty() {
            return Verdict::Run;
        }
        let missing = Missing { vars, hosts };
        if self.strict {
            Verdict::Refuse(missing)
        } else {
            Verdict::Skip(missing)
        }
    }
}

impl fmt::Debug for Gate<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gate")
            .field("vars", self.vars)
            .field("strict", &self.strict)
            .finish_non_exhaustive()
    }
}

/// What became of one check in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// It ran and held.
    Passed,
    /// It ran and did not hold, or could not run and had to.
    Failed,
    /// It did not run, for want of what is missing.
    Skipped(Missing<'a>),
    /// A filter left it out.
    NotRun,
}

impl Outcome<'_> {
    /// The outcome as a summary writes it.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            Self::Passed => "passed".to_owned(),
            Self::Failed => "**failed**".to_owned(),
            Self::Skipped(missing) => format!("skipped: {missing}"),
            Self::NotRun => "not run: filtered out".to_owned(),
        }
    }
}

/// The outcome of `check` under `gate`, where `finished` says whether it
/// held, for each that ran.
#[must_use]
pub fn outcome<'a>(gate: &Gate<'_>, check: &Check<'a>, finished: Option<bool>) -> Outcome<'a> {
    match (finished, gate.verdict(check)) {
        (Some(true), _) => Outcome::Passed,
        (Some(false), _) | (None, Verdict::Refuse(_)) => Outcome::Failed,
        (None, Verdict::Skip(missing)) => Outcome::Skipped(missing),
        (None, Verdict::Run) => Outcome::NotRun,
    }
}

/// A Markdown table of every check's outcome under the heading `title`, as
/// a CI step's summary shows it.
#[must_use]
pub fn summary(title: &str, outcomes: &[(&str, Outcome<'_>)]) -> String {
    let mut summary = format!("## {title}\n\n| Check | Outcome |\n|-------|---------|\n");
    for (name, outcome) in outcomes {
        // Writing to a `String` does not fail.
        let _ = writeln!(summary, "| `{name}` | {} |", outcome.said());
    }
    summary.push('\n');
    summary
}

#[cfg(test)]
mod tests;
