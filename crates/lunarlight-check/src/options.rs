//! What the command line asks for.

use std::time::Duration;

use lunarlight_named::{Budget, nearest};
use lunarlight_said::Message;

use crate::{
    Cassettes, Coverage, Fuzz, History, Install, Messages, Mutants, Smoke, Test, Vectors, refusals,
};

/// How the command is written: the options every tier takes, then each
/// tier's own. Its words are a message, and what is typed is the same in
/// every language.
#[must_use]
pub const fn usage() -> Message<'static> {
    refusals::usage()
}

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
const COMMON: [&str; 5] = [
    "--manifest",
    "--sarif",
    "--code-quality",
    "--timeout",
    LANGUAGE,
];

/// The option that names the language the command speaks.
pub(crate) const LANGUAGE: &str = "--language";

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
    /// How long each tool may run before it is ended, if it has a bound.
    pub timeout: Option<Duration>,
    /// The language the command speaks, as it was written, or nothing where
    /// the arguments name none. Whether there is one is for the run to say.
    pub language: Option<String>,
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

/// Why the arguments cannot be read. Its `Display` is the sentence alone, in
/// English; [`usage`] says how the command is written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OptionsError {
    /// They name no tier.
    NoTier,
    /// The first is no tier.
    UnknownTier {
        /// The word.
        name: String,
        /// The tier it most likely meant, where one is near it.
        meant: Option<&'static str>,
    },
    /// An option the tier does not take.
    UnknownOption {
        /// The tier.
        tier: &'static str,
        /// The word.
        option: String,
        /// The option it most likely meant, where one is near it.
        meant: Option<&'static str>,
    },
    /// An option is the last word, and takes one after it.
    NoValue {
        /// The option.
        option: &'static str,
        /// What it names.
        names: Named,
    },
    /// The word is no commit, since it starts with `-`.
    NotACommit(String),
    /// The word is no whole number of seconds above nought.
    NotSeconds(String),
    /// The word is no share in percent.
    NotAFloor(String),
    /// The word is no language the command speaks.
    NotALanguage(String),
    /// What `--secret-from` names is no variable's name. The word is not
    /// held: where it is no name, it may be the secret itself.
    NotAVariable,
    /// Nothing follows the `--` of a tier that takes words after it.
    NoCommand {
        /// The tier.
        tier: &'static str,
    },
    /// The tier takes no words after `--`.
    TakesNoCommand {
        /// The tier.
        tier: &'static str,
    },
    /// The tier is not handed what it cannot run without.
    Lacks {
        /// The tier.
        tier: &'static str,
        /// What it lacks.
        what: Needed,
    },
}

/// What an option names with the word after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Named {
    /// A command.
    Command,
    /// A commit.
    Commit,
    /// Several commits, as `git log` takes them.
    Commits,
    /// A file, or a directory.
    File,
    /// A language.
    Language,
    /// A number.
    Number,
    /// A share in percent.
    Share,
    /// A variable of the job.
    Variable,
}

impl Named {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Command => refusals::names_command(),
            Self::Commit => refusals::names_commit(),
            Self::Commits => refusals::names_commits(),
            Self::File => refusals::names_file(),
            Self::Language => refusals::names_language(),
            Self::Number => refusals::names_number(),
            Self::Share => refusals::names_share(),
            Self::Variable => refusals::names_variable(),
        }
    }
}

/// What a tier cannot run without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Needed {
    /// The runner, by `--runner`.
    Runner,
    /// A component after `--`.
    Component,
    /// A directory after `--`.
    Directory,
    /// A tool after `--`.
    Tool,
}

impl Needed {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Runner => refusals::needs_runner(),
            Self::Component => refusals::needs_component(),
            Self::Directory => refusals::needs_directory(),
            Self::Tool => refusals::needs_tool(),
        }
    }
}

impl OptionsError {
    /// The reason's name, in `snake_case`, whatever the sentence is worded
    /// as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoTier => "no_tier",
            Self::UnknownTier { .. } => "unknown_tier",
            Self::UnknownOption { .. } => "unknown_option",
            Self::NoValue { .. } => "no_value",
            Self::NotACommit(_) => "not_a_commit",
            Self::NotSeconds(_) => "not_seconds",
            Self::NotAFloor(_) => "not_a_floor",
            Self::NotALanguage(_) => "not_a_language",
            Self::NotAVariable => "not_a_variable",
            Self::NoCommand { .. } => "no_command",
            Self::TakesNoCommand { .. } => "takes_no_command",
            Self::Lacks { .. } => "lacks",
        }
    }
}

