//! The repositories an owner holds: an organization's, a GitLab group's or
//! a user's, each page of them asked in one query of GitHub's and GitLab's
//! GraphQL APIs, in the order a caller asks where the forge lists in it,
//! and listed by Forgejo's REST API, which has no GraphQL; the same by every
//! forge's REST API, for a caller that asks again only what changed; and the
//! custom properties of a GitHub organization's repositories.

use std::collections::BTreeMap;

use jiff::Timestamp;
use lunarlight_http::{Response, Stamped};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::{Value, json};

use crate::answer::{at_any, filled, json, number};
use crate::api::{Forge, sized};
use crate::details::{Property, set};
use crate::error::{Error, Kind};
use crate::graphql::{self, Connection, GITLAB_PROJECT, global_number};
use crate::list::{Graphed, List, Weighed};
use crate::owner::{Owner, OwnerKind};

/// Who may see a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Visibility {
    /// Anyone.
    Public,
    /// Anyone signed in to the instance, or on GitHub anyone in the
    /// enterprise.
    Internal,
    /// Those it is shared with.
    Private,
}

impl Visibility {
    /// Every visibility, in this order.
    pub const ALL: [Self; 3] = [Self::Public, Self::Internal, Self::Private];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Internal => "internal",
            Self::Private => "private",
        }
    }

    /// The visibility a forge names `said`, in any ASCII case, as GitHub
    /// writes `PUBLIC` and GitLab `public`: any name but public and
    /// internal is private, so one a forge adds is never read as more open
    /// than it is.
    pub(crate) fn named(said: &str) -> Self {
        if said.eq_ignore_ascii_case(Self::Public.name()) {
            Self::Public
        } else if said.eq_ignore_ascii_case(Self::Internal.name()) {
            Self::Internal
        } else {
            Self::Private
        }
    }

    /// The visibility Forgejo's flags give: private unless it says it is
    /// not, and internal where it says so.
    pub(crate) const fn flagged(private: Option<bool>, internal: bool) -> Self {
        match (private, internal) {
            (Some(false), true) => Self::Internal,
            (Some(false), false) => Self::Public,
            _ => Self::Private,
        }
    }
}

/// A repository, as its owner's listing describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedRepository {
    id: u64,
    name: String,
    path: String,
    description: Option<String>,
    url: String,
    visibility: Visibility,
    archived: bool,
    fork: bool,
    default_branch: Option<String>,
    topics: Vec<String>,
    properties: Option<Vec<(String, Vec<String>)>>,
    template: bool,
    language: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
    pushed: Option<Timestamp>,
}

impl OwnedRepository {
    /// Its id on the forge, which stays the same where it is renamed or
    /// moved: GitHub's `databaseId`, and on GitLab the project's number,
    /// which names it to [`Api::project`](crate::Api::project).
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its own name, the last of its path: on GitLab the project's path,
    /// and not its name, which may hold spaces.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its full path, which names it to
    /// [`Api::repository`](crate::Api::repository): `owner/name`, or a
    /// GitLab project's `group/subgroup/name`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What it says it is, where it says anything.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Who may see it.
    #[must_use]
    pub const fn visibility(&self) -> Visibility {
        self.visibility
    }

    /// Whether it is archived, and takes no more changes.
    #[must_use]
    pub const fn archived(&self) -> bool {
        self.archived
    }

    /// Whether it is a fork of another. GitLab names the project a fork was
    /// made from only where the token may see it, so a fork of one it may
    /// not see is read as none.
    #[must_use]
    pub const fn fork(&self) -> bool {
        self.fork
    }

    /// Its default branch, where it has one: an empty repository has none.
    #[must_use]
    pub fn default_branch(&self) -> Option<&str> {
        self.default_branch.as_deref()
    }

    /// Its topics, in the order the forge lists them.
    #[must_use]
    pub fn topics(&self) -> &[String] {
        &self.topics
    }

