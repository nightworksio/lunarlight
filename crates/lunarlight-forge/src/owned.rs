//! The repositories an owner holds: an organization's, a GitLab group's or
//! a user's, each page of them asked in one query of GitHub's and GitLab's
//! GraphQL APIs, and listed by Forgejo's REST API, which has no GraphQL.

use jiff::Timestamp;
use lunarlight_http::{Response, Stamped};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::{Value, json};

use crate::answer::{at_any, filled, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::{self, Connection, global_number};
use crate::list::{Graphed, List, Weighed};
use crate::owner::Owner;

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
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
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
}

/// The query of one page of a GitHub organization's or user's
/// repositories, those it owns alone, by name, each with its topics: the
/// 20 GitHub lets a repository have, all of them.
pub(crate) const GITHUB_QUERY: &str = "query($login: String!, $first: Int!, $after: String) { \
owner: repositoryOwner(login: $login) { repositories(first: $first, after: $after, \
ownerAffiliations: [OWNER], orderBy: { field: NAME, direction: ASC }) { nodes { databaseId name \
nameWithOwner description url visibility isArchived isFork defaultBranchRef { name } \
repositoryTopics(first: 20) { nodes { topic { name } } } createdAt updatedAt } \
pageInfo { hasNextPage endCursor } } } }";

/// The query of one page of a GitLab group's or user's projects, in the
/// order GitLab lists them, those of its subgroups too where `$subgroups`
/// says.
pub(crate) const GITLAB_QUERY: &str = "query($login: ID!, $first: Int!, $after: String, \
$subgroups: Boolean!) { owner: namespace(fullPath: $login) { repositories: projects(first: \
$first, after: $after, includeSubgroups: $subgroups) { nodes { id path fullPath description \
webUrl visibility archived forkedFrom { id } repository { rootRef } topics createdAt updatedAt \
} pageInfo { hasNextPage endCursor } } } }";

/// What a GitLab project's global id is written after.
const GLOBAL_ID: &str = "gid://gitlab/Project/";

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
    default_branch_ref: Option<Named>,
    repository_topics: HubTopics,
    created_at: Option<String>,
    updated_at: Option<String>,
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
}

/// A repository, as Forgejo's REST API lists an owner's.
#[derive(Deserialize)]
struct JoRepository {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    full_name: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    html_url: String,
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
    created_at: Option<String>,
    updated_at: Option<String>,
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
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

impl LabNode {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: global_number(&self.id, GLOBAL_ID)?,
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
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

impl JoRepository {
    fn read(self) -> Result<OwnedRepository, Error> {
        Ok(OwnedRepository {
            id: self.id,
            name: self.name,
            path: self.full_name,
            description: self.description,
            url: self.html_url,
            visibility: Visibility::flagged(self.private, self.internal),
            archived: self.archived,
            fork: self.fork,
            default_branch: self.default_branch,
            topics: self.topics.unwrap_or_default(),
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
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

/// The repositories one page of Forgejo's lists, and how many.
fn listed(_forge: Forge, body: &[u8]) -> Result<(Vec<OwnedRepository>, usize), Error> {
    let read = json::<Vec<JoRepository>>(body)?
        .into_iter()
        .map(JoRepository::read)
        .collect::<Result<Vec<_>, _>>()?;
    let count = read.len();
    Ok((read, count))
}

impl Owner {
    /// The flow that lists the repositories it owns, whichever the token
    /// may see, page by page: GitHub's by name, each page asked in one
    /// query of its GraphQL API with each repository's default branch and
    /// topics, and the repositories a user may only push to left out;
    /// GitLab's a group's or a user's projects, in one query each page too,
    /// in the order GitLab lists them, a subgroup's left out unless it is
    /// asked [`with_subgroups`](List::with_subgroups); and Forgejo's
    /// through its REST API, which offers no GraphQL.
    #[must_use]
    pub fn repositories(&self) -> List<OwnedRepository> {
        let api = self.api();
        match self.forge() {
            Forge::GitHub => List::graphed(
                api,
                GITHUB_QUERY,
                json!({ "login": self.login(), "first": self.page_size(), "after": null }),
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
                }),
                page,
            ),
            Forge::Forgejo => List::of(
                api,
                format!("{}/repos?limit={}", self.url(), self.page_size()),
                listed,
            ),
        }
    }
}

impl List<OwnedRepository> {
    /// The same listing, a GitLab group's with the projects of each of its
    /// subgroups, however deep, as GitLab's `includeSubgroups` asks. On
    /// GitHub and Forgejo the listing is the same listing: an owner there
    /// holds no other owner, so there is nothing below it to list.
    #[must_use]
    pub fn with_subgroups(self) -> Self {
        self.varied("subgroups", Value::Bool(true))
    }
}

#[cfg(test)]
mod tests;
