//! The quality baseline a project that builds on Lunarlight runs in its CI,
//! as one command: `lunarlight-check <tier>`, each tier the one of the
//! kit's reusable workflows by the same name, run as the kit runs it.
//!
//! ```text
//! lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [--code-quality <file>] [--timeout <seconds>] [--language <language>] [<option>...]
//! ```
//!
//! # smoke
//!
//! ```text
//! lunarlight-check smoke [--no-typos] [--no-workflows] [-- <command>...]
//! ```
//!
//! The checks Lunarlight's own gate runs before anything is built, as the
//! kit's smoke action runs them: the spelling (typos), the repository's
//! workflows (actionlint and zizmor) and scripts (shellcheck over every
//! script git tracks), and the project's own fast commands, each run by
//! `sh -c`, each whatever the one before it found.
//!
//! # test
//!
//! ```text
//! lunarlight-check test [-- <command>...]
//! ```
//!
//! The project's suite, as the kit's test tier runs it: each command run by
//! `sh -c`, each whatever the one before it found, and `cargo test
//! --workspace --all-features --locked`, the default of the kit's Rust
//! workflow, where the project names none.
//!
//! # coverage
//!
//! ```text
//! lunarlight-check coverage [--floor <percent>] [--report <file>] [-- <command>...]
//! ```
//!
//! The share of lines the suite runs, held to a floor, 100 by default, as
//! Lunarlight's own gate holds its workspace: the suite runs under `cargo
//! llvm-cov --workspace --all-features --locked`, or under the project's
//! commands, which leave an lcov report where `--report` names it,
//! `lcov.info` by default, a file below the project.
//!
//! A line counts as run where any instance of its function runs it, and
//! each line none runs is named. The kit's `kit-coverage.py` reads the
//! report, the script Lunarlight's own `coverage.sh` reads its workspace's
//! with, which the command carries.
//!
//! # mutants
//!
//! ```text
//! lunarlight-check mutants [--base <commit>] [-- <command> <argument>...]
//! ```
//!
//! Every mutant of a change caught by the tests, as the kit's mutants tier
//! takes a pull request's: the change is the one since where HEAD parts
//! from `--base`, or everything where no base is named. cargo-mutants is
//! handed it as `--in-diff`, by the kit's `kit-mutants.sh`, which runs it
//! with each test held to a bound of memory, 2 GiB or `MUTANTS_MEMORY`
//! bytes, where `prlimit` is there to hold it.
//!
//! The command is `cargo mutants --workspace --no-shuffle --in-place`, the
//! default of the kit's Rust workflow, or the words after `--`.
//! cargo-mutants is held to its pin, and each mutant it missed or that
//! timed out is named.
//!
//! # fuzz
//!
//! ```text
//! lunarlight-check fuzz [--seconds <seconds>] [--base <commit>]
//! ```
//!
//! Each fuzz target of the project's `fuzz/Cargo.toml` built once on the
//! nightly toolchain and run for its seconds, 60 by default, as
//! Lunarlight's own fuzz workflow runs its targets, by the kit's
//! `fuzz.sh`, which the command carries.
//!
//! A target fails where it found an input, which it leaves in
//! `fuzz/artifacts`, where it never started, and where it ran no input.
//! With `--base`, only the targets the change since that commit reaches
//! run. cargo-fuzz is held to its pin.
//!
//! # supply-chain
//!
//! ```text
//! lunarlight-check supply-chain
//! ```
//!
//! What the project builds with, as the kit's supply-chain tier reads it:
//! the bans, licences and sources `cargo deny --locked check` finds by the
//! project's `deny.toml`, and the advisories and yanked crates of every
//! lockfile git tracks, each read by its own ecosystem's tool, by the
//! kit's `advisories.sh`, which the command carries.
//!
//! Both run whatever the other found, cargo-deny and cargo-audit held to
//! their pins. It asks the network.
//!
//! # secrets
//!
//! ```text
//! lunarlight-check secrets [--log-opts <options>]
//! ```
//!
//! No secret in any commit: gitleaks, held to its pin, over the history of
//! the repository the project is in, by the project's `.gitleaks.toml`
//! where it has one, what it finds redacted, by the kit's
//! `kit-secrets.sh`, the script the kit's secrets action runs, which the
//! command carries. `--log-opts` narrows the commits read, as `git log`
//! takes them, such as `origin/main..HEAD`.
//!
//! # vectors
//!
//! ```text
//! lunarlight-check vectors --runner <command> [--directory <directory>] -- <component>...
//! ```
//!
//! The project's own code held to the shared vectors, as the kit's vectors
//! tier holds it: the runner, a command split as a shell splits words, is
//! started over each component, handed `<vectors directory> <component>`,
//! and what it reports is held to the files, by the kit's
//! `kit-vectors.py`, which the command carries.
//!
//! Every line is a result, the cases are exactly the files below the
//! component's directory, each once and at least one, and every one passed,
//! as vectors/README.md says a runner must report. The directory is
//! `vectors` where none is named. Each component is a check of its own.
//!
//! # messages
//!
//! ```text
//! lunarlight-check messages [--write] [--strict] [--since <commit>] [-- <directory>...]
//! ```
//!
//! What the project says to people, in every language: each catalog
//! `lunarlight-catalog` reads, a `messages` directory with a
//! `catalog.toml`, or each directory named after `--`.
//!
//! It fails where a message is not `MessageFormat` 2, lacks a plural of its
//! language, or has other arguments than it declares or its English has,
//! and where an id is retired and said again. It fails where a language is
//! longer than the most characters a message says, or where such a message
//! has an argument that says no most of its own.
//!
//! It fails too where the code
//! beside the catalog is not what its messages are written as, which
//! `--write` writes. It writes no file outside the repository, none through
//! a link, and none over a file that was not written from a catalog.
//!
//! A message that is stale, not translated or not approved is a warning,
//! since it is shown in English until it is done. `--strict` makes it a
//! failure, for a release that is to be whole.
//!
//! `--since` names a commit or a tag, such as the last release, and fails
//! where an id the catalog had there is neither a message nor listed as
//! retired. The checkout has to hold that commit.
//!
//! Where it reads more than one catalog, it holds them together too: an
//! English text two of them say is put into each language one way. A
//! catalog keeps a pair apart under `[apart]` where a language must say the
//! two otherwise, with the reason; a pair that is said alike, or is of two
//! Englishes, fails.
//!
//! It names each catalog a check of its own, and the catalogs together one
//! more, and needs git alone.
//!
//! # cassettes
//!
//! ```text
//! lunarlight-check cassettes [--secret-from <variable>...] -- <directory>...
//! ```
//!
//! No secret of the job, and no credential in a header, in a recording a
//! test replays: every `.cassette` and `.json` file git knows below each
//! directory named after `--` is read as a `lunarlight-cassette` file, of
//! 16 MiB at most.
//!
//! The job hands the tier its secrets as variables, and names each with
//! `--secret-from`, never its value. Each cassette is read whole through
//! `lunarlight-redact`'s leak gate for the value of each, as it is written and
//! as JSON, a URL, a form, XML, HTML, Base64, hexadecimal, quoted-printable
//! and UTF-16 write one.
//!
//! Every header that carries a credential, as `lunarlight-http` knows them,
//! holds it masked. A place names the file, the variable, the exchange and the
//! header, and never a value.
//!
//! A variable named that holds nothing, or a value too long to look for,
//! is a warning, as a job of a fork that is not handed the secret cannot
//! look for it. A file that is no
//! cassette fails. Each directory is a check of its own, and it needs git
//! alone.
//!
//! # install
//!
//! ```text
//! lunarlight-check install -- <tool>...
//! ```
//!
//! The tools the tiers run, installed into `~/.cargo/bin` as the kit's jobs
//! install them, by the kit's `install-tool.sh`, which the command carries:
//! the release asset each pin names for the system `uname -sm` names,
//! downloaded and held to its SHA-256 before it is unpacked. A tool with no
//! build for the system is refused before anything is downloaded.
//!
//! It needs curl, jq, sha256sum (shasum on macOS) and tar, and asks the
//! network. A CI with no action of the kit's, such as Forgejo Actions or
//! GitLab CI, installs the tools a tier needs with it.
//!
//! # The pins
//!
//! A tool the manifest of pins names is held to the version pinned there
//! before it runs, so what runs is what was read. The manifest is the kit's
//! `.github/tools.json`, the one its install script installs from, which
//! the command carries, or the one `--manifest` names, and a pin in it with
//! no SHA-256 is refused.
//!
//! # Where it comes from
//!
//! Each `check-v<version>` tag of Lunarlight, at the version every crate of
//! the workspace is at, releases the command built for Linux on `x86_64`,
//! linked statically against musl, as
//! `lunarlight-check-<tag>-<target>.tar.gz`, with an attestation of the run
//! that built it and its SHA-256 beside it. What it carries, the manifest of
//! pins and the kit's scripts, is that commit's.
//!
//! It is built for no other system: cargo-mutants and cargo-fuzz release no
//! build for arm64, so the mutants and fuzz tiers could not install their
//! tools there.
//!
//! # Wrappers
//!
//! A CI with no action of the kit's runs the command from a wrapper in the
//! crate's `wrappers/`, which installs the archive released for Linux on
//! `x86_64`, held to the SHA-256 the project pins, installs the tools each
//! tier runs with `install`, and runs the tier in a job of its own; on a
//! runner of another machine the job stops, saying so:
//!
//! - `forgejo.yml` is a workflow a project copies into
//!   `.forgejo/workflows/`;
//! - `gitlab.yml` is a file a project's `.gitlab-ci.yml` includes by the
//!   commit of Lunarlight it pins, whose jobs hand GitLab their Code
//!   Quality reports, run in a merge request's pipeline and in a branch's
//!   where no merge request is open.
//!
//! A job whose push is a branch's first, with no commit before it, mutates
//! its change since the default branch. Lunarlight's `check-wrappers`
//! workflow runs every job of both over the kit's Rust project in
//! `examples/ci`, in the image they name, with the command built from the
//! commit in place of the release.
//!
//! It runs each as a branch's first push, and the mutants job as a GitLab
//! merge request and a Forgejo pull request too.
//!
//! It runs them over the project's twins as well, each of which breaks one
//! tier: that tier's job must fail with the one check meant, read from the
//! report it writes, and the jobs of the tiers the twin passes must pass.
//!
//! # Presets
//!
//! The configurations of the tools it runs, for a project to extend, are in
//! the crate's `presets/`: gitleaks' rules, the nextest profiles the tiers
//! ask for, and a Renovate preset that pins every action by its commit, in
//! `.forgejo/workflows/` too, and raises the command's version in a wrapper
//! with each `check-v` release.
//!
//! From 0.1.0 each `check-v` release carries them as an npm package and a
//! Composer package, `lunarlight-check-presets`, each with its SHA-256
//! and an attestation of the run that packed it. A project installs one
//! from the release's address, or takes a file from the commit of
//! Lunarlight it pins, as the presets' README shows.
//!
//! # What it speaks
//!
//! The command says what it found, how it is written and why it could not run
//! in English or in Dutch. The language is asked for outright: by `--language`,
//! `en` or `nl`, or else by the variable `LUNARLIGHT_CHECK_LANGUAGE`. Where
//! neither names one it is English, whatever the machine is set to. One it does
//! not speak is refused.
//!
//! What a program reads is the same in both: the id of a check, its status, a
//! finding's fingerprint, the exit code, and every tier and option. So is what a
//! check shows beside its finding, such as what a tool wrote and the places it
//! names, which is in the words it was written in.
//!
//! # What it found
//!
//! What a tier found is one `lunarlight-doctor` report:
//!
//! - lines on the standard output;
//! - annotations where the job runs on GitHub Actions or a CI that sets its
//!   variables;
//! - the Markdown of the step's summary where the job's CI names a file for
//!   one, as `lunarlight-ci` reads the job;
//! - a SARIF log for code scanning where `--sarif` names a file;
//! - GitLab's Code Quality report where `--code-quality` names one, each
//!   issue at `.gitlab-ci.yml`, since a check of the whole project points at
//!   no file.
//!
//! What a tool wrote is shown as its last `MOST_OUTPUT` characters, 8,192,
//! from the start of a line, with every credential in it withheld by
//! `lunarlight-redact`'s rules. The value of each of the job's variables
//! whose name says it holds a credential, such as `API_TOKEN`, is withheld
//! too, where it is eight characters or longer, in each way a text writes
//! it.
//!
//! A tool's streams are read as it writes them, and only their ends are
//! kept, with the first `MOST_ANSWER` bytes, 16 MiB, of what it answers on
//! its standard output, for the check that reads it: a test that writes
//! without end holds no more than that in memory.
//!
//! What a check's tool writes is told to the standard error as well, each
//! line as it ends, with the same credentials withheld and no command of a
//! CI's log in it. So a job that is killed leaves what ran in its log, and one
//! that is killed for its silence is not silent while a tool writes.
//!
//! A tool is waited for until it ends. `--timeout <seconds>` ends each that
//! has not by then, with the processes it started, and its check fails as one
//! that had not ended, whatever it would have found.
//!
//! The lines on the standard output start no command of a CI's log, by
//! `lunarlight_ci::inert`: no line starts a workflow command of GitHub
//! Actions, Forgejo or Gitea, and no `##[`, `##vso[` or `##teamcity[` in a
//! line is read as one by Azure Pipelines, `TeamCity` or GitHub's older
//! form.
//!
//! It exits 1 where a check failed and 0 where none did, and 2 where it
//! could not look, or could not write what it found: an argument it cannot
//! read, a manifest it cannot read, or a summary or log it cannot write.
//!
//! It is a program above every layer of components, and names `ci`,
//! `doctor`, `catalog`, `cassette`, `http`, `locale`, `redact`, `said` and
//! `secret`. Reaching
//! the host is its purpose: it reads its arguments, its environment, the
//! manifest and the cassettes, starts the tools, each with the PATH it was
//! found on, and writes the summary and the log.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod cassettes;
mod checks;
mod coverage;
mod fuzz;
mod install;
mod kit;
mod live;
mod manifest;
mod messages;
mod mutants;
mod options;
mod output;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod refusals;
mod secrets;
mod smoke;
mod speech;
mod suite;
mod supply_chain;
mod tools;
mod vectors;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod words;

