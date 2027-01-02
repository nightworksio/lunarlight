//! GitLab's vulnerabilities, of a project or of every project of a group,
//! which GitLab lists through its GraphQL API alone, a page at a time by
//! the cursor each page ends at.

use lunarlight_http::Response;
use serde::Deserialize;
use serde_json::json;

use super::{Alert, AlertState, AlertTool, Severity, weighed};
use crate::answer::{at, at_any};
#[cfg(feature = "events")]
use crate::answer::{hook_at, hook_at_any};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::graphql::{self, Connection, global_number};
use crate::list::{Graphed, List};
use crate::owner::Owner;
#[cfg(feature = "events")]
use crate::repository::MOST_NUMBER;
use crate::repository::Repository;
use crate::state::Which;

/// The query of one page of the vulnerabilities of what `$holder` is,
/// GitLab's `project` or `group`, the newest detected first, with where
/// each was found as its scan names it, and the fields `$named` adds.
macro_rules! query {
    ($holder:literal, $named:literal) => {
        concat!(
            "query($path: ID!, $first: Int!, $after: String, \
$state: [VulnerabilityState!], $reportType: [VulnerabilityReportType!]) { ",
            $holder,
            "(fullPath: $path) { vulnerabilities(first: $first, after: $after, state: $state, \
reportType: $reportType, sort: detected_desc) { nodes { id title state severity reportType \
detectedAt confirmedAt resolvedAt dismissedAt updatedAt webUrl ",
            $named,
            "primaryIdentifier { name } location { \
... on VulnerabilityLocationDependencyScanning { file dependency { package { name } } } \
... on VulnerabilityLocationContainerScanning { image dependency { package { name } } } \
... on VulnerabilityLocationClusterImageScanning { image dependency { package { name } } } \
... on VulnerabilityLocationSast { file } ... on VulnerabilityLocationSecretDetection { file } \
... on VulnerabilityLocationCoverageFuzzing { file } ... on VulnerabilityLocationDast { path } } } \
pageInfo { hasNextPage endCursor } } } }"
        )
    };
}

/// The query of one page of a project's vulnerabilities.
pub(super) const QUERY: &str = query!("project", "");

/// The query of one page of the vulnerabilities of every project of a
/// group, each with the full path of its project.
pub(super) const GROUP_QUERY: &str = query!("group", "project { fullPath } ");

/// The states of an open vulnerability: detected, and confirmed.
const OPEN: [&str; 2] = ["DETECTED", "CONFIRMED"];

/// What a vulnerability's global id is written after.
const GLOBAL_ID: &str = "gid://gitlab/Vulnerability/";

impl AlertTool {
    /// The report types GitLab's vulnerabilities of the tool are of.
    pub(super) const fn report_types(self) -> &'static [&'static str] {
        match self {
            Self::CodeScanning => &["SAST", "SARIF"],
            Self::DependencyScanning => &["DEPENDENCY_SCANNING"],
            Self::SecretScanning => &["SECRET_DETECTION"],
            Self::ContainerScanning => &[
                "CONTAINER_SCANNING",
                "CLUSTER_IMAGE_SCANNING",
                "CONTAINER_SCANNING_FOR_REGISTRY",
            ],
            Self::Dast => &["DAST"],
            Self::Fuzzing => &["COVERAGE_FUZZING", "API_FUZZING"],
            Self::Other => &["GENERIC"],
        }
    }

    /// The tool GitLab's report type `said` is of.
    pub(super) fn reported(said: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|tool| tool.report_types().contains(&said))
            .unwrap_or(Self::Other)
    }

    /// The tool of the report GitLab's hook names `said`, as its REST API
    /// writes a type, in lower case.
    #[cfg(feature = "events")]
    fn hooked(said: &str) -> Self {
        Self::reported(&said.to_ascii_uppercase())
    }
}

/// The data of one page: of a project's, or of a group's.
#[derive(Deserialize)]
struct Data {
    project: Option<Holder>,
    group: Option<Holder>,
}

/// The project or the group a page is of.
#[derive(Deserialize)]
struct Holder {
    vulnerabilities: Option<Connection<Node>>,
}

/// The project a vulnerability of a group's is in.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    full_path: Option<String>,
}

/// A vulnerability's first identifier.
#[derive(Deserialize)]
struct Identifier {
    name: Option<String>,
}

/// A package, as a vulnerable dependency names it.
#[derive(Deserialize)]
struct Package {
    name: Option<String>,
}

/// A vulnerable dependency.
#[derive(Deserialize)]
struct Dependency {
    package: Option<Package>,
}

/// Where a vulnerability was found, of any scan: what it names of it.
#[derive(Deserialize)]
struct Location {
    file: Option<String>,
    image: Option<String>,
    path: Option<String>,
    dependency: Option<Dependency>,
}

/// A vulnerability, as GitLab's GraphQL API describes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Node {
    id: String,
    title: Option<String>,
    state: String,
    severity: Option<String>,
    report_type: Option<String>,
    detected_at: String,
    confirmed_at: Option<String>,
    resolved_at: Option<String>,
    dismissed_at: Option<String>,
    updated_at: Option<String>,
    web_url: Option<String>,
    primary_identifier: Option<Identifier>,
    location: Option<Location>,
    project: Option<Project>,
}

