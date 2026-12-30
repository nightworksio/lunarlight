//! What the command line asks for.

use lunarlight_named::{Budget, nearest};

use crate::{Cassettes, Coverage, Fuzz, History, Install, Messages, Mutants, Smoke, Test, Vectors};

/// How the command is written: the options every tier takes, then each
/// tier's own.
pub const USAGE: &str =
    "usage: lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [--code-quality <file>] [<option>...]
  smoke [--no-typos] [--no-workflows] [-- <command>...]
  test [-- <command>...]
  coverage [--floor <percent>] [--report <file>] [-- <command>...]
  mutants [--base <commit>] [-- <command> <argument>...]
  fuzz [--seconds <seconds>] [--base <commit>]
  supply-chain
  secrets [--log-opts <options>]
  vectors --runner <command> [--directory <directory>] -- <component>...
  messages [--write] [--strict] [--since <commit>] [-- <directory>...]
  cassettes [--secret-from <variable>...] -- <directory>...
  install -- <tool>...";

/// The tiers this checks.
const TIERS: [&str; 11] = [
    "smoke",
    "test",
    "coverage",
    "mutants",
    "fuzz",
    "supply-chain",
    "secrets",
    "vectors",
    "messages",
    "cassettes",
    "install",
];

/// The options every tier takes.
const COMMON: [&str; 3] = ["--manifest", "--sarif", "--code-quality"];