use std::ffi::OsStr;
use std::fmt::Display;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::sync_channel;

use lunarlight_ci::{Ci, Job, Variables, inert};
use lunarlight_doctor::{ExitCodes, Report};
use lunarlight_said::{Message, Said};

use live::MOST_WAITING;
use speech::Speech;

pub use cassettes::{Cassettes, cassettes};
pub use coverage::{Coverage, coverage};
pub use fuzz::{Fuzz, fuzz};
pub use install::{Install, install};
pub use kit::Kit;
pub use manifest::{KIT, Lacks, Manifest, ManifestError, Pin};
pub use messages::{Messages, messages};
pub use mutants::{MUTATE, Mutants, mutants};
pub use options::{Named, Needed, Options, OptionsError, Tier, options, usage};
pub use output::MOST_OUTPUT;
pub use secrets::{History, secrets};
pub use smoke::{NAME, Smoke, smoke};
pub use speech::SPOKEN;
pub use suite::{SUITE, Test, test};
pub use supply_chain::supply_chain;
pub use tools::{MOST_ANSWER, Ran, Tools};
pub use vectors::{Vectors, vectors};

/// The code of a run that could not look, or could not write what it
/// found. The report's own codes are [`ExitCodes::FAILURES`].
pub const UNREAD: u8 = 2;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`: what the command says, in each
/// language it speaks.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// One run of the command: `arguments` after the program's name, read in
/// the job `variables` describe, over the project in `directory`, where a
/// file an argument names is resolved too. The report goes to `out`, and
/// what each tool writes, as it writes it, to `err`, and why nothing could
/// be checked. It answers the code the process exits with.
///
/// Everything it says is in the language `--language` names, or else the
/// job's variable [`SPOKEN`], and in English where neither names one.
pub fn run<S: AsRef<str>>(
    arguments: &[S],
    variables: &Variables,
    directory: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let read = options(arguments);
    let asked = match &read {
        Ok(options) => options.language.as_deref(),
        Err(_) => speech::named(arguments),
    };
    let (speech, read) = match Speech::of(asked.or_else(|| variables.get(SPOKEN))) {
        Ok(speech) => (speech, read),
        // What is wrong with the rest of the arguments is said first.
        Err(unspoken) => (Speech::default(), read.and(Err(unspoken))),
    };
    let checked = match read {
        Ok(options) => checked(&options, &speech, variables, directory, out, err),
        Err(error) => Err(format!(
            "{}\n{}",
            speech.told(&error),
            speech.told(&usage())
        )),
    };
    match checked {
        Ok(code) => code,
        Err(why) => {
            // Where even this cannot be written there is nowhere left to say
            // it, and the code says it.
            let _ = writeln!(err, "lunarlight-check: {why}");
            UNREAD
        }
    }
}

/// The run, or why it could not look or write.
fn checked(
    options: &Options,
    speech: &Speech,
    variables: &Variables,
    directory: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<u8, String> {
    let unwritten = |file: &str, error: std::io::Error| {
        speech.told(&refusals::run_unwritten(file, &error.to_string()))
    };
    let unsaid = |error: std::io::Error| speech.told(&refusals::run_unsaid(&error.to_string()));
    let (name, text) = match &options.manifest {
        None => (".github/tools.json".to_owned(), KIT.to_owned()),
        Some(named) => {
            let file = directory.join(named);
            let name = file.display().to_string();
            let text = std::fs::read_to_string(&file)
                .map_err(|error| speech.told(&refusals::run_unread(&name, &error.to_string())))?;
            (name, text)
        }
    };
    let manifest = Manifest::parse(&text)
        .map_err(|error| speech.told(&refusals::run_manifest(&name, &error)))?;
    let (log, told) = sync_channel(MOST_WAITING);
    let tools = Tools::new(
        OsStr::new(variables.get("PATH").unwrap_or_default()),
        directory,
    )
    .withholding(variables)
    .telling(log);
    let tools = match options.timeout {
        Some(longest) => tools.ending_after(longest),
        None => tools,
    };
    // The tier runs beside this, which tells the log what its tools write
    // until the tier lets go of them.
    let report = std::thread::scope(|scope| {
        let tier = scope.spawn(|| {
            let found = found(&options.tier, &tools, &manifest, variables, &text);
            drop(tools);
            found
        });
        for lines in told {
            // Where the log cannot be written, the report still says what
            // was found.
            let _ = err.write_all(lines.as_bytes()).and_then(|()| err.flush());
        }
        ended(tier.join()).map_err(|why| speech.told(&why))
    })?;
    let say = |said: &Said<'_>| speech.say(said);
    let report = report.translated(&say);
    // The report quotes what tools wrote, and the log of a CI runs a line
    // that reads as one of its commands; its own commands are written past
    // this, as annotations.
    write(out, inert(&report.text().translated(&say))).map_err(unsaid)?;
    let job = Job::read(variables);
    if let Some(job) = &job {
        if matches!(
            job.ci(),
            Ci::GithubActions | Ci::ForgejoActions | Ci::GiteaActions
        ) {
            write(out, report.github()).map_err(unsaid)?;
        }
        if let Some(summary) = job.summary_file() {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(summary)
                .map_err(|error| {
                    speech.told(&refusals::run_unopened(summary, &error.to_string()))
                })?;
            write(&mut file, report.markdown().translated(&say))
                .map_err(|error| unwritten(summary, error))?;
        }
    }
    if let Some(sarif) = &options.sarif {
        let file = directory.join(sarif);
        std::fs::write(&file, report.sarif().to_string())
            .map_err(|error| unwritten(&file.display().to_string(), error))?;
    }
    if let Some(code_quality) = &options.code_quality {
        let file = directory.join(code_quality);
        // GitLab takes an issue only at a file, and a check of the whole
        // project points at none, so each is put at the pipeline's own.
        let issues = report.code_quality().unplaced_at(".gitlab-ci.yml");
        std::fs::write(&file, issues.to_string())
            .map_err(|error| unwritten(&file.display().to_string(), error))?;
    }
    Ok(report.exit_code(ExitCodes::FAILURES))
}

/// What a tier on a thread of its own answered, or, where it broke off before
/// it did, that the checks stopped: the run then ends as one that could not
/// look, and not as one that found nothing.
fn ended(
    tier: std::thread::Result<Result<Report, Message<'static>>>,
) -> Result<Report, Message<'static>> {
    tier.unwrap_or_else(|_| Err(refusals::run_stopped()))
}

/// What `tier` finds with `tools`, or why it could not look. `text` is the
/// manifest's.
fn found(
    tier: &Tier,
    tools: &Tools,
    manifest: &Manifest,
    variables: &Variables,
    text: &str,
) -> Result<Report, Message<'static>> {
    let kit = || unpacked(variables, text);
    Ok(match tier {
        Tier::Smoke(asked) => smoke(tools, manifest, asked),
        Tier::Test(asked) => test(tools, asked),
        Tier::Coverage(asked) => coverage(tools, manifest, &kit()?, asked),
        Tier::Mutants(asked) => mutants(tools, manifest, &kit()?, asked),
        Tier::Fuzz(asked) => fuzz(tools, manifest, &kit()?, asked),
        Tier::SupplyChain => supply_chain(tools, manifest, &kit()?),
        Tier::History(asked) => secrets(tools, manifest, &kit()?, asked),
        Tier::Vectors(asked) => vectors(tools, &kit()?, asked),
        Tier::Messages(asked) => messages(tools, asked),
        Tier::Cassettes(asked) => cassettes(tools, variables, asked),
        Tier::Install(asked) => install(tools, &kit()?, variables.get("HOME"), asked),
    })
}

/// The kit's scripts, unpacked for this run into the job's directory of
/// temporary files, or why they could not be.
fn unpacked(variables: &Variables, manifest: &str) -> Result<Kit, Message<'static>> {
    let under = variables
        .get("RUNNER_TEMP")
        .or_else(|| variables.get("TMPDIR"))
        .unwrap_or("/tmp");
    Kit::unpack(Path::new(under), manifest)
        .map_err(|error| refusals::run_unpacked(under, &error.to_string()).into_owned())
}

/// `what` written to `to`.
fn write(to: &mut impl Write, what: impl Display) -> std::io::Result<()> {
    write!(to, "{what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tier_that_broke_off_is_told_of_in_the_language_asked_for() {
        for (language, told) in [
            ("en", "the checks stopped before they were done"),
            ("nl", "de controles zijn gestopt voor ze klaar waren"),
        ] {
            let why = ended(Err(Box::new("it broke off"))).unwrap_err();
            let speech = Speech::of(Some(language)).unwrap();
            assert_eq!(speech.told(&why), told);
        }
    }

    #[test]
    fn a_tier_that_ended_answers_what_it_found() {
        let report = ended(Ok(Ok(Report::new("found")))).unwrap();
        assert_eq!(report.name(), "found");
    }
}
