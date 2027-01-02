//! One call of the command: which question it asks, of what, and how.

use lunarlight_named::{Budget, nearest};
use lunarlight_problem::Problem;

use super::explain::usage;

use crate::messages;

/// Where a service's API is.
pub(super) const API: &str = "--api";
/// A host of the caller's own a request may lead to.
pub(super) const INSIDE: &str = "--inside";
/// How long the question has, in seconds.
pub(super) const TIMEOUT: &str = "--timeout";
/// The variable the credential is in.
pub(super) const TOKEN_ENV: &str = "--token-env";
/// Whether the credential is on the standard input.
pub(super) const TOKEN_STDIN: &str = "--token-stdin";
/// The account the credential is of.
pub(super) const USER: &str = "--user";
/// Who the requests say asks.
pub(super) const AGENT: &str = "--agent";
/// The most items of a listing.
pub(super) const MOST: &str = "--most";
/// How many items a page of a listing asks for.
pub(super) const PAGE: &str = "--page";
/// Another origin an image registry sends for a token to.
pub(super) const TOKEN_SERVICE: &str = "--token-service";
/// The platform an image is asked for.
pub(super) const PLATFORM: &str = "--platform";
/// The artifact type a referrer is of.
pub(super) const TYPE: &str = "--type";
/// Whether the highest version may be a pre-release.
pub(super) const PRE_RELEASES: &str = "--pre-releases";
/// The form the tags are written in.
pub(super) const FORM: &str = "--form";
/// The scheme the versions of a bump are read in.
pub(super) const SCHEME: &str = "--scheme";
/// Whether the credential is a CI job's own.
pub(super) const JOB_TOKEN: &str = "--job-token";
/// The branch, tag or commit read at.
pub(super) const REF: &str = "--ref";
/// Which issues or pull requests are listed.
pub(super) const STATE: &str = "--state";

/// The most items of a listing a caller may ask for.
pub(super) const MOST_ENTRIES: usize = 10_000;

/// The most tags of an image a caller may ask for: one built for every
/// commit has more than any other listing holds, and comes a thousand names
/// to a page.
pub(super) const MOST_TAGS: usize = 1_000_000;

/// How the command is called.
pub const USAGE: &str = "\
usage: lunarlight-ask QUESTION WORD... [OPTION...]

  oci tags IMAGE
  oci manifest IMAGE [--platform OS/ARCH]
  oci referrers IMAGE [--type ARTIFACT_TYPE]
  registry versions REGISTRY PACKAGE [--pre-releases]
  registry packages REGISTRY NAMESPACE
  version read SCHEME VERSION
  version compare SCHEME ONE OTHER [--form FORM]
  version bump MESSAGE [--scheme SCHEME]
  forge releases FORGE REPOSITORY
  forge release FORGE REPOSITORY TAG
  forge tags FORGE REPOSITORY
  forge tag FORGE REPOSITORY TAG
  forge commits FORGE REPOSITORY [--ref REF]
  forge commit FORGE REPOSITORY COMMIT
  forge issues FORGE REPOSITORY [--state open|all]
  forge issue FORGE REPOSITORY NUMBER
  forge pulls FORGE REPOSITORY [--state open|all]
  forge pull FORGE REPOSITORY NUMBER
  forge checks FORGE REPOSITORY COMMIT
  forge file FORGE REPOSITORY PATH [--ref REF]
  forge compare FORGE REPOSITORY BASE HEAD

  REGISTRY  npm, crates-io, packagist, pypi or docker-hub
  SCHEME    semver, composer, pep440 or tag
  FORGE     github, gitlab or forgejo
  NAMESPACE @SCOPE on npm, a vendor, user:LOGIN or team:github:ORG:TEAM on
            crates-io, or Docker Hub's own
  MESSAGE   a title or a commit message, or - for the standard input

every question but a version's:
  --api URL           where the API is, in place of the service's own
  --inside HOST       a host of your own; requests then lead to the hosts
                      named so and to no other, given once for each
  --timeout SECONDS   how long the question has (60, at most 600)
  --token-env NAME    the variable the credential is in, or with _FILE
                      after its name the file it is in
  --token-stdin       the credential is on the standard input
  --agent TEXT        who asks, which crates.io wants told

