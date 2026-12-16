//! What the command line asks for.

use lunarlight_named::{Budget, nearest};

use crate::{Smoke, Test};

/// How the command is written: the options every tier takes, then each
/// tier's own.
pub const USAGE: &str =
    "usage: lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [<option>...]
  smoke [--no-typos] [--no-workflows] [-- <command>...]
  test [-- <command>...]";

/// The tiers this checks.
const TIERS: [&str; 2] = ["smoke", "test"];

/// The options every tier takes.
const COMMON: [&str; 2] = ["--manifest", "--sarif"];

/// What one run is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The manifest of the tools' pins, relative to the directory checked,
    /// or nothing for the kit's own, which the command carries.
    pub manifest: Option<String>,
    /// Where the SARIF log is written, relative to the directory checked,
    /// if anywhere.
    pub sarif: Option<String>,
    /// The tier run, with what it is asked to run.
    pub tier: Tier,
}

/// A tier, with what it is asked to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tier {
    /// What is checked before anything is built.
    Smoke(Smoke),
    /// The project's suite.
    Test(Test),
}

impl Tier {
    /// The tier `name` names, as it runs where nothing more is asked.
    fn named(name: &str) -> Option<Self> {
        match name {
            "smoke" => Some(Self::Smoke(Smoke {
                typos: true,
                workflows: true,
                commands: Vec::new(),
            })),
            "test" => Some(Self::Test(Test::default())),
            _ => None,
        }
    }

    /// The tier's name, as the command line writes it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Smoke(_) => "smoke",
            Self::Test(_) => "test",
        }
    }

    /// The options the tier takes of its own, `--` among them.
    const fn known(&self) -> &'static [&'static str] {
        match self {
            Self::Smoke(_) => &["--no-typos", "--no-workflows", "--"],
            Self::Test(_) => &["--"],
        }
    }

    /// The tier as `option` asks, which may take the word after it from
    /// `words`, or why it cannot be read.
    fn read<'a>(
        &mut self,
        option: &str,
        _words: &mut impl Iterator<Item = &'a str>,
    ) -> Result<(), String> {
        match (self, option) {
            (Self::Smoke(smoke), "--no-typos") => smoke.typos = false,
            (Self::Smoke(smoke), "--no-workflows") => smoke.workflows = false,
            (tier, other) => {
                let what = format!("no option of `{}`", tier.name());
                let known: Vec<&str> = COMMON.iter().chain(tier.known()).copied().collect();
                return Err(refused(other, &what, &known));
            }
        }
        Ok(())
    }

    /// The tier with `rest`, every word after `--`, or why it cannot be
    /// read: a tier whose commands are all it runs is handed at least one,
    /// since one that runs nothing has proved nothing.
    fn rest(&mut self, rest: Vec<String>) -> Result<(), String> {
        match self {
            Self::Smoke(smoke) => smoke.commands = rest,
            Self::Test(_) if rest.is_empty() => return Err(empty(self.name())),
            Self::Test(test) => test.commands = rest,
        }
        Ok(())
    }
}

/// What `arguments`, the command line after the program's name, ask for,
/// or why they cannot be read, the usage with it. The first is the tier.
/// Every word after `--` is the tier's: for `smoke` and `test`, each is one
/// of the project's own commands. A tier or an option there is not is refused with
/// the one it most likely meant, where one is near it.
///
/// # Errors
///
/// What is wrong with the arguments, followed by [`USAGE`].
pub fn options<S: AsRef<str>>(arguments: &[S]) -> Result<Options, String> {
    let mut words = arguments.iter().map(AsRef::as_ref);
    let tier = match words.next() {
        Some(name) => {
            Tier::named(name).ok_or_else(|| refused(name, "no tier this checks", &TIERS))?
        }
        None => return Err(USAGE.to_owned()),
    };
    let mut options = Options {
        manifest: None,
        sarif: None,
        tier,
    };
    while let Some(word) = words.next() {
        match word {
            "--manifest" => options.manifest = Some(file(word, words.next())?),
            "--sarif" => options.sarif = Some(file(word, words.next())?),
            "--" => options
                .tier
                .rest(words.by_ref().map(str::to_owned).collect())?,
            other => options.tier.read(other, &mut words)?,
        }
    }
    Ok(options)
}

/// Why `word` is refused, as `what`, with the one of `known` it most likely
/// meant, and the usage.
fn refused(word: &str, what: &str, known: &[&str]) -> String {
    match nearest(word, known.iter().copied(), Budget::STANDARD) {
        Some(meant) => format!("`{word}` is {what}; did you mean `{meant}`?\n{USAGE}"),
        None => format!("`{word}` is {what}\n{USAGE}"),
    }
}

/// Why `--` is refused where it ends the arguments of `tier`.
fn empty(tier: &str) -> String {
    format!("`--` hands `{tier}` no command\n{USAGE}")
}

/// The file the option `option` names, which is the word after it.
fn file(option: &str, named: Option<&str>) -> Result<String, String> {
    named
        .map(str::to_owned)
        .ok_or_else(|| format!("{option} names no file\n{USAGE}"))
}

#[cfg(test)]
mod tests;
