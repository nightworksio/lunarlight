//! The releases and tags of several repositories, asked of a forge's
//! GraphQL API in one query.
//!
//! A poll of many repositories that asks each for its newest releases
//! sends one request where REST sends one or more for each. GitHub names
//! each repository by its path, under an alias, `m0` for the first,
//! `m1` for the next, and answers `null` at the alias of one it has no
//! such one of, or shows none of to the token, and lists an error at the
//! alias of one it refuses, which leaves the others read; GitLab names each
//! project by its id in one `projects(ids:)` connection, and leaves out one
//! it shows none of. Forgejo has no GraphQL API.
//!
//! A batch asked in [`Fields::Light`] reads enough of a release or a tag
//! to tell it from those a poll read before, and in [`Fields::Full`] all a
//! release and a tag say, so a caller may ask a light batch of every
//! repository and a full one of those that hold one it has not read.

use std::collections::BTreeMap;

use lunarlight_http::{Flow, Request, Response, Step};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::answer::{at_any, checked, json};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::graphql::{GITLAB_PROJECT, data, global_number, request};
use crate::query::{MOST_GRAPHQL_FIRST, MOST_GRAPHQL_NODES, Unresolved, aliased, once};
use crate::release::Release;
use crate::repository::MOST_NUMBER;
use crate::tag::{Tag, TagTarget, worded};

/// A repository a batch asks of: by its path, as GitHub's batch names
/// one, or by its project id, as GitLab's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member<'a> {
    /// A repository's path, `owner/name`.
    Path(&'a str),
    /// A GitLab project's id.
    Project(u64),
}

/// What a batch asks of each release and tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fields {
    /// A release's tag, its URL and whether it is a draft or upcoming; a
    /// tag's name, what it points at and its object: enough to tell one from
    /// those a poll read before.
    Light,
    /// All a release and a tag say: a release's name, notes and times
    /// besides, and an annotated tag's message, its tagger's date and its
    /// commit's.
    Full,
}

/// The repositories a batch asks of, as its forge names them.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// On GitHub, each by its owner and name.
    Named(Vec<(String, String)>),
    /// On GitLab, each by its project id.
    Projects(Vec<u64>),
}

impl Asked {
    /// How many repositories it names.
    fn count(&self) -> usize {
        match self {
            Self::Named(named) => named.len(),
            Self::Projects(ids) => ids.len(),
        }
    }
}

/// The flow that asks several repositories for their newest releases and,
/// on GitHub, tags, in one query: what it finds is each member's, in the
/// order of the members, or `None` where the forge names no such one, or
/// shows none to the token.
#[derive(Debug, Clone)]
pub struct Batch {
    api: Api,
    members: Asked,
    releases: u64,
    tags: u64,
    fields: Fields,
}

/// The fields of a release GitHub's light batch asks.
const HUB_RELEASE_LIGHT: &str = "tagName url isDraft";
/// The fields of a release GitHub's full batch asks.
const HUB_RELEASE_FULL: &str =
    "tagName name description url isDraft isPrerelease createdAt publishedAt";
/// The fields of a tag GitHub's light batch asks: what it points at, and
/// through an annotated tag's object, the commit.
const HUB_TAG_LIGHT: &str =
    "name target { __typename oid ... on Tag { target { __typename oid } } }";
/// The fields of a tag GitHub's full batch asks: besides the light, an
/// annotated tag's message and its tagger's date, and when its commit was
/// committed.
const HUB_TAG_FULL: &str = "name target { __typename oid ... on Commit { committedDate } ... on Tag { message tagger { date } target { __typename oid ... on Commit { committedDate } } } }";
/// The fields of a release GitLab's light batch asks.
const LAB_RELEASE_LIGHT: &str = "tagName upcomingRelease links { selfUrl }";
/// The fields of a release GitLab's full batch asks.
const LAB_RELEASE_FULL: &str =
    "tagName name description createdAt releasedAt upcomingRelease links { selfUrl }";

/// What GitHub names an annotated tag's object by.
const TAG: &str = "Tag";