/// What one run is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The manifest of the tools' pins, relative to the directory checked,
    /// or nothing for the kit's own, which the command carries.
    pub manifest: Option<String>,
    /// Where the SARIF log is written, relative to the directory checked,
    /// if anywhere.
    pub sarif: Option<String>,
    /// Where GitLab's Code Quality report is written, relative to the
    /// directory checked, if anywhere.
    pub code_quality: Option<String>,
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
    /// The share of lines the suite runs, held to a floor.
    Coverage(Coverage),
    /// The mutants of a change, each caught by the tests.
    Mutants(Mutants),
    /// Each fuzz target run a while.
    Fuzz(Fuzz),
    /// What the project builds with: its bans, licences, sources and
    /// advisories.
    SupplyChain,
    /// No secret in any commit.
    History(History),
    /// The project's runner held to the shared vectors.
    Vectors(Vectors),
    /// What the project says to people, held to its catalogs.
    Messages(Messages),
    /// No secret of the job, and no credential in a header, in a cassette.
    Cassettes(Cassettes),
    /// No tier: the tools the tiers run, installed at their pins.
    Install(Install),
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
            "coverage" => Some(Self::Coverage(Coverage::default())),
            "mutants" => Some(Self::Mutants(Mutants::default())),
            "fuzz" => Some(Self::Fuzz(Fuzz::default())),
            "supply-chain" => Some(Self::SupplyChain),
            "secrets" => Some(Self::History(History::default())),
            "vectors" => Some(Self::Vectors(Vectors::default())),
            "messages" => Some(Self::Messages(Messages::default())),
            "cassettes" => Some(Self::Cassettes(Cassettes::default())),
            "install" => Some(Self::Install(Install { tools: Vec::new() })),
            _ => None,
        }
    }

    /// The tier's name, as the command line writes it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Smoke(_) => "smoke",
            Self::Test(_) => "test",
            Self::Coverage(_) => "coverage",
            Self::Mutants(_) => "mutants",
            Self::Fuzz(_) => "fuzz",
            Self::SupplyChain => "supply-chain",
            Self::History(_) => "secrets",
            Self::Vectors(_) => "vectors",
            Self::Messages(_) => "messages",
            Self::Cassettes(_) => "cassettes",
            Self::Install(_) => "install",
        }
    }

    /// The options the tier takes of its own, `--` among them.
    const fn known(&self) -> &'static [&'static str] {
        match self {
            Self::Smoke(_) => &["--no-typos", "--no-workflows", "--"],
            Self::Test(_) | Self::Install(_) => &["--"],
            Self::Coverage(_) => &["--floor", "--report", "--"],
            Self::Mutants(_) => &["--base", "--"],
            Self::Fuzz(_) => &["--seconds", "--base"],
            Self::SupplyChain => &[],
            Self::History(_) => &["--log-opts"],
            Self::Vectors(_) => &["--runner", "--directory", "--"],
            Self::Messages(_) => &["--write", "--strict", "--since", "--"],
            Self::Cassettes(_) => &["--secret-from", "--"],
        }
    }

    /// The tier as `option` asks, which may take the word after it from
    /// `words`, or why it cannot be read.
    fn read<'a>(
        &mut self,
        option: &str,
        words: &mut impl Iterator<Item = &'a str>,
    ) -> Result<(), String> {
        match (self, option) {
            (Self::Smoke(smoke), "--no-typos") => smoke.typos = false,
            (Self::Smoke(smoke), "--no-workflows") => smoke.workflows = false,
            (Self::Coverage(coverage), "--floor") => coverage.floor = floor(words.next())?,
            (Self::Coverage(coverage), "--report") => {
                coverage.report = file(option, words.next())?;
            }
            (Self::History(history), "--log-opts") => {
                history.log_opts = Some(
                    words
                        .next()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("--log-opts names no commits\n{USAGE}"))?,
                );
            }
            (Self::Vectors(vectors), "--runner") => {
                vectors.runner = Some(
                    words
                        .next()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("--runner names no command\n{USAGE}"))?,
                );
            }
            (Self::Vectors(vectors), "--directory") => {
                vectors.directory = file(option, words.next())?;
            }
            (Self::Messages(messages), "--write") => messages.write = true,
            (Self::Messages(messages), "--strict") => messages.strict = true,
            (Self::Messages(messages), "--since") => {
                messages.since = Some(commit(option, words.next())?);
            }
            (Self::Cassettes(cassettes), "--secret-from") => {
                cassettes.secret_from.push(variable(words.next())?);
            }
            (Self::Fuzz(fuzz), "--seconds") => fuzz.seconds = seconds(words.next())?,
            (Self::Fuzz(fuzz), "--base") => fuzz.base = Some(commit(option, words.next())?),
            (Self::Mutants(mutants), "--base") => {
                mutants.base = Some(commit(option, words.next())?);
            }
            (tier, other) => {
                let what = format!("no option of `{}`", tier.name());
                let known: Vec<&str> = COMMON.iter().chain(tier.known()).copied().collect();
                return Err(refused(other, &what, &known));
            }
        }
        Ok(())
    }

    /// The tier with `rest`, every word after `--`, or why it cannot be
    /// read: supply-chain and secrets take none, and a tier but smoke,
    /// whose own checks run beside them, is handed at least one, since
    /// commands put in place of its own that are none prove nothing.
    fn rest(&mut self, rest: Vec<String>) -> Result<(), String> {
        let name = self.name();
        match self {
            Self::SupplyChain | Self::History(_) | Self::Fuzz(_) => {
                return Err(format!("`{name}` takes no command\n{USAGE}"));
            }
            Self::Smoke(smoke) => smoke.commands = rest,
            _ if rest.is_empty() => return Err(empty(name)),
            Self::Test(test) => test.commands = rest,
            Self::Coverage(coverage) => coverage.commands = rest,
            Self::Mutants(mutants) => mutants.command = rest,
            Self::Vectors(vectors) => vectors.components = rest,
            Self::Messages(messages) => messages.directories = rest,
            Self::Cassettes(cassettes) => cassettes.directories = rest,
            Self::Install(install) => install.tools = rest,
        }
        Ok(())
    }
}

