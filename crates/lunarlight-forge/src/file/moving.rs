//! The move of a GitHub branch from the commit it is expected at to one made
//! on it, and what is known of it where GitHub does not say it was made.
//!
//! GitHub's GraphQL API compares the branch itself: `updateRefs` moves a
//! reference from its `beforeOid` alone
//! (<https://docs.github.com/en/graphql/reference/mutations#updaterefs>). The
//! REST API's move of a reference has no such member: it takes any commit the
//! new one follows on from, so it would move a branch set back to an older
//! commit as well.
//!
//! An answer that does not say the branch moved is no proof that it did not:
//! a gateway answers `502` to a request the server behind it finished. So the
//! branch is read after it, and where it is says what became of the move.

use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde_json::json;

use super::Committed;
use crate::api::Forge;
use crate::branch::HEADS;
use crate::error::{Error, Kind};
use crate::graphql::{data, found, request};
use crate::repository::Repository;

/// The query of the repository's node id, which its reference is moved by,
/// and of the commit its branch is at.
pub(super) const READ: &str = "query($owner: String!, $name: String!, $ref: String!) { \
     repository(owner: $owner, name: $name) { id ref(qualifiedName: $ref) { target { oid } } } }";

/// The mutation that moves a reference from the commit it is expected at.
/// It answers nothing of the reference, so its one field is asked.
pub(super) const MOVE: &str = "mutation($input: UpdateRefsInput!) { \
     updateRefs(input: $input) { clientMutationId } }";

/// What [`READ`] answers.
#[derive(Deserialize)]
struct Asked {
    repository: Option<Standing>,
}

/// A repository, as [`READ`] answers it.
#[derive(Deserialize)]
struct Standing {
    id: String,
    #[serde(rename = "ref")]
    reference: Option<Reference>,
}

/// A branch, as [`READ`] answers it.
#[derive(Deserialize)]
struct Reference {
    target: Target,
}

/// The commit a branch is at.
#[derive(Deserialize)]
struct Target {
    oid: String,
}

/// What [`MOVE`] answers: an object where the reference is moved.
#[derive(Deserialize)]
struct Moved {
    #[serde(rename = "updateRefs")]
    moved: Option<Payload>,
}

/// The payload of `updateRefs`, which says nothing of the reference.
#[derive(Deserialize)]
struct Payload {}

/// The read of `repository`'s node id and of where `branch` is.
pub(super) fn reading(repository: &Repository, branch: &str) -> Request {
    let (owner, name) = repository.path().split_once('/').unwrap_or_default();
    let variables = json!({ "owner": owner, "name": name, "ref": format!("{HEADS}{branch}") });
    request(repository.api(), READ, &variables).repeatable()
}

/// The repository `response` answers [`reading`] with.
///
/// # Errors
///
/// [`Kind::Missing`] where GitHub shows the token no such repository, and as
/// a query of the GraphQL API is refused.
fn standing(response: &Response) -> Result<Standing, Error> {
    found::<Asked>(Forge::GitHub, response)?
        .and_then(|asked| asked.repository)
        .ok_or_else(|| Error::new(Kind::Missing))
}

/// The node id of the repository `response` answers [`reading`] with.
///
/// # Errors
///
/// As [`standing`] says.
pub(super) fn identified(response: &Response) -> Result<String, Error> {
    standing(response).map(|repository| repository.id)
}

/// The node id of the repository `response` answers [`reading`] with, and
/// the commit its branch is at, or nothing where it has no such branch.
///
/// # Errors
///
/// As [`standing`] says.
pub(super) fn standing_at(response: &Response) -> Result<(String, Option<String>), Error> {
    standing(response).map(|repository| {
        let at = repository.reference.map(|reference| reference.target.oid);
        (repository.id, at)
    })
}

/// The move of `branch` of the repository of the node id `id` from `head`
/// alone to `commit`, which follows on from it.
pub(super) fn onto(
    repository: &Repository,
    id: &str,
    branch: &str,
    head: &str,
    commit: &str,
) -> Request {
    moved(repository, id, branch, (head, commit), false)
}

/// The move of `branch` of the repository of the node id `id` from the
/// first commit of `from_to` alone to the second, which follows on from it
/// unless `force` says it may be any commit: `beforeOid` keeps the move to
/// a branch still at the first either way.
pub(super) fn moved(
    repository: &Repository,
    id: &str,
    branch: &str,
    (head, commit): (&str, &str),
    force: bool,
) -> Request {
    let input = json!({
        "repositoryId": id,
        "refUpdates": [{
            "name": format!("{HEADS}{branch}"),
            "beforeOid": head,
            "afterOid": commit,
            "force": force,
        }],
    });
    request(repository.api(), MOVE, &json!({ "input": input }))
}

/// Why `response` does not say that [`onto`] moved the branch, or nothing
/// where it does.
pub(super) fn unsaid(response: &Response) -> Option<Error> {
    match data::<Moved>(Forge::GitHub, response) {
        Ok(Some(Moved { moved: Some(_) })) => None,
        Ok(_) => Some(Error::new(Kind::Malformed)),
        Err(error) => Some(error),
    }
}

/// What became of the move from `head` to `commit` that GitHub answered with
/// `unsaid`, as `response` to [`reading`] says where the branch is.
///
/// # Errors
///
/// [`Kind::Conflict`] where the branch is at another commit than these two,
/// [`Kind::Missing`] where it is not there, and `unsaid` where it is still at
/// `head`, or was not read either.
pub(super) fn settled(
    head: &str,
    commit: String,
    unsaid: Error,
    response: &Response,
) -> Result<Committed, Error> {
    let Ok(repository) = standing(response) else {
        return Err(unsaid);
    };
    match repository.reference {
        None => Err(Error::new(Kind::Missing)),
        Some(at) if at.target.oid == commit => Ok(Committed { commit }),
        Some(at) if at.target.oid == head => Err(unsaid),
        Some(_) => Err(Error::new(Kind::Conflict)),
    }
}