impl OptionsError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::NoTier => refusals::options_no_tier(),
            Self::UnknownTier { name, meant } => {
                meaning(refusals::options_unknown_tier(name), *meant)
            }
            Self::UnknownOption {
                tier,
                option,
                meant,
            } => meaning(refusals::options_unknown_option(option, tier), *meant),
            Self::NoValue { option, names } => {
                refusals::options_no_value(option, &names.message()).into_owned()
            }
            Self::NotACommit(named) => refusals::options_not_a_commit(named),
            Self::NotSeconds(named) => refusals::options_not_seconds(named),
            Self::NotAFloor(named) => refusals::options_not_a_floor(named),
            Self::NotALanguage(named) => refusals::options_not_a_language(named),
            Self::NotAVariable => refusals::options_not_a_variable(),
            Self::NoCommand { tier } => refusals::options_no_command(tier),
            Self::TakesNoCommand { tier } => refusals::options_takes_no_command(tier),
            Self::Lacks { tier, what } => {
                refusals::options_lacks(tier, &what.message()).into_owned()
            }
        }
    }
}

/// `reason`, with the word it most likely `meant` after it, if there is one.
fn meaning(reason: Message<'_>, meant: Option<&str>) -> Message<'static> {
    match meant {
        Some(meant) => refusals::options_meant(&reason, meant).into_owned(),
        None => reason.into_owned(),
    }
}

lunarlight_said::says!(OptionsError);

impl std::error::Error for OptionsError {}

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

    /// What the tier is not handed and cannot run without.
    const fn lacks(&self) -> Option<Needed> {
        match self {
            Self::Vectors(vectors) if vectors.runner.is_none() => Some(Needed::Runner),
            Self::Vectors(vectors) if vectors.components.is_empty() => Some(Needed::Component),
            Self::Cassettes(cassettes) if cassettes.directories.is_empty() => {
                Some(Needed::Directory)
            }
            Self::Install(install) if install.tools.is_empty() => Some(Needed::Tool),
            _ => None,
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
    ) -> Result<(), OptionsError> {
        match (self, option) {
            (Self::Smoke(smoke), "--no-typos") => smoke.typos = false,
            (Self::Smoke(smoke), "--no-workflows") => smoke.workflows = false,
            (Self::Coverage(coverage), "--floor") => coverage.floor = floor(words.next())?,
            (Self::Coverage(coverage), "--report") => {
                coverage.report = file("--report", words.next())?;
            }
            (Self::History(history), "--log-opts") => {
                history.log_opts = Some(word("--log-opts", Named::Commits, words.next())?);
            }
            (Self::Vectors(vectors), "--runner") => {
                vectors.runner = Some(word("--runner", Named::Command, words.next())?);
            }
            (Self::Vectors(vectors), "--directory") => {
                vectors.directory = file("--directory", words.next())?;
            }
            (Self::Messages(messages), "--write") => messages.write = true,
            (Self::Messages(messages), "--strict") => messages.strict = true,
            (Self::Messages(messages), "--since") => {
                messages.since = Some(commit("--since", words.next())?);
            }
            (Self::Cassettes(cassettes), "--secret-from") => {
                cassettes.variables.push(variable(words.next())?);
            }
            (Self::Fuzz(fuzz), "--seconds") => {
                fuzz.seconds = seconds("--seconds", words.next())?.to_string();
            }
            (Self::Fuzz(fuzz), "--base") => fuzz.base = Some(commit("--base", words.next())?),
            (Self::Mutants(mutants), "--base") => {
                mutants.base = Some(commit("--base", words.next())?);
            }
            (tier, other) => {
                let known = COMMON.iter().chain(tier.known()).copied();
                return Err(OptionsError::UnknownOption {
                    tier: tier.name(),
                    option: other.to_owned(),
                    meant: nearest(other, known, Budget::STANDARD),
                });
            }
        }
        Ok(())
    }

    /// The tier with `rest`, every word after `--`, or why it cannot be
    /// read: supply-chain and secrets take none, and a tier but smoke,
    /// whose own checks run beside them, is handed at least one, since
    /// commands put in place of its own that are none prove nothing.
    fn rest(&mut self, rest: Vec<String>) -> Result<(), OptionsError> {
        let tier = self.name();
        match self {
            Self::SupplyChain | Self::History(_) | Self::Fuzz(_) => {
                return Err(OptionsError::TakesNoCommand { tier });
            }
            Self::Smoke(smoke) => smoke.commands = rest,
            _ if rest.is_empty() => return Err(OptionsError::NoCommand { tier }),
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
/// or why they cannot be read. The first is the tier.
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
/// [`OptionsError`], what is wrong with the arguments.
pub fn options<S: AsRef<str>>(arguments: &[S]) -> Result<Options, OptionsError> {
    let mut words = arguments.iter().map(AsRef::as_ref);
    let tier = match words.next() {
        Some(name) => Tier::named(name).ok_or_else(|| OptionsError::UnknownTier {
            name: name.to_owned(),
            meant: nearest(name, TIERS, Budget::STANDARD),
        })?,
        None => return Err(OptionsError::NoTier),
    };
    let mut options = Options {
        manifest: None,
        sarif: None,
        code_quality: None,
        timeout: None,
        language: None,
        tier,
    };
    while let Some(word) = words.next() {
        match word {
            "--manifest" => options.manifest = Some(file("--manifest", words.next())?),
            "--sarif" => options.sarif = Some(file("--sarif", words.next())?),
            "--code-quality" => {
                options.code_quality = Some(file("--code-quality", words.next())?);
            }
            "--timeout" => {
                let most = seconds("--timeout", words.next())?;
                options.timeout = Some(Duration::from_secs(u64::from(most)));
            }
            LANGUAGE => {
                options.language = Some(self::word(LANGUAGE, Named::Language, words.next())?);
            }
            "--" => options
                .tier
                .rest(words.by_ref().map(str::to_owned).collect())?,
            other => options.tier.read(other, &mut words)?,
        }
    }
    match options.tier.lacks() {
        Some(what) => Err(OptionsError::Lacks {
            tier: options.tier.name(),
            what,
        }),
        None => Ok(options),
    }
}

/// The word after `option`, which names one of `names`.
fn word(option: &'static str, names: Named, given: Option<&str>) -> Result<String, OptionsError> {
    given
        .map(str::to_owned)
        .ok_or(OptionsError::NoValue { option, names })
}

/// The seconds `option` names, a whole number above nought.
fn seconds(option: &'static str, named: Option<&str>) -> Result<u32, OptionsError> {
    let named = word(option, Named::Number, named)?;
    match named.parse() {
        Ok(seconds) if seconds > 0 => Ok(seconds),
        _ => Err(OptionsError::NotSeconds(named)),
    }
}

/// The commit `option` names. A word that starts with `-` is refused: git
/// is handed it where it takes a commit, and would read it as an option.
fn commit(option: &'static str, named: Option<&str>) -> Result<String, OptionsError> {
    let named = word(option, Named::Commit, named)?;
    if named.starts_with('-') {
        return Err(OptionsError::NotACommit(named));
    }
    Ok(named)
}

/// The variable `--secret-from` names, by the name a shell gives one: a
/// letter or `_` first, then letters, digits and `_`. A value is never
/// written on the command line, where a log and a listing of processes
/// show it.
fn variable(named: Option<&str>) -> Result<String, OptionsError> {
    let named = word("--secret-from", Named::Variable, named)?;
    let mut characters = named.chars();
    let first = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    if first && characters.all(|rest| rest.is_ascii_alphanumeric() || rest == '_') {
        Ok(named)
    } else {
        Err(OptionsError::NotAVariable)
    }
}

/// The floor `--floor` names, a share in percent from 0 to 100.
fn floor(named: Option<&str>) -> Result<String, OptionsError> {
    let named = word("--floor", Named::Share, named)?;
    match named.parse::<f64>() {
        Ok(share) if (0.0..=100.0).contains(&share) => Ok(named),
        _ => Err(OptionsError::NotAFloor(named)),
    }
}

/// The file `option` names, which is the word after it.
fn file(option: &'static str, named: Option<&str>) -> Result<String, OptionsError> {
    word(option, Named::File, named)
}

#[cfg(test)]
mod tests;