    /// The custom properties GitHub sets on it, each with its values, by
    /// name: one GitHub leaves unset is left out. They are nothing where the
    /// listing does not say them, as GitHub's REST API alone does, in
    /// [`repositories_by_rest`](Owner::repositories_by_rest): a caller that
    /// needs them of every repository of an organization asks for its
    /// [`custom_properties`](Owner::custom_properties).
    #[must_use]
    pub fn properties(&self) -> Option<&[(String, Vec<String>)]> {
        self.properties.as_deref()
    }

    /// Whether it is a template that others are made from: GitHub's and
    /// Forgejo's mark, and never on GitLab, which marks no project one.
    #[must_use]
    pub const fn template(&self) -> bool {
        self.template
    }

    /// The language most of its code is in, as GitHub and Forgejo name it,
    /// where they name one; GitLab's listing names none.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// When it was made, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, where the forge says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// When a commit was last pushed to it, where the forge says: GitHub's
    /// last push, and GitLab's last activity, a push or any other change;
    /// Forgejo says none.
    #[must_use]
    pub const fn pushed(&self) -> Option<Timestamp> {
        self.pushed
    }
}

/// The order an owner's repositories are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RepositoryOrder {
    /// By name, as GitHub lists them unless asked otherwise, and GitLab by
    /// full path.
    ByName,
    /// The oldest first, as Forgejo lists them.
    ByCreation,
    /// The most recently pushed to first: on GitLab the most recently
    /// active first.
    Pushed,
}

impl RepositoryOrder {
    /// Every order, in this order.
    pub const ALL: [Self; 3] = [Self::ByName, Self::ByCreation, Self::Pushed];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ByName => "by_name",
            Self::ByCreation => "by_creation",
            Self::Pushed => "pushed",
        }
    }

    /// How GitHub's and GitLab's REST APIs are asked for it: by what, and
    /// which way. None on Forgejo, which is asked for no order.
    const fn by_rest(self, forge: Forge) -> Option<[(&'static str, &'static str); 2]> {
        Some(match (forge, self) {
            (Forge::GitHub, Self::ByName) => [("sort", "full_name"), ("direction", "asc")],
            (Forge::GitHub, Self::ByCreation) => [("sort", "created"), ("direction", "asc")],
            (Forge::GitHub, Self::Pushed) => [("sort", "pushed"), ("direction", "desc")],
            (Forge::GitLab, Self::ByName) => [("order_by", "path"), ("sort", "asc")],
            (Forge::GitLab, Self::ByCreation) => [("order_by", "id"), ("sort", "asc")],
            (Forge::GitLab, Self::Pushed) => [("order_by", "last_activity_at"), ("sort", "desc")],
            (Forge::Forgejo, _) => return None,
        })
    }

    /// GitHub's `orderBy` of it.
    fn github(self) -> Value {
        let (field, direction) = match self {
            Self::ByName => ("NAME", "ASC"),
            Self::ByCreation => ("CREATED_AT", "ASC"),
            Self::Pushed => ("PUSHED_AT", "DESC"),
        };
        json!({ "field": field, "direction": direction })
    }
}

/// The query of one page of a GitHub organization's or user's
/// repositories, those it owns alone, in the order `$order` asks, each with
/// its topics: the 20 GitHub lets a repository have, all of them.
pub(crate) const GITHUB_QUERY: &str = "query($login: String!, $first: Int!, $after: String, \
$order: RepositoryOrder!) { owner: repositoryOwner(login: $login) { repositories(first: $first, \
after: $after, ownerAffiliations: [OWNER], orderBy: $order) { nodes { databaseId name \
nameWithOwner description url visibility isArchived isFork isTemplate primaryLanguage { name } \
defaultBranchRef { name } repositoryTopics(first: 20) { nodes { topic { name } } } createdAt \
updatedAt pushedAt } pageInfo { hasNextPage endCursor } } } }";

