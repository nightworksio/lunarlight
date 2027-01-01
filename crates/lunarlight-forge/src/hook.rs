//! A repository's and an owner's webhooks and GitLab's integrations,
//! listed and made, a hook's secret held as one.
//!
//! Where a hook delivers is held as a secret too, as a chat's incoming
//! webhook is reached by its URL alone and the URL is its credential: no
//! `Debug` shows it. GitHub and Forgejo list each hook's events by their
//! own names; GitLab writes a flag for each kind of event, which is read
//! as the name of each flag that is on.

use lunarlight_http::Method;
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::answer::{Counted, filled, json, number};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::owner::{Owner, OwnerKind};
use crate::repository::{Repository, numbered};
use crate::single::{Create, Get};

/// What GitLab names each of its flags of an event after.
const GITLAB_EVENTS: &str = "_events";

/// What GitLab writes of a hook that delivers.
const EXECUTABLE: &str = "executable";

/// What a made hook's payloads are sent as on GitHub and Forgejo.
const CONTENT_TYPE: &str = "json";

/// The kind of hook made on Forgejo: Gitea's, which Forgejo makes too, so
/// one made on either is signed alike.
const FORGEJO_KIND: &str = "gitea";

/// The kind of a Forgejo hook that writes to a Matrix room.
const MATRIX: &str = "matrix";

/// A webhook of a repository or an owner, or a GitLab integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    id: u64,
    url: Option<Secret<String>>,
    events: Vec<String>,
    active: Option<bool>,
    masked: Vec<String>,
    kind: Option<String>,
    matrix: Option<MatrixRoom>,
}

/// The room of a Matrix server a Forgejo hook writes to. The token it
/// writes with is a header Forgejo lists beside it, which is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixRoom {
    homeserver: String,
    room: String,
}

impl MatrixRoom {
    /// The URL of the homeserver.
    #[must_use]
    pub fn homeserver(&self) -> &str {
        &self.homeserver
    }

    /// The room's id, such as `!abc:example.org`, as it was given.
    #[must_use]
    pub fn room(&self) -> &str {
        &self.room
    }
}

impl Hook {
    /// Its id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Where it delivers, held as a secret, where the forge says. It is not
    /// whole where [`masked`](Self::masked) names any part of it.
    #[must_use]
    pub const fn url(&self) -> Option<&Secret<String>> {
        self.url.as_ref()
    }

    /// The names of the parts of its URL GitLab masks, its `url_variables`:
    /// each stands in the URL as its name in braces, such as `{token}`, and
    /// GitLab never says its value. A hook with any cannot be made again
    /// elsewhere by its URL, which has to be asked of whoever holds it.
    #[must_use]
    pub fn masked(&self) -> &[String] {
        &self.masked
    }

    /// What it writes to, by Forgejo's own name: `forgejo` or `gitea` for a
    /// webhook, or a service whose own form it writes, such as `slack` or
    /// `matrix`. The other forges name none.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// The Matrix room it writes to, where it is a Forgejo hook of that
    /// kind and Forgejo names both the homeserver and the room.
    #[must_use]
    pub const fn matrix(&self) -> Option<&MatrixRoom> {
        self.matrix.as_ref()
    }

    /// The events it is sent, by the forge's own names: GitHub's and
    /// Forgejo's as they list them, and each of GitLab's flags that is on,
    /// such as `push_events`, in the order of their names.
    #[must_use]
    pub fn events(&self) -> &[String] {
        &self.events
    }

    /// Whether it delivers, where the forge says: GitHub's and Forgejo's
    /// `active`, and GitLab's where it says whether it disabled the hook
    /// after its deliveries failed.
    #[must_use]
    pub const fn active(&self) -> Option<bool> {
        self.active
    }
}

/// A GitLab integration of a project: a service it is joined to, such as
/// a chat's, set up by its slug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Integration {
    id: Option<u64>,
    slug: String,
    title: String,
    active: bool,
    events: Vec<String>,
}