a listing's:
  --most COUNT        the most items read (at most 10000, and 1000000 of
                      an image's tags)
  --page COUNT        the items asked for at a time (at most 100, and 1000
                      of an image's tags), where the service answers a
                      listing in pages; fewer where a page is too long

an image registry's:
  --token-service URL another origin it may send for a token to, given
                      once for each

an image registry's and a package registry's:
  --user NAME         the account the credential is of

a forge's:
  --job-token         the credential is a CI job's own

A word that starts with -- goes after a -- of its own, and no option's value
starts so.
The answer is JSON on the standard output, and why there is none a problem
document on the standard error, its kind the exit code.
";

/// An option, and how it is given.
#[derive(Debug, PartialEq, Eq)]
struct Given {
    name: &'static str,
    valued: bool,
    repeats: bool,
}

const fn valued(name: &'static str) -> Given {
    Given {
        name,
        valued: true,
        repeats: false,
    }
}

const fn repeated(name: &'static str) -> Given {
    Given {
        name,
        valued: true,
        repeats: true,
    }
}

const fn flag(name: &'static str) -> Given {
    Given {
        name,
        valued: false,
        repeats: false,
    }
}

/// Every option there is.
static OPTIONS: [Given; 18] = options();

const fn options() -> [Given; 18] {
    [
        valued(API),
        repeated(INSIDE),
        valued(TIMEOUT),
        valued(TOKEN_ENV),
        flag(TOKEN_STDIN),
        valued(AGENT),
        valued(USER),
        valued(MOST),
        valued(PAGE),
        repeated(TOKEN_SERVICE),
        valued(PLATFORM),
        valued(TYPE),
        flag(PRE_RELEASES),
        valued(FORM),
        valued(SCHEME),
        flag(JOB_TOKEN),
        valued(REF),
        valued(STATE),
    ]
}

/// The options every question that is asked of a service takes.
const ASKED: [&str; 6] = [API, INSIDE, TIMEOUT, TOKEN_ENV, TOKEN_STDIN, AGENT];

/// What is asked of an image registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfImage {
    Tags,
    Manifest,
    Referrers,
}

/// What is asked of a package registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfPackage {
    Versions,
    Packages,
}

/// What is asked of versions, of which no service is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfVersion {
    Read,
    Compare,
    Bump,
}

/// What is asked of a forge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfForge {
    Releases,
    Release,
    Tags,
    Tag,
    Commits,
    Commit,
    Issues,
    Issue,
    Pulls,
    Pull,
    Checks,
    File,
    Compare,
}

/// A question asked of a service, by the engine that asks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OfService {
    Image(OfImage),
    Package(OfPackage),
    Forge(OfForge),
}

/// A question: one a service is asked, or one of versions, which is
/// answered here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    Service(OfService),
    Version(OfVersion),
}

/// A question as it is written: its two names, how many words follow them,
/// and the options it takes beside those of its kind.
#[derive(Debug, PartialEq, Eq)]
struct Question {
    ask: Ask,
    engine: &'static str,
    name: &'static str,
    words: usize,
    options: &'static [&'static str],
}

const fn question(
    ask: Ask,
    [engine, name]: [&'static str; 2],
    words: usize,
    options: &'static [&'static str],
) -> Question {
    Question {
        ask,
        engine,
        name,
        words,
        options,
    }
}

/// Every question there is.
static QUESTIONS: [Question; 21] = questions();