impl Api {
    /// The batch that asks `members` for their newest releases and tags,
    /// which asks neither until [`Batch::releases`] and [`Batch::tags`] say
    /// how many, each in [`Fields::Light`] until [`Batch::fields`] says
    /// otherwise.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which has no GraphQL API, and
    /// where a member is not named as the forge's batch names one: by its
    /// path on GitHub and by its project id on GitLab;
    /// [`Kind::BadRepository`] where a path is not a repository's;
    /// [`Kind::BadName`] where a project id is none or larger than
    /// [`MOST_NUMBER`]; [`Kind::Empty`] where there are no members; and
    /// [`Kind::TooMany`] where there are more than GitLab lists of one
    /// connection, [`MOST_GRAPHQL_FIRST`], or more than GitHub answers
    /// nodes in one query, [`MOST_GRAPHQL_NODES`].
    pub fn batch(&self, members: &[Member<'_>]) -> Result<Batch, Error> {
        let (asked, most) = match self.forge() {
            Forge::GitHub => (Asked::Named(self.named(members)?), MOST_GRAPHQL_NODES),
            Forge::GitLab => (Asked::Projects(projects(members)?), MOST_GRAPHQL_FIRST),
            Forge::Forgejo => return Err(Error::new(Kind::Unsupported)),
        };
        if asked.count() == 0 {
            return Err(Error::new(Kind::Empty));
        }
        if u64::try_from(asked.count()).map_or(true, |count| count > most) {
            return Err(Error::new(Kind::TooMany));
        }
        Ok(Batch {
            api: self.clone(),
            members: asked,
            releases: 0,
            tags: 0,
            fields: Fields::Light,
        })
    }
}

impl Api {
    /// Each of `members`' owner and name, as GitHub's batch names one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where one is a project id, and
    /// [`Kind::BadRepository`] where a path is not a repository's.
    fn named(&self, members: &[Member<'_>]) -> Result<Vec<(String, String)>, Error> {
        members
            .iter()
            .map(|member| match *member {
                Member::Path(path) => {
                    self.repository(path)?;
                    let (owner, name) = path.split_once('/').unwrap_or_default();
                    Ok((owner.to_owned(), name.to_owned()))
                }
                Member::Project(_) => Err(Error::new(Kind::Unsupported)),
            })
            .collect()
    }
}

/// Each of `members`' project id, as GitLab's batch names one.
///
/// # Errors
///
/// [`Kind::Unsupported`] where one is a path, and [`Kind::BadName`] where an
/// id is none or larger than [`MOST_NUMBER`].
fn projects(members: &[Member<'_>]) -> Result<Vec<u64>, Error> {
    members
        .iter()
        .map(|member| match *member {
            Member::Project(id) if id == 0 || id > MOST_NUMBER => Err(Error::new(Kind::BadName)),
            Member::Project(id) => Ok(id),
            Member::Path(_) => Err(Error::new(Kind::Unsupported)),
        })
        .collect()
}

impl Batch {
    /// The batch asking each member for its newest `count` releases, none
    /// where it is none: GitHub's by when each was made, GitLab's by when
    /// each was released.
    ///
    /// # Errors
    ///
    /// [`Kind::TooMany`] where `count` is more than one connection lists,
    /// [`MOST_GRAPHQL_FIRST`], or the batch would ask GitHub for more nodes
    /// than it answers in one query, [`MOST_GRAPHQL_NODES`].
    pub fn releases(self, count: usize) -> Result<Self, Error> {
        let releases = within(count)?;
        Self { releases, ..self }.weighed()
    }

    /// The batch asking each member for its newest `count` tags, by when
    /// the commit each points at was committed, none where it is none. A
    /// tag of a tag is not followed past the second: it is found with that
    /// one as its [`target`](Tag::target), which
    /// [`complete_tag`](crate::Repository::complete_tag) follows on.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab, whose GraphQL API lists no tags;
    /// [`Kind::TooMany`] as [`Batch::releases`] says.
    pub fn tags(self, count: usize) -> Result<Self, Error> {
        if !matches!(self.members, Asked::Named(_)) {
            return Err(Error::new(Kind::Unsupported));
        }
        let tags = within(count)?;
        Self { tags, ..self }.weighed()
    }

    /// The batch asking each release and tag `fields`.
    #[must_use]
    pub fn fields(self, fields: Fields) -> Self {
        Self { fields, ..self }
    }

    /// The batch, where GitHub answers the nodes it may answer in one
    /// query: each member, and its releases and tags.
    fn weighed(self) -> Result<Self, Error> {
        let each = self.releases.saturating_add(self.tags).saturating_add(1);
        let members = u64::try_from(self.members.count()).unwrap_or(u64::MAX);
        if members.saturating_mul(each) > MOST_GRAPHQL_NODES {
            return Err(Error::new(Kind::TooMany));
        }
        Ok(self)
    }

    /// The query GitHub is asked, and its variables: each member under
    /// its alias, its owner and name the variables `o{i}` and `n{i}`.
    fn hub_query(&self, named: &[(String, String)]) -> (String, Value) {
        let (release, tag) = match self.fields {
            Fields::Light => (HUB_RELEASE_LIGHT, HUB_TAG_LIGHT),
            Fields::Full => (HUB_RELEASE_FULL, HUB_TAG_FULL),
        };
        let releases = if self.releases == 0 {
            String::new()
        } else {
            format!(
                " releases(first: {}, orderBy: {{field: CREATED_AT, direction: DESC}}) {{ nodes {{ {release} }} }}",
                self.releases
            )
        };
        let tags = if self.tags == 0 {
            String::new()
        } else {
            format!(
                " refs(refPrefix: \"refs/tags/\", first: {}, orderBy: {{field: TAG_COMMIT_DATE, direction: DESC}}) {{ nodes {{ {tag} }} }}",
                self.tags
            )
        };
        let mut declared = Vec::new();
        let mut fields = Vec::new();
        let mut variables = Map::new();
        for (index, (owner, name)) in named.iter().enumerate() {
            declared.push(format!("$o{index}: String!, $n{index}: String!"));
            fields.push(format!(
                " m{index}: repository(owner: $o{index}, name: $n{index}) {{ databaseId url{releases}{tags} }}"
            ));
            variables.insert(format!("o{index}"), Value::from(owner.as_str()));
            variables.insert(format!("n{index}"), Value::from(name.as_str()));
        }
        let query = format!("query({}) {{{} }}", declared.join(", "), fields.concat());
        (query, Value::Object(variables))
    }

    /// The query GitLab is asked, and its variables: the members' global
    /// ids.
    fn lab_query(&self, ids: &[u64]) -> (String, Value) {
        let release = match self.fields {
            Fields::Light => LAB_RELEASE_LIGHT,
            Fields::Full => LAB_RELEASE_FULL,
        };
        let releases = if self.releases == 0 {
            String::new()
        } else {
            format!(
                " releases(first: {}, sort: RELEASED_AT_DESC) {{ nodes {{ {release} }} }}",
                self.releases
            )
        };
        let ids: Vec<Value> = ids
            .iter()
            .map(|id| Value::from(format!("{GITLAB_PROJECT}{id}")))
            .collect();
        let query = format!(
            "query($ids: [ID!]) {{ projects(ids: $ids, first: {}) {{ nodes {{ id webUrl{releases} }} }} }}",
            ids.len()
        );
        let mut variables = Map::new();
        variables.insert("ids".to_owned(), Value::Array(ids));
        (query, Value::Object(variables))
    }

    /// What GitHub answered in `response`: each member at its alias, or
    /// the error it lists of it.
    fn hub_found(count: usize, response: &Response) -> Result<Vec<Found>, Error> {
        aliased(Forge::GitHub, response, count)?
            .into_iter()
            .map(|answered| match answered {
                Err(error) => Ok(Err(error)),
                Ok(value) => {
                    // Read from its text, as the member that does not read
                    // is told of a text.
                    let repository: Option<HubRepository> = json(value.to_string().as_bytes())?;
                    repository.map(|found| found.read()).transpose().map(Ok)
                }
            })
            .collect()
    }

    /// What GitLab answered in `response`: each member by its id, where it
    /// names it.
    fn lab_found(ids: &[u64], response: &Response) -> Result<Vec<Found>, Error> {
        let Some(answered) = data::<LabData>(Forge::GitLab, response)? else {
            return Err(Error::new(Kind::Malformed));
        };
        let mut projects = BTreeMap::new();
        for project in answered.projects.nodes {
            let id = global_number(&project.id, GITLAB_PROJECT)?;
            projects.insert(id, project.read(id)?);
        }
        Ok(ids.iter().map(|id| Ok(projects.get(id).cloned())).collect())
    }
}

/// `count`, as a connection is asked for it.
///
/// # Errors
///
/// [`Kind::TooMany`] where it is more than [`MOST_GRAPHQL_FIRST`].
fn within(count: usize) -> Result<u64, Error> {
    u64::try_from(count)
        .ok()
        .filter(|count| *count <= MOST_GRAPHQL_FIRST)
        .ok_or_else(|| Error::new(Kind::TooMany))
}

impl Flow for Batch {
    type Output = Vec<Found>;
    type Error = Error;

    /// The query, which changes nothing, so its request may be sent again
    /// where it failed in a way that may pass.
    fn start(&mut self) -> Request {
        let (query, variables) = match &self.members {
            Asked::Named(named) => self.hub_query(named),
            Asked::Projects(ids) => self.lab_query(ids),
        };
        request(&self.api, &query, &variables).repeatable()
    }

    /// # Errors
    ///
    /// As a GraphQL answer is refused, where it lists an error of none of
    /// the members or the rate limit's; [`Kind::Malformed`] where it is no
    /// answer of the query, names an object's key more than once, leaves
    /// out a member's alias, or a time, a project's id or a repository's
    /// is not one.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        once(checked(self.api.forge(), &response)?)?;
        let found = match &self.members {
            Asked::Named(named) => Self::hub_found(named.len(), &response)?,
            Asked::Projects(ids) => Self::lab_found(ids, &response)?,
        };
        Ok(Step::Done(found))
    }
}

/// What a [`Batch`] found of one member: the repository, nothing where the
/// forge has none such or shows none to the token, or, on GitHub, the error
/// it listed of that member alone, such as a `FORBIDDEN` of an organization
/// that lets the token in nowhere, beside which the others are read. A
/// member that was refused is not one that is gone, so a caller that drops
/// what is gone keeps it.
pub type Found = Result<Option<Watched>, Unresolved>;

/// A repository a batch read: its id, its page, and its newest releases
/// and tags, as many as the batch asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    id: u64,
    url: Option<String>,
    releases: Vec<Release>,
    tags: Vec<Tag>,
}

impl Watched {
    /// Its id: GitHub's database id, or GitLab's project id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The URL of its page, where the forge names it.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Its newest releases, as many as the batch asked, newest first.
    #[must_use]
    pub fn releases(&self) -> &[Release] {
        &self.releases
    }