impl Integration {
    /// Its id, where GitLab names one: an integration never set up has
    /// none.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Its slug, which names the service, such as `slack`.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    /// Its title, as GitLab shows it.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether it is on.
    #[must_use]
    pub const fn active(&self) -> bool {
        self.active
    }

    /// Each of its flags of an event that is on, by GitLab's name, in the
    /// order of their names.
    #[must_use]
    pub fn events(&self) -> &[String] {
        &self.events
    }
}

/// How a GitHub repository's hook is configured, which its listing shows
/// in part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookConfig {
    url: Option<Secret<String>>,
    content_type: Option<String>,
}

impl HookConfig {
    /// Where it delivers, held as a secret, where GitHub says.
    #[must_use]
    pub const fn url(&self) -> Option<&Secret<String>> {
        self.url.as_ref()
    }

    /// What its payloads are sent as, `json` or `form`, where GitHub says.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }
}

/// A kind of event a hook is made to be sent, each forge's own names for
/// it sent in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HookEvent {
    /// A push to a branch: GitHub's and Forgejo's `push`, GitLab's
    /// `push_events`.
    Push,
    /// A tag pushed: GitLab's `tag_push_events`; GitHub and Forgejo send
    /// one as a `push`, among the branches' pushes.
    Tag,
    /// A release published, changed or removed: `release`, GitLab's
    /// `releases_events`.
    Release,
    /// A pipeline or a workflow run: GitHub's `workflow_run`, GitLab's
    /// `pipeline_events`.
    Pipeline,
    /// A security tool's alert: GitHub's `code_scanning_alert`,
    /// `dependabot_alert` and `secret_scanning_alert`, GitLab's
    /// `vulnerability_events`.
    Vulnerability,
    /// A pull request or a merge request: `pull_request`, GitLab's
    /// `merge_requests_events`.
    MergeRequest,
    /// An issue: `issues`, GitLab's `issues_events`.
    Issue,
    /// A confidential issue, GitLab's `confidential_issues_events`.
    ConfidentialIssue,
    /// A milestone: GitHub's `milestone`, GitLab's `milestone_events`.
    Milestone,
    /// A deployment: GitHub's `deployment` and `deployment_status`,
    /// GitLab's `deployment_events`.
    Deployment,
}

impl HookEvent {
    /// Every kind, in this order.
    pub const ALL: [Self; 10] = [
        Self::Push,
        Self::Tag,
        Self::Release,
        Self::Pipeline,
        Self::Vulnerability,
        Self::MergeRequest,
        Self::Issue,
        Self::ConfidentialIssue,
        Self::Milestone,
        Self::Deployment,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Tag => "tag",
            Self::Release => "release",
            Self::Pipeline => "pipeline",
            Self::Vulnerability => "vulnerability",
            Self::MergeRequest => "merge_request",
            Self::Issue => "issue",
            Self::ConfidentialIssue => "confidential_issue",
            Self::Milestone => "milestone",
            Self::Deployment => "deployment",
        }
    }

    /// The flag GitLab turns it on by.
    const fn gitlab(self) -> &'static str {
        match self {
            Self::Push => "push_events",
            Self::Tag => "tag_push_events",
            Self::Release => "releases_events",
            Self::Pipeline => "pipeline_events",
            Self::Vulnerability => "vulnerability_events",
            Self::MergeRequest => "merge_requests_events",
            Self::Issue => "issues_events",
            Self::ConfidentialIssue => "confidential_issues_events",
            Self::Milestone => "milestone_events",
            Self::Deployment => "deployment_events",
        }
    }

    /// The events GitHub or Forgejo sends it as: none where the forge has
    /// no such event, as Forgejo names its runs' events by their outcome
    /// in words that differ between its versions, and neither has
    /// confidential issues.
    const fn named(self, forge: Forge) -> &'static [&'static str] {
        match (self, forge) {
            (Self::Push | Self::Tag, _) => &["push"],
            (Self::Release, _) => &["release"],
            (Self::MergeRequest, _) => &["pull_request"],
            (Self::Issue, _) => &["issues"],
            (Self::Pipeline, Forge::GitHub) => &["workflow_run"],
            (Self::Vulnerability, Forge::GitHub) => &[
                "code_scanning_alert",
                "dependabot_alert",
                "secret_scanning_alert",
            ],
            (Self::Milestone, Forge::GitHub) => &["milestone"],
            (Self::Deployment, Forge::GitHub) => &["deployment", "deployment_status"],
            _ => &[],
        }
    }
}

