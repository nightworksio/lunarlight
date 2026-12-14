//! A repository's security alerts: GitHub's code scanning, Dependabot and
//! secret scanning alerts, and GitLab's vulnerabilities, which GitLab
//! lists through its GraphQL API alone. Forgejo raises none.
//!
//! An alert is read for what it is, never for what it found: a secret
//! scanning alert's secret is not read at all, so no value of one reaches
//! the caller or any `Debug`.

mod gitlab;

use jiff::Timestamp;
use serde::Deserialize;

use crate::answer::{at, at_any, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::list::{List, Listed};
use crate::repository::Repository;
use crate::state::Which;

pub use gitlab::Vulnerabilities;

/// What raised an alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AlertTool {
    /// Code scanning: GitHub's, and GitLab's SAST.
    CodeScanning,
    /// The dependencies scanned: GitHub's Dependabot, and GitLab's
    /// dependency scanning.
    DependencyScanning,
    /// Secrets committed: GitHub's secret scanning, and GitLab's secret
    /// detection.
    SecretScanning,
    /// Container images scanned, on GitLab.
    ContainerScanning,
    /// A running application tested, GitLab's DAST.
    Dast,
    /// Fuzzing, GitLab's coverage and API fuzzing.
    Fuzzing,
    /// Any other, such as GitLab's generic reports.
    Other,
}

impl AlertTool {
    /// Every tool, in this order.
    pub const ALL: [Self; 7] = [
        Self::CodeScanning,
        Self::DependencyScanning,
        Self::SecretScanning,
        Self::ContainerScanning,
        Self::Dast,
        Self::Fuzzing,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CodeScanning => "code_scanning",
            Self::DependencyScanning => "dependency_scanning",
            Self::SecretScanning => "secret_scanning",
            Self::ContainerScanning => "container_scanning",
            Self::Dast => "dast",
            Self::Fuzzing => "fuzzing",
            Self::Other => "other",
        }
    }

    /// Where GitHub lists its alerts below a repository, where GitHub
    /// raises them.
    const fn github(self) -> Option<&'static str> {
        match self {
            Self::CodeScanning => Some("/code-scanning/alerts"),
            Self::DependencyScanning => Some("/dependabot/alerts"),
            Self::SecretScanning => Some("/secret-scanning/alerts"),
            _ => None,
        }
    }
}

/// Where an alert stands, as every forge's states are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AlertState {
    /// Open: GitHub's `open`, and GitLab's detected or confirmed.
    Open,
    /// Fixed: GitHub's `fixed`, a secret scanning alert resolved as
    /// revoked, and GitLab's resolved.
    Fixed,
    /// Closed without a fix: dismissed, by a person or by GitHub, or a
    /// secret scanning alert resolved otherwise than as revoked.
    Dismissed,
    /// A state not read here, which the forge's own word names.
    Other,
}

impl AlertState {
    /// Every state, in this order.
    pub const ALL: [Self; 4] = [Self::Open, Self::Fixed, Self::Dismissed, Self::Other];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Fixed => "fixed",
            Self::Dismissed => "dismissed",
            Self::Other => "other",
        }
    }
}

/// How severe an alert is, as every forge's words are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Severity {
    /// Critical.
    Critical,
    /// High.
    High,
    /// Medium, and GitHub's `moderate` of a Dependabot alert.
    Medium,
    /// Low.
    Low,
    /// GitLab's informational.
    Info,
    /// GitLab's unknown.
    Unknown,
    /// A code scanning rule's error, where its alert has no security
    /// severity.
    Error,
    /// A code scanning rule's warning.
    Warning,
    /// A code scanning rule's note.
    Note,
}

impl Severity {
    /// Every severity, in this order.
    pub const ALL: [Self; 9] = [
        Self::Critical,
        Self::High,
        Self::Medium,
        Self::Low,
        Self::Info,
        Self::Unknown,
        Self::Error,
        Self::Warning,
        Self::Note,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Info => "info",
            Self::Unknown => "unknown",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }

    /// The severity a forge names `said`, in any case, where it names one:
    /// GitHub's `moderate` is medium.
    fn named(said: &str) -> Option<Self> {
        let said = said.to_ascii_lowercase();
        if said == "moderate" {
            return Some(Self::Medium);
        }
        Self::ALL.into_iter().find(|severity| severity.name() == said)
    }
}

/// A security alert, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    tool: AlertTool,
    number: u64,
    state: AlertState,
    said: String,
    severity: Option<Severity>,
    rule: Option<String>,
    summary: Option<String>,
    package: Option<String>,
    ecosystem: Option<String>,
    path: Option<String>,
    resolution: Option<String>,
    url: String,
    created: Timestamp,
    updated: Option<Timestamp>,
    closed: Option<Timestamp>,
}

