//! GitLab's vulnerabilities, which GitLab lists through its GraphQL API
//! alone, a page at a time by the cursor each page ends at.

use lunarlight_http::{Flow, Request, Response, Step};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Alert, AlertState, AlertTool, Severity};
use crate::answer::{at, at_any};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql;
use crate::list::Listed;
use crate::repository::{MOST_NUMBER, Repository};
use crate::state::Which;

/// The query of one page of a project's vulnerabilities, the newest
/// detected first, with where each was found as its scan names it.
pub(super) const QUERY: &str = "query($path: ID!, $first: Int!, $after: String, \
$state: [VulnerabilityState!], $reportType: [VulnerabilityReportType!]) { \
project(fullPath: $path) { vulnerabilities(first: $first, after: $after, state: $state, \
reportType: $reportType, sort: detected_desc) { nodes { id title state severity reportType \
detectedAt resolvedAt dismissedAt updatedAt webUrl primaryIdentifier { name } location { \
... on VulnerabilityLocationDependencyScanning { file dependency { package { name } } } \
... on VulnerabilityLocationContainerScanning { image dependency { package { name } } } \
... on VulnerabilityLocationClusterImageScanning { image dependency { package { name } } } \
... on VulnerabilityLocationSast { file } ... on VulnerabilityLocationSecretDetection { file } \
... on VulnerabilityLocationCoverageFuzzing { file } ... on VulnerabilityLocationDast { path } } } \
pageInfo { hasNextPage endCursor } } } }";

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
}

/// The data of one page.
#[derive(Deserialize)]
struct Data {
    project: Option<Project>,
}

/// The project a page is of.
#[derive(Deserialize)]
struct Project {
    vulnerabilities: Option<Connection>,
}

/// One page of vulnerabilities, and where the next begins.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    nodes: Vec<Node>,
    page_info: PageInfo,
}

/// Whether there is a next page, and the cursor it follows.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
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
    resolved_at: Option<String>,
    dismissed_at: Option<String>,
    updated_at: Option<String>,
    web_url: Option<String>,
    primary_identifier: Option<Identifier>,
    location: Option<Location>,
}

/// The number a vulnerability's global id ends in.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no vulnerability's global id.
fn numbered(id: &str) -> Result<u64, Error> {
    id.strip_prefix(GLOBAL_ID)
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|digits| digits.parse::<u64>().ok())
        .filter(|number| *number <= MOST_NUMBER)
        .ok_or_else(|| Error::new(Kind::Malformed))
}

impl Node {
    pub(super) fn read(self) -> Result<Alert, Error> {
        let state = match self.state.as_str() {
            "DETECTED" | "CONFIRMED" => AlertState::Open,
            "RESOLVED" => AlertState::Fixed,
            "DISMISSED" => AlertState::Dismissed,
            _ => AlertState::Other,
        };
        let (path, package) = match self.location {
            Some(location) => (
                location.file.or(location.image).or(location.path),
                location
                    .dependency
                    .and_then(|dependency| dependency.package)
                    .and_then(|package| package.name),
            ),
            None => (None, None),
        };
        let closed = self.resolved_at.or(self.dismissed_at);
        Ok(Alert {
            tool: self
                .report_type
                .as_deref()
                .map_or(AlertTool::Other, AlertTool::reported),
            number: numbered(&self.id)?,
            state,
            said: self.state,
            severity: self.severity.as_deref().and_then(Severity::named),
            rule: self.primary_identifier.and_then(|identifier| identifier.name),
            summary: self.title,
            package,
            ecosystem: None,
            path,
            resolution: None,
            url: self.web_url.ok_or_else(|| Error::new(Kind::Malformed))?,
            created: at(&self.detected_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(closed.as_deref())?,
        })
    }
}

/// The flow that lists a GitLab project's vulnerabilities, the newest
/// detected first, page by page by the cursor each ends at, within the
/// [`Limits`](crate::Limits) of its [`Api`](crate::Api): every one, or
/// nothing where GitLab has no such project, or lists no vulnerabilities
/// of it to the token, as it does on a tier without them.
#[derive(Debug)]
pub struct Vulnerabilities {
    repository: Repository,
    variables: Value,
    pages: usize,
    found: Vec<Alert>,
}

impl Vulnerabilities {
    /// The listing of `repository`'s vulnerabilities `tool` raised, or any
    /// tool where it names none, the open ones alone where `which` says.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `repository` is a project named by its
    /// number, as GitLab's GraphQL API names a project by its path alone.
    pub(crate) fn new(
        repository: &Repository,
        tool: Option<AlertTool>,
        which: Which,
    ) -> Result<Self, Error> {
        if !repository.path().contains('/') {
            return Err(Error::new(Kind::Unsupported));
        }
        let variables = json!({
            "path": repository.path(),
            "first": repository.api().read_within().page_on(Forge::GitLab),
            "after": null,
            "state": (which == Which::Open).then_some(OPEN),
            "reportType": tool.map(AlertTool::report_types),
        });
        Ok(Self {
            repository: repository.clone(),
            variables,
            pages: 0,
            found: Vec::new(),
        })
    }

    /// The request for the page after `cursor`, or the first.
    fn page(&mut self, cursor: Option<String>) -> Request {
        self.pages = self.pages.saturating_add(1);
        if let Some(after) = self.variables.get_mut("after") {
            *after = cursor.map_or(Value::Null, Value::String);
        }
        graphql::request(self.repository.api(), QUERY, &self.variables)
    }

    /// What was found, `whole` where it is every vulnerability GitLab lists.
    fn done(&mut self, whole: bool) -> Step<Option<Listed<Alert>>> {
        let most = self.repository.api().read_within().most_items();
        let whole = whole && self.found.len() <= most;
        let mut items = std::mem::take(&mut self.found);
        items.truncate(most);
        Step::Done(Some(Listed::new(items, whole)))
    }
}

impl Flow for Vulnerabilities {
    type Output = Option<Listed<Alert>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.pages = 0;
        self.found.clear();
        self.page(None)
    }

    /// # Errors
    ///
    /// Where GitLab refuses a page, answers one that is too long or not a
    /// page of vulnerabilities, or lists errors, which
    /// [`Kind::Declined`] says; and [`Kind::Malformed`] where it says there
    /// is a next page but names no cursor for it.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let connection = graphql::data::<Data>(Forge::GitLab, &response)?
            .and_then(|data| data.project)
            .and_then(|project| project.vulnerabilities);
        let Some(connection) = connection else {
            return Ok(Step::Done(None));
        };
        for node in connection.nodes {
            self.found.push(node.read()?);
        }
        if !connection.page_info.has_next_page {
            return Ok(self.done(true));
        }
        let cursor = connection
            .page_info
            .end_cursor
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        let limits = *self.repository.api().read_within();
        if self.found.len() >= limits.most_items() || self.pages >= limits.most_pages() {
            return Ok(self.done(false));
        }
        Ok(Step::Send(self.page(Some(cursor))))
    }
}