/// A webhook to make: where it delivers, the secret each delivery is
/// signed with, and the events it is sent.
///
/// Its `Debug` shows where it delivers by its length alone, and no secret.
#[derive(Clone)]
pub struct NewHook {
    url: String,
    secret: Secret<String>,
    events: Vec<HookEvent>,
}

impl NewHook {
    /// A hook delivering to `url`, each delivery signed with `secret`, as
    /// `lunarlight-webhook` checks one, sent `events`.
    #[must_use]
    pub fn new(url: &str, secret: Secret<String>, events: &[HookEvent]) -> Self {
        Self {
            url: url.to_owned(),
            secret,
            events: events.to_vec(),
        }
    }

    /// Where it delivers.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The secret each delivery is signed with.
    #[must_use]
    pub const fn secret(&self) -> &Secret<String> {
        &self.secret
    }

    /// The events it is sent.
    #[must_use]
    pub fn events(&self) -> &[HookEvent] {
        &self.events
    }

    /// The body `forge` makes it from.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where it names no URL, no secret or no event; and
    /// [`Kind::Unsupported`] where an event is one the forge has no word
    /// for.
    fn body(&self, forge: Forge) -> Result<Value, Error> {
        if self.url.is_empty() || self.secret.expose().is_empty() || self.events.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        let secret = self.secret.expose().as_str();
        if forge == Forge::GitLab {
            let mut body = Map::new();
            body.insert("url".to_owned(), json!(self.url));
            body.insert("token".to_owned(), json!(secret));
            for event in HookEvent::ALL {
                body.insert(
                    event.gitlab().to_owned(),
                    json!(self.events.contains(&event)),
                );
            }
            return Ok(Value::Object(body));
        }
        let mut sent: Vec<&str> = Vec::new();
        for event in HookEvent::ALL
            .into_iter()
            .filter(|event| self.events.contains(event))
        {
            let words = event.named(forge);
            if words.is_empty() {
                return Err(Error::new(Kind::Unsupported));
            }
            for word in words {
                if !sent.contains(word) {
                    sent.push(word);
                }
            }
        }
        let config = json!({ "url": self.url, "content_type": CONTENT_TYPE, "secret": secret });
        Ok(match forge {
            Forge::Forgejo => json!({
                "type": FORGEJO_KIND, "active": true, "events": sent, "config": config,
            }),
            Forge::GitHub | Forge::GitLab => json!({
                "name": "web", "active": true, "events": sent, "config": config,
            }),
        })
    }
}

/// Where it delivers by its length alone, the events, and no secret.
impl std::fmt::Debug for NewHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewHook")
            .field("url", &self.url.len())
            .field("secret", &self.secret)
            .field("events", &self.events)
            .finish()
    }
}

/// A hook's configuration, as GitHub and Forgejo write it.
#[derive(Deserialize)]
struct HubConfig {
    url: Option<String>,
    content_type: Option<String>,
}

/// A hook, as GitHub and Forgejo write one.
#[derive(Deserialize)]
struct HubHook {
    #[serde(deserialize_with = "number")]
    id: u64,
    config: Option<HubConfig>,
    #[serde(default)]
    events: Vec<String>,
    active: Option<bool>,
    url: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    metadata: Option<Value>,
}

