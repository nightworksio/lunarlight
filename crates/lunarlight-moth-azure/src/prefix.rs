//! The route prefix of a Function app: what keeps a client's request off the
//! path of an invocation, and where the handler learns what it is.
//!
//! The Functions host forwards a client's request under the prefix and its own
//! invocations at `/<name>`, and nothing else tells the two apart. It names the
//! prefix to no handler, so this reads what the Functions host itself reads, in
//! its order:
//!
//! 1. The app's setting `AzureFunctionsJobHost__extensions__http__routePrefix`,
//!    which overrides the file:
//!    <https://learn.microsoft.com/en-us/azure/azure-functions/functions-host-json#override-hostjson-values>.
//!    A setting is a variable of the process. Its name is read whatever its
//!    letters' case, with `__` for the `:` between two parts, and a `:` itself
//!    where the system lets a variable's name hold one:
//!    <https://learn.microsoft.com/en-us/aspnet/core/fundamentals/configuration/#naming-of-environment-variables>.
//! 2. `extensions.http.routePrefix` of `host.json`, whose default is `api`, and
//!    which an empty text takes away:
//!    <https://learn.microsoft.com/en-us/azure/azure-functions/functions-bindings-http-webhook#hostjson-settings>.
//! 3. The profile a `configurationProfile` names, in a setting or in
//!    `host.json`: `mcp-custom-handler` and `web-app-custom-handler` take the
//!    prefix away where neither of the two above names one, as the Functions
//!    host's own `HostConfigurationProfile` says.
//! 4. `api`.
//!
//! This is the one module of the crate that reads the environment and a file by
//! itself.

use std::error::Error;
use std::fmt;
use std::io::ErrorKind;
use std::path::Path;

use lunarlight_json::{Document, Node, Options, Step, Value, parse};
use lunarlight_wrangler::blanked;

/// The setting of a Function app that names the prefix over what `host.json`
/// says, its parts parted by `:` as the Functions host reads them: a variable
/// writes `__` for one.
const SETTING: &str = "AzureFunctionsJobHost:extensions:http:routePrefix";

/// Where `host.json` names it.
const MEMBER: &str = "extensions:http:routePrefix";

/// The setting that names the profile, over what `host.json` says.
const PROFILE_SETTING: &str = "AzureFunctionsJobHost:configurationProfile";

/// Where `host.json` names the profile.
const PROFILE: &str = "configurationProfile";

/// The variable that names the directory of `host.json`, which is otherwise the
/// one the handler is started in.
const ROOT: &str = "AzureWebJobsScriptRoot";

/// What the prefix is where nothing names it.
const DEFAULT: &str = "api";

/// Why a handler with jobs or queues is not started: a client could send what
/// its triggers do, and so run a job or hand over a message, as far as the
/// handler can tell.
///
/// Its words say what to change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PrefixError {
    /// The route prefix is empty, or a parameter, which any path matches: a
    /// client's request to `/<name>` is forwarded as it is.
    Open,
    /// The route prefix is the name of this function, whose path a client's
    /// request to the prefix alone is.
    Named(String),
    /// The route prefix could not be learned.
    Unread,
}

impl PrefixError {
    /// The kind of the error, in `snake_case`: `open`, `named` or `unread`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Named(_) => "named",
            Self::Unread => "unread",
        }
    }
}

impl fmt::Display for PrefixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str(
                "anyone could start the application's jobs and queues by their addresses, as the \
                 route prefix keeps no client off them: set `extensions.http.routePrefix` in \
                 host.json to a word, such as `api`",
            ),
            Self::Named(name) => write!(
                f,
                "anyone could start the function `{name}` by its address, as the route prefix is \
                 its name: set `extensions.http.routePrefix` in host.json to another word, or \
                 rename the function"
            ),
            Self::Unread => f.write_str(
                "the route prefix, which keeps a client from starting the application's jobs and \
                 queues, could not be read from host.json: put one \
                 where the handler is started, or name the prefix with \
                 `Azure::route_prefix`",
            ),
        }
    }
}

impl Error for PrefixError {}

/// That `prefix` keeps a client off the path of each of `functions`.
///
/// # Errors
///
/// [`PrefixError::Open`] or [`PrefixError::Named`] where it does not.
pub(crate) fn guarding<'a>(
    prefix: &str,
    mut functions: impl Iterator<Item = &'a str>,
) -> Result<(), PrefixError> {
    let prefix = prefix.trim_matches(|c: char| c == '/' || c.is_whitespace());
    if prefix.is_empty() || prefix.contains('{') {
        return Err(PrefixError::Open);
    }
    // The Functions host matches a route whatever its letters' case.
    match functions.find(|name| name.eq_ignore_ascii_case(prefix)) {
        Some(name) => Err(PrefixError::Named(name.to_owned())),
        None => Ok(()),
    }
}