impl Alert {
    /// What raised it.
    #[must_use]
    pub const fn tool(&self) -> AlertTool {
        self.tool
    }

    /// Its number: GitHub's in the repository for its tool, and GitLab's
    /// vulnerability's id.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Where it stands.
    #[must_use]
    pub const fn state(&self) -> AlertState {
        self.state
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// How severe it is, where the forge says: a code scanning rule's
    /// security severity, or else its severity; a Dependabot advisory's.
    #[must_use]
    pub const fn severity(&self) -> Option<Severity> {
        self.severity
    }

    /// What found it: a code scanning rule's id, a Dependabot advisory's
    /// GHSA id, the type of secret found, or GitLab's first identifier.
    #[must_use]
    pub fn rule(&self) -> Option<&str> {
        self.rule.as_deref()
    }

    /// What it is, in a line: a code scanning rule's description, an
    /// advisory's summary, the name of the type of secret, or GitLab's
    /// title.
    #[must_use]
    pub fn summary(&self) -> Option<&str> {
        self.summary.as_deref()
    }

    /// The package it is in, where a dependency's alert names one.
    #[must_use]
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// The ecosystem of that package, on GitHub, such as `npm`.
    #[must_use]
    pub fn ecosystem(&self) -> Option<&str> {
        self.ecosystem.as_deref()
    }

    /// Where it was found: a manifest's path, a file's, or a container's
    /// image.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Why a secret scanning alert was resolved, as GitHub writes it.
    #[must_use]
    pub fn resolution(&self) -> Option<&str> {
        self.resolution.as_deref()
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// When it was raised.
    #[must_use]
    pub const fn created(&self) -> Timestamp {
        self.created
    }

    /// When it last changed, where the forge says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// When it was fixed, dismissed or resolved, where it was.
    #[must_use]
    pub const fn closed(&self) -> Option<Timestamp> {
        self.closed
    }
}

/// The resolution of a secret scanning alert whose secret was revoked.
const REVOKED: &str = "revoked";

/// The state GitHub names `said`, of an alert resolved as `resolution`.
fn github_state(said: &str, resolution: Option<&str>) -> AlertState {
    match (said, resolution) {
        ("open", _) => AlertState::Open,
        ("fixed", _) | ("resolved", Some(REVOKED)) => AlertState::Fixed,
        ("dismissed" | "auto_dismissed" | "resolved", _) => AlertState::Dismissed,
        _ => AlertState::Other,
    }
}

/// A code scanning alert's rule.
#[derive(Deserialize)]
struct Rule {
    id: Option<String>,
    severity: Option<String>,
    security_severity_level: Option<String>,
    description: Option<String>,
}

/// Where a code scanning result was found.
#[derive(Deserialize)]
struct Location {
    path: Option<String>,
}

/// A code scanning alert's newest result.
#[derive(Deserialize)]
struct Instance {
    location: Option<Location>,
}

/// A Dependabot alert's package.
#[derive(Deserialize)]
struct Package {
    ecosystem: Option<String>,
    name: Option<String>,
}

/// What a Dependabot alert depends on.
#[derive(Deserialize)]
struct Dependency {
    package: Option<Package>,
    manifest_path: Option<String>,
}

/// The advisory a Dependabot alert is of.
#[derive(Deserialize)]
struct Advisory {
    ghsa_id: Option<String>,
    summary: Option<String>,
    severity: Option<String>,
}

/// An alert, as GitHub describes it for any tool: only what is read of it,
/// so a secret's value is never parsed.
#[derive(Deserialize)]
struct HubAlert {
    #[serde(deserialize_with = "number")]
    number: u64,
    state: String,
    html_url: String,
    created_at: String,
    updated_at: Option<String>,
    fixed_at: Option<String>,
    dismissed_at: Option<String>,
    auto_dismissed_at: Option<String>,
    resolved_at: Option<String>,
    resolution: Option<String>,
    rule: Option<Rule>,
    most_recent_instance: Option<Instance>,
    dependency: Option<Dependency>,
    security_advisory: Option<Advisory>,
    secret_type: Option<String>,
    secret_type_display_name: Option<String>,
}

impl HubAlert {
    /// The alert `tool` raised.
    fn read(self, tool: AlertTool) -> Result<Alert, Error> {
        let closed = self
            .fixed_at
            .or(self.dismissed_at)
            .or(self.auto_dismissed_at)
            .or(self.resolved_at);
        let (rule, severity, summary) = match tool {
            AlertTool::CodeScanning => match self.rule {
                Some(rule) => (
                    rule.id,
                    rule.security_severity_level.or(rule.severity),
                    rule.description,
                ),
                None => (None, None, None),
            },
            AlertTool::DependencyScanning => match self.security_advisory {
                Some(advisory) => (advisory.ghsa_id, advisory.severity, advisory.summary),
                None => (None, None, None),
            },
            _ => (self.secret_type, None, self.secret_type_display_name),
        };
        let (package, ecosystem, manifest) = match self.dependency {
            Some(dependency) => match dependency.package {
                Some(package) => (package.name, package.ecosystem, dependency.manifest_path),
                None => (None, None, dependency.manifest_path),
            },
            None => (None, None, None),
        };
        let path = manifest.or_else(|| {
            self.most_recent_instance
                .and_then(|instance| instance.location)
                .and_then(|location| location.path)
        });
        Ok(Alert {
            tool,
            number: self.number,
            state: github_state(&self.state, self.resolution.as_deref()),
            said: self.state,
            severity: severity.as_deref().and_then(Severity::named),
            rule,
            summary,
            package,
            ecosystem,
            path,
            resolution: self.resolution,
            url: self.html_url,
            created: at(&self.created_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(closed.as_deref())?,
        })
    }
}

/// The alerts one page of GitHub's lists, each raised by `tool`, and how
/// many.
fn page(tool: AlertTool, body: &[u8]) -> Result<(Vec<Alert>, usize), Error> {
    let read: Vec<Alert> = json::<Vec<HubAlert>>(body)?
        .into_iter()
        .map(|alert| alert.read(tool))
        .collect::<Result<_, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// A page of GitHub's code scanning alerts.
fn code(_forge: Forge, body: &[u8]) -> Result<(Vec<Alert>, usize), Error> {
    page(AlertTool::CodeScanning, body)
}

/// A page of GitHub's Dependabot alerts.
fn dependencies(_forge: Forge, body: &[u8]) -> Result<(Vec<Alert>, usize), Error> {
    page(AlertTool::DependencyScanning, body)
}

/// A page of GitHub's secret scanning alerts.
fn secrets(_forge: Forge, body: &[u8]) -> Result<(Vec<Alert>, usize), Error> {
    page(AlertTool::SecretScanning, body)
}

/// The flow that lists a repository's alerts: GitHub's listing of one
/// tool's, page by page, or GitLab's GraphQL listing of its
/// vulnerabilities, page by page.
#[derive(Debug)]
#[non_exhaustive]
pub enum Alerts {
    /// GitHub's listing of one tool's alerts.
    Listed(List<Alert>),
    /// GitLab's listing of its vulnerabilities.
    Vulnerabilities(Vulnerabilities),
}

impl lunarlight_http::Flow for Alerts {
    type Output = Option<Listed<Alert>>;
    type Error = Error;

    fn start(&mut self) -> lunarlight_http::Request {
        match self {
            Self::Listed(flow) => flow.start(),
            Self::Vulnerabilities(flow) => flow.start(),
        }
    }

    /// # Errors
    ///
    /// As [`List`] and [`Vulnerabilities`] say.
    fn answer(
        &mut self,
        response: lunarlight_http::Response,
    ) -> Result<lunarlight_http::Step<Self::Output>, Error> {
        match self {
            Self::Listed(flow) => flow.answer(response),
            Self::Vulnerabilities(flow) => flow.answer(response),
        }
    }
}

impl Repository {
    /// The flow that lists its security alerts raised by `tool`, or by any
    /// tool where it names none, the open ones alone where `which` says,
    /// the newest raised first: GitHub's code scanning, Dependabot or
    /// secret scanning alerts, and GitLab's vulnerabilities, which GitLab
    /// lists through its GraphQL API alone and to GitLab Ultimate alone.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which raises none; on GitHub for
    /// every tool, as it lists one at a time, and for a tool it has not;
    /// and for a GitLab project named by its number, as GitLab's GraphQL
    /// API names a project by its path alone.
    pub fn alerts(&self, tool: Option<AlertTool>, which: Which) -> Result<Alerts, Error> {
        match self.forge() {
            Forge::GitHub => {
                let tool = tool.ok_or_else(|| Error::new(Kind::Unsupported))?;
                let below = tool.github().ok_or_else(|| Error::new(Kind::Unsupported))?;
                let size = self.api().read_within().page_on(Forge::GitHub);
                let mut tail = format!("{below}?per_page={size}");
                if which == Which::Open {
                    tail.push_str("&state=open");
                }
                let read = match tool {
                    AlertTool::CodeScanning => code,
                    AlertTool::DependencyScanning => dependencies,
                    _ => secrets,
                };
                Ok(Alerts::Listed(List::new(self, &tail, read)))
            }
            Forge::GitLab => Vulnerabilities::new(self, tool, which).map(Alerts::Vulnerabilities),
            Forge::Forgejo => Err(Error::new(Kind::Unsupported)),
        }
    }
}

#[cfg(test)]
mod tests;