/// What Forgejo says of a Matrix hook beside it.
#[derive(Deserialize)]
struct MatrixMeta {
    #[serde(default, deserialize_with = "filled")]
    homeserver_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    room_id: Option<String>,
}

impl HubHook {
    /// The hook, as `forge` writes one: Forgejo names where it delivers
    /// beside its `config` too, which it deprecates, and the kind of hook;
    /// GitHub's `url` is the hook's own in its API, and its `type` whose it
    /// is.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where what Forgejo says of a Matrix hook is not
    /// as it writes it.
    fn read(self, forge: Forge) -> Result<Hook, Error> {
        let forgejo = forge == Forge::Forgejo;
        let configured = self.config.and_then(|config| config.url);
        let kind = self.kind.filter(|_| forgejo);
        let matrix = match self.metadata {
            Some(said) if kind.as_deref() == Some(MATRIX) => {
                let said: MatrixMeta =
                    serde_json::from_value(said).map_err(|_| Error::new(Kind::Malformed))?;
                said.homeserver_url
                    .zip(said.room_id)
                    .map(|(homeserver, room)| MatrixRoom { homeserver, room })
            }
            _ => None,
        };
        Ok(Hook {
            id: self.id,
            url: configured
                .or_else(|| self.url.filter(|_| forgejo))
                .map(Secret::new),
            events: self.events,
            active: self.active,
            masked: Vec::new(),
            kind,
            matrix,
        })
    }
}

/// A part of a hook's URL GitLab masks, by its name alone.
#[derive(Deserialize)]
struct LabVariable {
    key: String,
}

/// What GitLab writes of a hook or an integration but its flags.
#[derive(Deserialize)]
struct LabHead {
    id: Option<Counted>,
    url: Option<String>,
    alert_status: Option<String>,
    slug: Option<String>,
    title: Option<String>,
    active: Option<bool>,
    url_variables: Option<Vec<LabVariable>>,
}

/// What `fields`, a hook or an integration as GitLab writes one, say:
/// what they say but its flags, and the name of each of its flags that is
/// on, in the order of their names.
///
/// # Errors
///
/// [`Kind::Malformed`] where a flag is not true or false.
fn flagged(fields: Map<String, Value>) -> Result<(LabHead, Vec<String>), Error> {
    let mut events = Vec::new();
    for (name, value) in &fields {
        if !name.ends_with(GITLAB_EVENTS) {
            continue;
        }
        match value {
            Value::Bool(true) => events.push(name.clone()),
            Value::Bool(false) | Value::Null => {}
            _ => return Err(Error::new(Kind::Malformed)),
        }
    }
    // serde_json's map is in the order of its keys, or with its
    // `preserve_order` in the order they were written; sorted, they are in
    // one order whichever a build has.
    events.sort_unstable();
    let head =
        serde_json::from_value(Value::Object(fields)).map_err(|_| Error::new(Kind::Malformed))?;
    Ok((head, events))
}

/// The hook `fields` are, as GitLab writes one.
fn lab_hook(fields: Map<String, Value>) -> Result<Hook, Error> {
    let (head, events) = flagged(fields)?;
    let Some(Counted(id)) = head.id else {
        return Err(Error::new(Kind::Malformed));
    };
    Ok(Hook {
        id,
        url: head.url.map(Secret::new),
        events,
        active: head.alert_status.map(|said| said == EXECUTABLE),
        masked: head
            .url_variables
            .unwrap_or_default()
            .into_iter()
            .map(|variable| variable.key)
            .collect(),
        kind: None,
        matrix: None,
    })
}

/// Each item of the list `body` holds, each an object.
fn objects(body: &[u8]) -> Result<Vec<Map<String, Value>>, Error> {
    json(body)
}