impl Node {
    pub(super) fn read(self) -> Result<Alert, Error> {
        let state = match self.state.as_str() {
            "DETECTED" | "CONFIRMED" => AlertState::Open,
            "RESOLVED" => AlertState::Fixed,
            "DISMISSED" => AlertState::Dismissed,
            _ => AlertState::Other,
        };
        let (path, package) = found_at(self.location);
        let closed = self.resolved_at.or(self.dismissed_at);
        Ok(Alert {
            tool: self
                .report_type
                .as_deref()
                .map_or(AlertTool::Other, AlertTool::reported),
            number: global_number(&self.id, GLOBAL_ID)?,
            state,
            said: self.state,
            severity: self.severity.as_deref().and_then(Severity::named),
            rule: self
                .primary_identifier
                .and_then(|identifier| identifier.name),
            summary: self.title,
            package,
            ecosystem: None,
            path,
            resolution: None,
            url: self.web_url.ok_or_else(|| Error::new(Kind::Malformed))?,
            repository: self.project.and_then(|project| project.full_path),
            created: at(&self.detected_at)?,
            confirmed: at_any(self.confirmed_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(closed.as_deref())?,
        })
    }
}

/// A vulnerability, as GitLab's hook describes it, its id in its page's
/// URL alone.
#[cfg(feature = "events")]
#[derive(Deserialize)]
pub(crate) struct LabHooked {
    url: String,
    title: Option<String>,
    state: String,
    severity: Option<String>,
    report_type: Option<String>,
    created_at: String,
    confirmed_at: Option<String>,
    resolved_at: Option<String>,
    dismissed_at: Option<String>,
    updated_at: Option<String>,
    #[serde(default)]
    identifiers: Vec<Identifier>,
    location: Option<Location>,
}

#[cfg(feature = "events")]
impl LabHooked {
    /// The alert it describes.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where its URL ends with no id, or a time it names
    /// is none.
    pub(crate) fn read(self) -> Result<Alert, Error> {
        let state = match self.state.as_str() {
            "detected" | "confirmed" => AlertState::Open,
            "resolved" => AlertState::Fixed,
            "dismissed" => AlertState::Dismissed,
            _ => AlertState::Other,
        };
        let number = self
            .url
            .rsplit('/')
            .next()
            .filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|id| id.parse().ok())
            .filter(|id| *id <= MOST_NUMBER)
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        let (path, package) = found_at(self.location);
        let closed = self.resolved_at.or(self.dismissed_at);
        Ok(Alert {
            tool: self
                .report_type
                .as_deref()
                .map_or(AlertTool::Other, AlertTool::hooked),
            number,
            state,
            said: self.state,
            severity: self.severity.as_deref().and_then(Severity::named),
            rule: self
                .identifiers
                .into_iter()
                .next()
                .and_then(|identifier| identifier.name),
            summary: self.title,
            package,
            ecosystem: None,
            path,
            resolution: None,
            url: self.url,
            repository: None,
            created: hook_at(&self.created_at)?,
            confirmed: hook_at_any(self.confirmed_at.as_deref())?,
            updated: hook_at_any(self.updated_at.as_deref())?,
            closed: hook_at_any(closed.as_deref())?,
        })
    }
}

/// Where a vulnerability was found, and the package it is in, where
/// `location` names them.
fn found_at(location: Option<Location>) -> (Option<String>, Option<String>) {
    location.map_or((None, None), |location| {
        let package = location
            .dependency
            .and_then(|dependency| dependency.package)
            .and_then(|package| package.name);
        (location.file.or(location.image).or(location.path), package)
    })
}

/// One page of a project's vulnerabilities, each weighed as a poll does,
/// and the cursor the next begins after: nothing where GitLab has no such
/// project, or lists no vulnerabilities of it to the token, as it does on
/// a tier without them.
///
/// # Errors
///
/// Where GitLab refuses the page, answers one that is too long or not a
/// page of vulnerabilities, or lists errors other than that the project
/// is not there, which [`Kind::Declined`] says, or [`Kind::RateLimited`]
/// where they are the rate limit's; and [`Kind::Malformed`] where it says
/// there is a next page but names no cursor for it.
fn page(forge: Forge, response: &Response) -> Result<Option<Graphed<Alert>>, Error> {
    let connection = graphql::found::<Data>(forge, response)?
        .and_then(|data| data.project.or(data.group))
        .and_then(|holder| holder.vulnerabilities);
    connection
        .map(|connection| connection.graphed(|node| node.read().map(weighed)))
        .transpose()
}

/// The listing of `repository`'s vulnerabilities `tool` raised, or any tool
/// where it names none, the open ones alone where `which` says, the newest
/// detected first, page by page by the cursor each ends at.
///
/// # Errors
///
/// [`Kind::Unsupported`] where `repository` is a project named by its
/// number, as GitLab's GraphQL API names a project by its path alone.
pub(super) fn listing(
    repository: &Repository,
    tool: Option<AlertTool>,
    which: Which,
) -> Result<List<Alert>, Error> {
    if !repository.path().contains('/') {
        return Err(Error::new(Kind::Unsupported));
    }
    Ok(asked(
        repository.api(),
        QUERY,
        repository.path(),
        tool,
        which,
    ))
}

/// The listing of the vulnerabilities `tool` raised, or any tool where it
/// names none, in every project of the GitLab group `group`, the open ones
/// alone where `which` says, the newest detected first, page by page by
/// the cursor each ends at.
pub(super) fn group_listing(group: &Owner, tool: Option<AlertTool>, which: Which) -> List<Alert> {
    asked(group.api(), GROUP_QUERY, group.login(), tool, which)
}

/// The listing `query` asks of what is at the full path `path` on `api`.
fn asked(
    api: &Api,
    query: &'static str,
    path: &str,
    tool: Option<AlertTool>,
    which: Which,
) -> List<Alert> {
    let variables = json!({
        "path": path,
        "first": api.read_within().page_on(Forge::GitLab),
        "after": null,
        "state": (which == Which::Open).then_some(OPEN),
        "reportType": tool.map(AlertTool::report_types),
    });
    List::graphed(api, query, variables, page)
}