/// The prefix the Functions host that started this process forwards under.
///
/// # Errors
///
/// [`PrefixError::Unread`] where nothing the handler can read says it.
pub(crate) async fn found() -> Result<String, PrefixError> {
    let text = |text: std::ffi::OsString| text.to_string_lossy().into_owned();
    let vars = std::env::vars_os().map(|(name, value)| (text(name), text(value)));
    told(&vars.collect::<Vec<_>>()).await
}

/// The prefix `vars`, the variables of the process, and the `host.json` they
/// lead to name.
///
/// A Functions host that finds no `host.json` goes by its defaults, and so does
/// this where a variable says which directory it looked in. Where none does, one
/// that is not here may be elsewhere, and the prefix is unknown, as it is where
/// the file cannot be read.
async fn told(vars: &[(String, String)]) -> Result<String, PrefixError> {
    if let Some(prefix) = only(named(vars, SETTING))? {
        return Ok(prefix.to_owned());
    }
    let profile = only(named(vars, PROFILE_SETTING))?;
    let root = only(named(vars, ROOT))?;
    let host = Path::new(root.unwrap_or_default()).join("host.json");
    match tokio::fs::read_to_string(host).await {
        Ok(host) => written(&host, profile),
        Err(error) if error.kind() == ErrorKind::NotFound && root.is_some() => {
            written("{}", profile)
        }
        Err(_) => Err(PrefixError::Unread),
    }
}

/// What each of `vars` named `name` says. The Functions host reads a name
/// whatever its letters' case, and `__` as `:`.
fn named<'a>(vars: &'a [(String, String)], name: &str) -> impl Iterator<Item = &'a str> {
    vars.iter()
        .filter(move |(found, _)| found.replace("__", ":").eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// The one of `said` there is. Of two, which the Functions host takes is its
/// own affair, so neither is believed.
fn only<T>(mut said: impl Iterator<Item = T>) -> Result<Option<T>, PrefixError> {
    let first = said.next();
    match said.next() {
        Some(_) => Err(PrefixError::Unread),
        None => Ok(first),
    }
}

/// The prefix `host`, the text of a `host.json`, names, or else what `profile`,
/// the one a setting names over the file's, leaves it at.
///
/// The Functions host reads its file with comments and with a comma after the
/// last member, which are no part of JSON, so this does too.
fn written(host: &str, profile: Option<&str>) -> Result<String, PrefixError> {
    let host = host.strip_prefix('\u{feff}').unwrap_or(host);
    let plain = blanked(host);
    let document = parse(&plain, &Options::new()).map_err(|_| PrefixError::Unread)?;
    if !matches!(document.root().value(), Value::Object(_)) {
        return Err(PrefixError::Unread);
    }
    if let Some(prefix) = member(&document, MEMBER)? {
        return Ok(prefix.to_owned());
    }
    let profile = match profile {
        Some(profile) => Some(profile),
        None => member(&document, PROFILE)?,
    };
    // Each profile but the default one takes the prefix away, and a name the
    // Functions host has no profile of is one this does not know.
    let kept = profile.is_none_or(|name| name.is_empty() || name.eq_ignore_ascii_case("default"));
    Ok(if kept {
        DEFAULT.to_owned()
    } else {
        String::new()
    })
}

/// The text `document` holds at `named`, its keys parted by `:`, where it holds
/// anything there.
fn member<'a>(document: &'a Document<'_>, named: &str) -> Result<Option<&'a str>, PrefixError> {
    let found = document
        .nodes()
        .filter(|node| place(node).eq_ignore_ascii_case(named));
    match only(found)? {
        Some(node) => node.as_str().map(Some).ok_or(PrefixError::Unread),
        None => Ok(None),
    }
}

/// Where `node` is, its keys parted by `:`, as the Functions host names a
/// setting: a key that holds a `:` is as many.
fn place(node: &Node<'_>) -> String {
    let steps = node.path().into_iter().map(|step| match step {
        Step::Key(key) => key.to_owned(),
        Step::Index(index) => index.to_string(),
    });
    steps.collect::<Vec<_>>().join(":")
}

#[cfg(test)]
mod tests;