/// The hooks one page of `forge`'s lists, and how many.
fn hooks(forge: Forge, body: &[u8]) -> Result<(Vec<Hook>, usize), Error> {
    let read: Vec<Hook> = match forge {
        Forge::GitLab => objects(body)?
            .into_iter()
            .map(lab_hook)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubHook>>(body)?
            .into_iter()
            .map(|hook| hook.read(forge))
            .collect::<Result<_, _>>()?,
    };
    let listed = read.len();
    Ok((read, listed))
}

/// The hook `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Hook>, Error> {
    Ok(Some(match forge {
        Forge::GitLab => lab_hook(json(body)?)?,
        Forge::GitHub | Forge::Forgejo => json::<HubHook>(body)?.read(forge)?,
    }))
}

/// The integrations one page of GitLab's lists, and how many.
fn integrations(_: Forge, body: &[u8]) -> Result<(Vec<Integration>, usize), Error> {
    let read = objects(body)?
        .into_iter()
        .map(|fields| {
            let (head, events) = flagged(fields)?;
            let (Some(slug), Some(title)) = (head.slug, head.title) else {
                return Err(Error::new(Kind::Malformed));
            };
            Ok(Integration {
                id: head.id.map(|Counted(id)| id),
                slug,
                title,
                active: head.active.unwrap_or(false),
                events,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// The configuration GitHub answered with.
fn config(_: Forge, body: &[u8]) -> Result<Option<HookConfig>, Error> {
    let read: HubConfig = json(body)?;
    Ok(Some(HookConfig {
        url: read.url.map(Secret::new),
        content_type: read.content_type,
    }))
}

impl Repository {
    /// The query a listing of its hooks or integrations asks with.
    fn hooks_query(&self) -> String {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        format!("?{}={size}", sized(forge))
    }

    /// The flow that lists its webhooks, each with where it delivers held
    /// as a secret.
    #[must_use]
    pub fn hooks(&self) -> List<Hook> {
        List::new(self, &format!("/hooks{}", self.hooks_query()), hooks)
    }

    /// The flow that lists its GitLab integrations, each a service it may
    /// be joined to, whether it is or not.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, which have none.
    pub fn integrations(&self) -> Result<List<Integration>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let tail = format!("/integrations{}", self.hooks_query());
        Ok(List::new(self, &tail, integrations))
    }

    /// The flow that reads how its GitHub hook `id` is configured, which
    /// its listing shows in part: it, or nothing where there is no such
    /// hook.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, whose listing shows a
    /// hook whole; and [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn hook_config(&self, id: u64) -> Result<Get<HookConfig>, Error> {
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        let tail = format!("/hooks/{}/config", numbered(id)?);
        Ok(Get::new(Forge::GitHub, self.get(&tail), config))
    }

    /// The flow that makes the webhook `new` names, which each forge signs
    /// each delivery of with its secret, sent as a sealed body: the hook
    /// the forge made. GitLab is sent a flag for each of its kinds of
    /// event, those not asked for off, as it sends pushes unless told not
    /// to. Its request is not said to be repeatable: sent twice, it makes
    /// two.
    ///
    /// # Errors
    ///
    /// As [`NewHook`]'s body is refused: [`Kind::Empty`] where it names no
    /// URL, no secret or no event, and [`Kind::Unsupported`] where an event
    /// is one the forge has no word for.
    pub fn create_hook(&self, new: &NewHook) -> Result<Create<Hook>, Error> {
        let body = new.body(self.forge())?;
        let request = self.sealed_with(Method::Post, "/hooks", &body, new.secret());
        Ok(Create::new(self.forge(), request, one))
    }
}

impl Owner {
    /// The flow that lists its webhooks: an organization's on GitHub and
    /// Forgejo, and a group's on GitLab, each with where it delivers held
    /// as a secret.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a user, whose hooks no forge lists to
    /// another.
    pub fn hooks(&self) -> Result<List<Hook>, Error> {
        if self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let forge = self.forge();
        let first = format!("{}/hooks?{}={}", self.url(), sized(forge), self.page_size());
        Ok(List::of(self.api(), first, hooks))
    }
}

#[cfg(test)]
mod tests;