    /// Its newest tags, as many as the batch asked, by when the commit
    /// each points at was committed, newest first.
    #[must_use]
    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }
}

/// The nodes of a connection.
#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

/// A repository, as GitHub's batch answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HubRepository {
    database_id: u64,
    url: Option<String>,
    releases: Option<Nodes<HubRelease>>,
    refs: Option<Nodes<HubRef>>,
}

impl HubRepository {
    fn read(&self) -> Result<Watched, Error> {
        if self.database_id > MOST_NUMBER {
            return Err(Error::new(Kind::Malformed));
        }
        let releases = self.releases.as_ref().map_or(&[][..], |nodes| &nodes.nodes);
        let tags = self.refs.as_ref().map_or(&[][..], |nodes| &nodes.nodes);
        Ok(Watched {
            id: self.database_id,
            url: self.url.clone(),
            releases: releases
                .iter()
                .map(HubRelease::read)
                .collect::<Result<_, _>>()?,
            tags: tags
                .iter()
                .map(HubRef::read)
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .flatten()
                .collect(),
        })
    }
}

/// A release, as GitHub's batch answers it: what a light batch does not
/// ask is not there.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HubRelease {
    tag_name: String,
    url: String,
    is_draft: bool,
    name: Option<String>,
    description: Option<String>,
    is_prerelease: Option<bool>,
    created_at: Option<String>,
    published_at: Option<String>,
}