/// The query of one page of a GitLab group's or user's projects, in the
/// order `$sort` asks, or GitLab's own where it is `null`, those of its
/// subgroups too where `$subgroups` says.
pub(crate) const GITLAB_QUERY: &str = "query($login: ID!, $first: Int!, $after: String, \
$subgroups: Boolean!, $sort: NamespaceProjectSort) { owner: namespace(fullPath: $login) { \
repositories: projects(first: $first, after: $after, includeSubgroups: $subgroups, sort: \
$sort) { nodes { id path fullPath description webUrl visibility archived forkedFrom { id } \
repository { rootRef } topics createdAt updatedAt lastActivityAt } pageInfo { hasNextPage \
endCursor } } } }";

/// The data of one page, by the names the queries give it.
#[derive(Deserialize)]
struct Data<N> {
    owner: Option<Owned<N>>,
}

/// The owner a page is of.
#[derive(Deserialize)]
struct Owned<N> {
    repositories: Option<Connection<N>>,
}

/// A branch, as GitHub names a repository's default one.
#[derive(Deserialize)]
struct Named {
    name: String,
}

/// A repository's topics, as GitHub lists them.
#[derive(Deserialize)]
struct HubTopics {
    nodes: Vec<HubTopic>,
}

/// One of a repository's topics, as GitHub names it.
#[derive(Deserialize)]
struct HubTopic {
    topic: Named,
}

/// A repository, as GitHub's GraphQL API describes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HubNode {
    #[serde(deserialize_with = "number")]
    database_id: u64,
    name: String,
    name_with_owner: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    url: String,
    visibility: String,
    is_archived: bool,
    is_fork: bool,
    #[serde(default)]
    is_template: bool,
    primary_language: Option<Named>,
    default_branch_ref: Option<Named>,
    repository_topics: HubTopics,
    created_at: Option<String>,
    updated_at: Option<String>,
    pushed_at: Option<String>,
}

/// What GitLab names of a project's repository.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabRepository {
    root_ref: Option<String>,
}

/// A project, as GitLab's GraphQL API describes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabNode {
    id: String,
    path: String,
    full_path: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    web_url: Option<String>,
    visibility: Option<String>,
    archived: Option<bool>,
    forked_from: Option<IgnoredAny>,
    repository: Option<LabRepository>,
    topics: Option<Vec<String>>,
    created_at: Option<String>,
    updated_at: Option<String>,
    last_activity_at: Option<String>,
}

/// A repository, as GitHub's and Forgejo's REST APIs list an owner's: what
/// GitHub alone names is none on Forgejo.
#[derive(Deserialize)]
struct RestRepository {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    full_name: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    html_url: String,
    visibility: Option<String>,
    private: Option<bool>,
    #[serde(default)]
    internal: bool,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    fork: bool,
    #[serde(default, deserialize_with = "filled")]
    default_branch: Option<String>,
    topics: Option<Vec<String>>,
    custom_properties: Option<BTreeMap<String, Option<Property>>>,
    // GitHub names the first and Forgejo the second.
    is_template: Option<bool>,
    template: Option<bool>,
    #[serde(default, deserialize_with = "filled")]
    language: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    pushed_at: Option<String>,
}

/// A project, as GitLab's REST API lists an owner's.
#[derive(Deserialize)]
struct RestProject {
    #[serde(deserialize_with = "number")]
    id: u64,
    path: String,
    path_with_namespace: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    web_url: String,
    visibility: Option<String>,
    #[serde(default)]
    archived: bool,
    forked_from_project: Option<IgnoredAny>,
    #[serde(default, deserialize_with = "filled")]
    default_branch: Option<String>,
    topics: Option<Vec<String>>,
    created_at: Option<String>,
    updated_at: Option<String>,
    last_activity_at: Option<String>,
}

/// A repository as a listing weighs it: by its id alone, as no poll reads
/// an owner's repositories back.
fn weighed(repository: OwnedRepository) -> Weighed<OwnedRepository> {
    (
        Stamped::new(repository.id.to_string(), None),
        Some(repository),
    )
}