const fn questions() -> [Question; 21] {
    [
        question(
            Ask::Service(OfService::Image(OfImage::Tags)),
            ["oci", "tags"],
            1,
            &[MOST, PAGE, USER, TOKEN_SERVICE],
        ),
        question(
            Ask::Service(OfService::Image(OfImage::Manifest)),
            ["oci", "manifest"],
            1,
            &[PLATFORM, USER, TOKEN_SERVICE],
        ),
        question(
            Ask::Service(OfService::Image(OfImage::Referrers)),
            ["oci", "referrers"],
            1,
            &[TYPE, MOST, USER, TOKEN_SERVICE],
        ),
        question(
            Ask::Service(OfService::Package(OfPackage::Versions)),
            ["registry", "versions"],
            2,
            &[PRE_RELEASES, MOST, PAGE, USER],
        ),
        question(
            Ask::Service(OfService::Package(OfPackage::Packages)),
            ["registry", "packages"],
            2,
            &[MOST, PAGE, USER],
        ),
        question(Ask::Version(OfVersion::Read), ["version", "read"], 2, &[]),
        question(
            Ask::Version(OfVersion::Compare),
            ["version", "compare"],
            3,
            &[FORM],
        ),
        question(
            Ask::Version(OfVersion::Bump),
            ["version", "bump"],
            1,
            &[SCHEME],
        ),
        of_forge(OfForge::Releases, "releases", 2, &[MOST, PAGE, JOB_TOKEN]),
        of_forge(OfForge::Release, "release", 3, &[JOB_TOKEN]),
        of_forge(OfForge::Tags, "tags", 2, &[MOST, PAGE, JOB_TOKEN]),
        of_forge(OfForge::Tag, "tag", 3, &[JOB_TOKEN]),
        of_forge(
            OfForge::Commits,
            "commits",
            2,
            &[REF, MOST, PAGE, JOB_TOKEN],
        ),
        of_forge(OfForge::Commit, "commit", 3, &[JOB_TOKEN]),
        of_forge(
            OfForge::Issues,
            "issues",
            2,
            &[STATE, MOST, PAGE, JOB_TOKEN],
        ),
        of_forge(OfForge::Issue, "issue", 3, &[JOB_TOKEN]),
        of_forge(OfForge::Pulls, "pulls", 2, &[STATE, MOST, PAGE, JOB_TOKEN]),
        of_forge(OfForge::Pull, "pull", 3, &[JOB_TOKEN]),
        of_forge(OfForge::Checks, "checks", 3, &[MOST, PAGE, JOB_TOKEN]),
        of_forge(OfForge::File, "file", 3, &[REF, JOB_TOKEN]),
        of_forge(OfForge::Compare, "compare", 4, &[JOB_TOKEN]),
    ]
}

const fn of_forge(
    ask: OfForge,
    name: &'static str,
    words: usize,
    options: &'static [&'static str],
) -> Question {
    question(
        Ask::Service(OfService::Forge(ask)),
        ["forge", name],
        words,
        options,
    )
}

impl Question {
    /// Whether it takes the option `name`.
    fn takes(&self, name: &str) -> bool {
        let of_service = matches!(self.ask, Ask::Service(_));
        self.options.contains(&name) || (of_service && ASKED.contains(&name))
    }

    /// Its two names, as they are typed.
    fn named(&self) -> String {
        format!("{} {}", self.engine, self.name)
    }
}

/// One call, read. It holds no credential, only where one is.
#[derive(Debug)]
pub(super) struct Call {
    ask: Ask,
    words: Vec<String>,
    options: Vec<(&'static str, String)>,
}

impl Call {
    /// Whether `arguments` ask how the command is called. After a `--` it is
    /// a word as any other, such as a title somebody else wrote.
    pub(super) fn asks_help(arguments: &[String]) -> bool {
        arguments
            .iter()
            .take_while(|argument| *argument != "--")
            .any(|argument| argument == "--help")
    }