impl HubRelease {
    fn read(&self) -> Result<Release, Error> {
        Ok(Release {
            tag: self.tag_name.clone(),
            name: self.name.clone(),
            body: self.description.clone(),
            draft: self.is_draft,
            prerelease: self.is_prerelease,
            upcoming: None,
            url: self.url.clone(),
            created: at_any(self.created_at.as_deref())?,
            published: at_any(self.published_at.as_deref())?,
        })
    }
}

/// A tag, as GitHub's batch answers it.
#[derive(Deserialize)]
pub(crate) struct HubRef {
    pub(crate) name: String,
    target: Option<Object>,
}

/// What a tag points at, as GitHub names it: a commit, an annotated tag's
/// object, or another of Git's objects; and what an annotated tag's object
/// points at.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Object {
    #[serde(rename = "__typename")]
    typename: String,
    oid: String,
    committed_date: Option<String>,
    message: Option<String>,
    tagger: Option<Tagger>,
    target: Option<Box<Self>>,
}

/// Who made an annotated tag, and when.
#[derive(Deserialize)]
struct Tagger {
    date: Option<String>,
}

impl HubRef {
    /// The tag, or none where GitHub names nothing it points at.
    pub(crate) fn read(&self) -> Result<Option<Tag>, Error> {
        let Some(target) = &self.target else {
            return Ok(None);
        };
        let (pointed, object) = if target.typename == TAG {
            let Some(pointed) = target.target.as_deref() else {
                return Ok(None);
            };
            (pointed, Some(target))
        } else {
            (target, None)
        };
        let kind = pointed.typename.to_ascii_lowercase();
        let Some(target) = TagTarget::of(&kind, pointed.oid.clone()) else {
            return Ok(None);
        };
        let tagged = object.and_then(|object| object.tagger.as_ref());
        Ok(Some(Tag {
            name: self.name.clone(),
            target,
            message: worded(object.and_then(|object| object.message.clone())),
            created: at_any(tagged.and_then(|tagger| tagger.date.as_deref()))?,
            committed: at_any(pointed.committed_date.as_deref())?,
            object: object.map(|object| object.oid.clone()),
            unconfirmed: false,
        }))
    }
}