impl HubNode {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: self.database_id,
            name: self.name,
            path: self.name_with_owner,
            description: self.description,
            url: self.url,
            visibility: Visibility::named(&self.visibility),
            archived: self.is_archived,
            fork: self.is_fork,
            default_branch: self.default_branch_ref.map(|branch| branch.name),
            topics: self
                .repository_topics
                .nodes
                .into_iter()
                .map(|node| node.topic.name)
                .collect(),
            properties: None,
            template: self.is_template,
            language: self.primary_language.map(|language| language.name),
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            pushed: at_any(self.pushed_at.as_deref())?,
        })
    }
}

impl LabNode {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: global_number(&self.id, GITLAB_PROJECT)?,
            name: self.path,
            path: self.full_path,
            description: self.description,
            url: self.web_url.ok_or_else(|| Error::new(Kind::Malformed))?,
            visibility: self
                .visibility
                .as_deref()
                .map_or(Visibility::Private, Visibility::named),
            archived: self.archived.unwrap_or(false),
            fork: self.forked_from.is_some(),
            default_branch: self.repository.and_then(|repository| repository.root_ref),
            topics: self.topics.unwrap_or_default(),
            properties: None,
            template: false,
            language: None,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            pushed: at_any(self.last_activity_at.as_deref())?,
        })
    }
}

impl RestRepository {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: self.id,
            name: self.name,
            path: self.full_name,
            description: self.description,
            url: self.html_url,
            visibility: match self.visibility.as_deref() {
                Some(said) => Visibility::named(said),
                None => Visibility::flagged(self.private, self.internal),
            },
            archived: self.archived,
            fork: self.fork,
            default_branch: self.default_branch,
            topics: self.topics.unwrap_or_default(),
            properties: self.custom_properties.map(set),
            template: self.is_template.or(self.template).unwrap_or(false),
            language: self.language,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            pushed: at_any(self.pushed_at.as_deref())?,
        })
    }
}

impl RestProject {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: self.id,
            name: self.path,
            path: self.path_with_namespace,
            description: self.description,
            url: self.web_url,
            visibility: self
                .visibility
                .as_deref()
                .map_or(Visibility::Private, Visibility::named),
            archived: self.archived,
            fork: self.forked_from_project.is_some(),
            default_branch: self.default_branch,
            topics: self.topics.unwrap_or_default(),
            properties: None,
            template: false,
            language: None,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            pushed: at_any(self.last_activity_at.as_deref())?,
        })
    }
}

/// One page of an owner's repositories on GitHub or GitLab, and the cursor
/// the next begins after: nothing where the forge has no such owner, or
/// shows none to the token.
///
/// # Errors
///
/// Where the forge refuses the page, answers one that is too long or not a
/// page of repositories, or lists errors other than that the owner is not
/// there, which [`Kind::Declined`] says, or [`Kind::RateLimited`] where
/// they are the rate limit's; and [`Kind::Malformed`] where it says there
/// is a next page but names no cursor for it.
fn page(forge: Forge, response: &Response) -> Result<Option<Graphed<OwnedRepository>>, Error> {
    match forge {
        Forge::GitLab => connection::<LabNode>(forge, response)?
            .map(|connection| connection.graphed(|node| node.read().map(weighed)))
            .transpose(),
        Forge::GitHub | Forge::Forgejo => connection::<HubNode>(forge, response)?
            .map(|connection| connection.graphed(|node| node.read().map(weighed)))
            .transpose(),
    }
}

/// The connection of repositories `response` names, where it names one.
fn connection<N: DeserializeOwned>(
    forge: Forge,
    response: &Response,
) -> Result<Option<Connection<N>>, Error> {
    Ok(graphql::found::<Data<N>>(forge, response)?
        .and_then(|data| data.owner)
        .and_then(|owner| owner.repositories))
}