    /// `arguments` read: a question's two names, its words, and its options
    /// anywhere after the names.
    ///
    /// # Errors
    ///
    /// What is wrong with them, in words that quote none of them: an
    /// argument out of its place may be a credential.
    pub(super) fn read(arguments: &[String]) -> Result<Self, Problem> {
        let mut rest = arguments.iter();
        let question = asked(rest.next(), rest.next())?;
        let mut words: Vec<String> = Vec::new();
        let mut options: Vec<(&'static str, String)> = Vec::new();
        while let Some(argument) = rest.next() {
            if argument == "--" {
                words.extend(rest.by_ref().cloned());
            } else if argument.starts_with("--") {
                let option = option(argument, question)?;
                let name = option.name;
                if !option.repeats && options.iter().any(|(given, _)| *given == name) {
                    return Err(usage(&messages::explained_call_twice(name)));
                }
                let value = if option.valued {
                    // One whose value was left out does not take the option
                    // after it for its value, and leave that one unsaid.
                    let value = rest
                        .next()
                        .filter(|value| !value.is_empty() && !value.starts_with("--"));
                    value
                        .cloned()
                        .ok_or_else(|| usage(&messages::explained_call_value(name)))?
                } else {
                    String::new()
                };
                options.push((name, value));
            } else {
                words.push(argument.clone());
            }
        }
        if words.len() != question.words {
            return Err(usage(&messages::explained_call_words(
                &question.named(),
                question.words,
            )));
        }
        Ok(Self {
            ask: question.ask,
            words,
            options,
        })
    }

    /// The question.
    pub(super) const fn ask(&self) -> Ask {
        self.ask
    }

    /// The word at `at`, counted from none. A call has as many as its
    /// question takes, so one past them is a question's own mistake, and
    /// empty, which every engine refuses.
    pub(super) fn word(&self, at: usize) -> &str {
        self.words.get(at).map_or("", String::as_str)
    }

    /// Whether the option `name` was given.
    pub(super) fn has(&self, name: &str) -> bool {
        self.one(name).is_some()
    }

    /// The value of the option `name`, where it was given.
    pub(super) fn one(&self, name: &str) -> Option<&str> {
        self.each(name).next()
    }

    /// Each value of the option `name`, in the order they were given.
    pub(super) fn each(&self, name: &str) -> impl Iterator<Item = &str> {
        self.options
            .iter()
            .filter(move |(given, _)| *given == name)
            .map(|(_, value)| value.as_str())
    }

    /// The count the option `name` was given, from 1 to `most`.
    ///
    /// # Errors
    ///
    /// Where it is no such count.
    pub(super) fn count(&self, name: &str, most: usize) -> Result<Option<usize>, Problem> {
        let Some(value) = self.one(name) else {
            return Ok(None);
        };
        let count = number(value).and_then(|count| usize::try_from(count).ok());
        match count {
            Some(count) if (1..=most).contains(&count) => Ok(Some(count)),
            _ => Err(usage(&messages::explained_call_count(name, most))),
        }
    }
}

/// `text` as a number written in digits alone.
pub(super) fn number(text: &str) -> Option<u64> {
    // `parse` takes a sign before the digits as well.
    if text.starts_with('+') {
        return None;
    }
    text.parse().ok()
}

/// The question named `engine` and `name`.
fn asked(engine: Option<&String>, name: Option<&String>) -> Result<&'static Question, Problem> {
    let engine = engine.map_or("", String::as_str);
    let name = name.map_or("", String::as_str);
    let of_engine = || {
        QUESTIONS
            .iter()
            .filter(move |question| question.engine == engine)
    };
    if let Some(found) = of_engine().find(|question| question.name == name) {
        return Ok(found);
    }
    let meant = match of_engine().next() {
        Some(_) => nearest(
            name,
            of_engine().map(|question| question.name),
            Budget::STANDARD,
        )
        .map(|name| format!("{engine} {name}")),
        None => nearest(
            engine,
            QUESTIONS.iter().map(|question| question.engine),
            Budget::STANDARD,
        )
        .map(str::to_owned),
    };
    Err(usage(&match &meant {
        Some(meant) => messages::explained_call_nearest(meant),
        None => messages::explained_call_question(),
    }))
}

/// The option `argument` names, where `question` takes it.
fn option(argument: &str, question: &Question) -> Result<&'static Given, Problem> {
    if let Some(option) = OPTIONS.iter().find(|option| option.name == argument) {
        return if question.takes(option.name) {
            Ok(option)
        } else {
            Err(usage(&messages::explained_call_unrelated(
                option.name,
                &question.named(),
            )))
        };
    }
    if argument.starts_with("--token") || argument.starts_with("--password") {
        return Err(usage(&messages::explained_call_credential()));
    }
    let known = OPTIONS
        .iter()
        .map(|option| option.name)
        .filter(|name| question.takes(name));
    Err(usage(&match nearest(argument, known, Budget::STANDARD) {
        Some(meant) => messages::explained_call_option_nearest(meant),
        None => messages::explained_call_option(),
    }))
}

#[cfg(test)]
mod tests;