/// GitLab's batch answer: the projects it names.
#[derive(Deserialize)]
struct LabData {
    projects: Nodes<LabProject>,
}

/// A project, as GitLab's batch answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabProject {
    id: String,
    web_url: Option<String>,
    releases: Option<Nodes<LabRelease>>,
}

impl LabProject {
    fn read(self, id: u64) -> Result<Watched, Error> {
        let releases = self.releases.map_or_else(Vec::new, |nodes| nodes.nodes);
        Ok(Watched {
            id,
            url: self.web_url,
            releases: releases
                .into_iter()
                .map(LabRelease::read)
                .collect::<Result<_, _>>()?,
            tags: Vec::new(),
        })
    }
}

/// A release, as GitLab's batch answers it: what a light batch does not
/// ask is not there.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabRelease {
    tag_name: String,
    name: Option<String>,
    description: Option<String>,
    created_at: Option<String>,
    released_at: Option<String>,
    upcoming_release: Option<bool>,
    links: LabLinks,
}

/// The links GitLab's GraphQL API gives a release.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LabLinks {
    self_url: String,
}

impl LabRelease {
    fn read(self) -> Result<Release, Error> {
        Ok(Release {
            tag: self.tag_name,
            name: self.name,
            body: self.description,
            draft: false,
            prerelease: None,
            upcoming: self.upcoming_release,
            url: self.links.self_url,
            created: at_any(self.created_at.as_deref())?,
            published: at_any(self.released_at.as_deref())?,
        })
    }
}

#[cfg(test)]
mod tests;