/// The repositories one page of `forge`'s REST API lists, and how many.
fn listed(forge: Forge, body: &[u8]) -> Result<(Vec<OwnedRepository>, usize), Error> {
    let read: Vec<OwnedRepository> = match forge {
        Forge::GitLab => json::<Vec<RestProject>>(body)?
            .into_iter()
            .map(RestProject::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<RestRepository>>(body)?
            .into_iter()
            .map(RestRepository::read)
            .collect::<Result<_, _>>()?,
    };
    let count = read.len();
    Ok((read, count))
}

/// A repository's custom properties, as its organization lists them on
/// GitHub: each property it has a value for, by name, with that value, a
/// list of one where GitHub writes a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryProperties {
    id: u64,
    name: String,
    path: String,
    properties: Vec<(String, Vec<String>)>,
}

impl RepositoryProperties {
    /// The repository's id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The repository's own name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The repository's full path, `owner/name`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Each property with its value, in the order GitHub lists them: one
    /// that may hold several values holds each, and one GitHub names with
    /// no value holds none.
    #[must_use]
    pub fn properties(&self) -> &[(String, Vec<String>)] {
        &self.properties
    }
}

/// A property's value, as GitHub writes one: a text, or a list of texts.
#[derive(Deserialize)]
#[serde(untagged)]
enum HubValue {
    One(String),
    Several(Vec<String>),
}

/// A property and its value, as GitHub writes them.
#[derive(Deserialize)]
struct HubProperty {
    property_name: String,
    value: Option<HubValue>,
}

/// A repository's properties, as GitHub writes them.
#[derive(Deserialize)]
struct HubProperties {
    #[serde(deserialize_with = "number")]
    repository_id: u64,
    repository_name: String,
    repository_full_name: String,
    properties: Vec<HubProperty>,
}

/// The repositories' properties one page of GitHub's lists, and how many.
fn properties(_: Forge, body: &[u8]) -> Result<(Vec<RepositoryProperties>, usize), Error> {
    let read: Vec<RepositoryProperties> = json::<Vec<HubProperties>>(body)?
        .into_iter()
        .map(|repository| RepositoryProperties {
            id: repository.repository_id,
            name: repository.repository_name,
            path: repository.repository_full_name,
            properties: repository
                .properties
                .into_iter()
                .map(|property| {
                    let values = match property.value {
                        None => Vec::new(),
                        Some(HubValue::One(value)) => vec![value],
                        Some(HubValue::Several(values)) => values,
                    };
                    (property.property_name, values)
                })
                .collect(),
        })
        .collect();
    let listed = read.len();
    Ok((read, listed))
}

impl Owner {
    /// The flow that lists the repositories it owns, whichever the token
    /// may see, page by page: GitHub's by name, each page asked in one
    /// query of its GraphQL API with each repository's default branch and
    /// topics, and the repositories a user may only push to left out;
    /// GitLab's a group's or a user's projects, in one query each page too,
    /// in the order GitLab lists them, a subgroup's left out unless it is
    /// asked [`with_subgroups`](List::with_subgroups); and Forgejo's
    /// through its REST API, which offers no GraphQL, page by numbered
    /// page, so a caller that kept each page's validators asks it again
    /// [`relisted`](List::relisted), which GraphQL's listings are not:
    /// [`repositories_by_rest`](Self::repositories_by_rest) is, on each
    /// forge.
    #[must_use]
    pub fn repositories(&self) -> List<OwnedRepository> {
        let api = self.api();
        match self.forge() {
            Forge::GitHub => List::graphed(
                api,
                GITHUB_QUERY,
                json!({
                    "login": self.login(),
                    "first": self.page_size(),
                    "after": null,
                    "order": RepositoryOrder::ByName.github(),
                }),
                page,
            ),
            Forge::GitLab => List::graphed(
                api,
                GITLAB_QUERY,
                json!({
                    "login": self.login(),
                    "first": self.page_size(),
                    "after": null,
                    "subgroups": false,
                    "sort": null,
                }),
                page,
            ),
            Forge::Forgejo => self.repositories_by_rest(),
        }
    }

