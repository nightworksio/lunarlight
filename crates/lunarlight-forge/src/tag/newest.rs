//! A repository's tags, the newest first on every forge: GitHub's through its
//! GraphQL API, which alone lists them otherwise than by name.

use lunarlight_http::{Response, Stamped};
use serde::Deserialize;
use serde_json::json;

use super::Tag;
use crate::api::Forge;
use crate::batch::HubRef;
use crate::error::Error;
use crate::graphql::{self, Connection};
use crate::list::{Graphed, List};
use crate::repository::Repository;

/// The query of one page of a repository's tags, by when the commit each
/// points at was committed, the newest first, with what a full batch asks of
/// one.
const QUERY: &str = "query($owner: String!, $name: String!, $first: Int!, $after: String) { \
repository(owner: $owner, name: $name) { refs(refPrefix: \"refs/tags/\", first: $first, \
after: $after, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) { nodes { name \
target { __typename oid ... on Commit { committedDate } ... on Tag { message tagger { date } \
target { __typename oid ... on Commit { committedDate } } } } } \
pageInfo { hasNextPage endCursor } } } }";

/// What the query answers.
#[derive(Deserialize)]
struct Data {
    repository: Option<Holder>,
}

/// The repository, with its tags.
#[derive(Deserialize)]
struct Holder {
    refs: Option<Connection<HubRef>>,
}

/// The tags one page `response` answers lists, each weighed by its name, one
/// GitHub names nothing it points at of weighed and left out.
fn page(forge: Forge, response: &Response) -> Result<Option<Graphed<Tag>>, Error> {
    graphql::found::<Data>(forge, response)?
        .and_then(|data| data.repository)
        .and_then(|repository| repository.refs)
        .map(|refs| {
            refs.graphed(|tag| {
                let read = tag.read()?;
                Ok((Stamped::new(tag.name, None), read))
            })
        })
        .transpose()
}

impl Repository {
    /// The flow that lists the tags the newest first, so that a caller that
    /// looks for the latest reads a page, and a poll of it
    /// [`read_back`](List::read_back) stops at a page that holds a name the
    /// poll before read, on every forge alike.
    ///
    /// GitHub's are by when the commit each points at was committed, through
    /// its GraphQL API, which a token with no access to it is refused by. A
    /// name says nothing of when it was pushed: a tag pushed today of a
    /// commit older than a page of others is listed past that page, where a
    /// poll does not find it, and nothing says so. A poll of
    /// [`tags`](Self::tags) finds every one, as it reads GitHub's whole.
    ///
    /// GitLab's are those last changed first and Forgejo's the newest first,
    /// as [`tags`](Self::tags) lists them.
    #[must_use]
    pub fn tags_newest_first(&self) -> List<Tag> {
        match self.forge() {
            Forge::GitHub => {
                let api = self.api();
                let (owner, name) = self.path().split_once('/').unwrap_or_default();
                let first = api.read_within().page_on(Forge::GitHub);
                let variables =
                    json!({ "owner": owner, "name": name, "first": first, "after": null });
                List::graphed(api, QUERY, variables, page).said_newest_first()
            }
            Forge::GitLab | Forge::Forgejo => self.tags(),
        }
    }
}