/// What `arguments`, the command line after the program's name, ask for,
/// or why they cannot be read, the usage with it. The first is the tier.
/// Every word after `--` is the tier's: for `smoke`, `test` and `coverage`,
/// each is one of the project's own commands, and for `mutants` they are
/// the words of the one command, for `vectors` each is a component, for
/// `messages` each is the directory of a catalog, and for `cassettes` each
/// is a directory of cassettes.
///
/// `vectors` is handed its runner and at least one component, `cassettes`
/// at least one directory, and `install` at least one tool, each a word
/// after `--`. A tier or an option
/// there is not is refused with the one it most likely meant, where one is
/// near it.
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
        code_quality: None,
        tier,
    };
    while let Some(word) = words.next() {
        match word {
            "--manifest" => options.manifest = Some(file(word, words.next())?),
            "--sarif" => options.sarif = Some(file(word, words.next())?),
            "--code-quality" => options.code_quality = Some(file(word, words.next())?),
            "--" => options
                .tier
                .rest(words.by_ref().map(str::to_owned).collect())?,
            other => options.tier.read(other, &mut words)?,
        }
    }
    if let Tier::Vectors(vectors) = &options.tier {
        if vectors.runner.is_none() {
            return Err(format!("`vectors` is handed no --runner\n{USAGE}"));
        }
        if vectors.components.is_empty() {
            return Err(format!(
                "`vectors` is handed no component after `--`\n{USAGE}"
            ));
        }
    }
    if matches!(&options.tier, Tier::Cassettes(cassettes) if cassettes.directories.is_empty()) {
        return Err(format!(
            "`cassettes` is handed no directory after `--`\n{USAGE}"
        ));
    }
    if matches!(&options.tier, Tier::Install(install) if install.tools.is_empty()) {
        return Err(format!("`install` is handed no tool after `--`\n{USAGE}"));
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

/// The seconds `--seconds` names, a whole number above nought.
fn seconds(named: Option<&str>) -> Result<String, String> {
    let named = named.ok_or_else(|| format!("--seconds names no number\n{USAGE}"))?;
    match named.parse::<u32>() {
        Ok(seconds) if seconds > 0 => Ok(named.to_owned()),
        _ => Err(format!(
            "`{named}` is no number of seconds: it is a whole number above nought\n{USAGE}"
        )),
    }
}

/// The commit `option` names. A word that starts with `-` is refused: git
/// is handed it where it takes a commit, and would read it as an option.
fn commit(option: &str, named: Option<&str>) -> Result<String, String> {
    match named {
        None => Err(format!("{option} names no commit\n{USAGE}")),
        Some(named) if named.starts_with('-') => Err(format!(
            "`{named}` is no commit: a commit's name does not start with `-`\n{USAGE}"
        )),
        Some(named) => Ok(named.to_owned()),
    }
}

/// The variable `--secret-from` names, by the name a shell gives one: a
/// letter or `_` first, then letters, digits and `_`. A value is never
/// written on the command line, where a log and a listing of processes
/// show it.
fn variable(named: Option<&str>) -> Result<String, String> {
    let named = named.ok_or_else(|| format!("--secret-from names no variable\n{USAGE}"))?;
    let mut characters = named.chars();
    let first = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    if first && characters.all(|rest| rest.is_ascii_alphanumeric() || rest == '_') {
        Ok(named.to_owned())
    } else {
        // The word is not quoted: where it is no name, it may be the
        // secret itself.
        Err(format!(
            "--secret-from names no variable: a name is a letter or `_`, then letters, digits \
             and `_`; the secret is handed to the job, and its variable named here\n{USAGE}"
        ))
    }
}

/// The floor `--floor` names, a share in percent from 0 to 100.
fn floor(named: Option<&str>) -> Result<String, String> {
    let named = named.ok_or_else(|| format!("--floor names no share\n{USAGE}"))?;
    match named.parse::<f64>() {
        Ok(share) if (0.0..=100.0).contains(&share) => Ok(named.to_owned()),
        _ => Err(format!(
            "`{named}` is no floor: it is a share in percent from 0 to 100\n{USAGE}"
        )),
    }
}

/// The file the option `option` names, which is the word after it.
fn file(option: &str, named: Option<&str>) -> Result<String, String> {
    named
        .map(str::to_owned)
        .ok_or_else(|| format!("{option} names no file\n{USAGE}"))
}

#[cfg(test)]
mod tests;