    /// The flow that lists the repositories it owns through the forge's REST
    /// API, page by numbered page, each of which a caller asks again by the
    /// validators it was answered with, [`relisted`](List::relisted): GitHub
    /// answers `304` to a page that did not change and counts it against no
    /// rate limit, where each GraphQL query costs points.
    ///
    /// It lists what [`repositories`](Self::repositories) lists, GitHub's of
    /// a user those the user owns and not those shared with them, and
    /// GitLab's of a group its own projects and not those shared with it.
    /// GitHub's are by name, GitLab's and Forgejo's the oldest first, orders
    /// a push does not change, unless it is [`ordered`](List::ordered)
    /// otherwise.
    #[must_use]
    pub fn repositories_by_rest(&self) -> List<OwnedRepository> {
        let below = match (self.forge(), self.kind()) {
            (Forge::GitHub, OwnerKind::User) => "repos?type=owner&sort=full_name&direction=asc&",
            (Forge::GitHub, OwnerKind::Organization) => {
                "repos?type=all&sort=full_name&direction=asc&"
            }
            (Forge::GitLab, OwnerKind::User) => "projects?order_by=id&sort=asc&",
            (Forge::GitLab, OwnerKind::Organization) => {
                "projects?with_shared=false&order_by=id&sort=asc&"
            }
            (Forge::Forgejo, _) => "repos?",
        };
        let first = format!(
            "{}/{below}{}={}",
            self.url(),
            sized(self.forge()),
            self.page_size()
        );
        List::of(self.api(), first, listed)
    }

    /// The flow that lists the custom properties of each of its
    /// repositories, a GitHub organization's, each repository with the
    /// properties it has a value for.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have none, and
    /// for a GitHub user, whose repositories have none.
    pub fn custom_properties(&self) -> Result<List<RepositoryProperties>, Error> {
        if self.forge() != Forge::GitHub || self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let first = format!(
            "{}/properties/values?{}={}",
            self.url(),
            sized(Forge::GitHub),
            self.page_size()
        );
        Ok(List::of(self.api(), first, properties))
    }
}

impl List<OwnedRepository> {
    /// The same listing, a GitLab group's with the projects of each of its
    /// subgroups, however deep, as GitLab's `includeSubgroups` asks. On
    /// GitHub and Forgejo the listing is the same listing: an owner there
    /// holds no other owner, so there is nothing below it to list.
    #[must_use]
    pub fn with_subgroups(self) -> Self {
        if self.forge() == Forge::GitLab && !self.of_graph() {
            return self.asking_anew("include_subgroups", "true");
        }
        self.varied("subgroups", Value::Bool(true))
    }

    /// The same listing, in the order `order` says: GitHub's by name
    /// unless asked otherwise, GitLab's in its own order, and Forgejo's
    /// the oldest first, which is the one order it lists them in. By name,
    /// GitLab's REST API lists by the last of each path.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the forge lists in no such order:
    /// GitLab's GraphQL API by creation, and Forgejo by name or by push.
    pub fn ordered(self, order: RepositoryOrder) -> Result<Self, Error> {
        if !self.of_graph()
            && let Some([sort, direction]) = order.by_rest(self.forge())
        {
            let held = self.asking_anew(sort.0, sort.1);
            return Ok(held.asking_anew(direction.0, direction.1));
        }
        Ok(match (self.forge(), order) {
            (Forge::GitHub, _) => self.varied("order", order.github()),
            (Forge::GitLab, RepositoryOrder::ByName) => self.varied("sort", json!("FULL_PATH_ASC")),
            (Forge::GitLab, RepositoryOrder::Pushed) => self.varied("sort", json!("ACTIVITY_DESC")),
            (Forge::Forgejo, RepositoryOrder::ByCreation) => self,
            _ => return Err(Error::new(Kind::Unsupported)),
        })
    }
}

#[cfg(test)]
mod tests;
