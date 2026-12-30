//! Whether a repository holds no commit, which a branch of its own history
//! is begun by.

use lunarlight_http::{Response, status};
use serde::Deserialize;

use crate::answer::{checked, json};
use crate::api::Forge;
use crate::error::{Error, Kind};

/// A repository, as Forgejo describes one: whether it holds no commit.
#[derive(Deserialize)]
struct HubRepository {
    empty: bool,
}

/// A project, as GitLab describes one: whether its repository holds no
/// commit.
#[derive(Deserialize)]
struct LabProject {
    empty_repo: bool,
}

/// Whether `response` says GitLab's or Forgejo's repository holds no
/// commit, as `forge` describes one.
///
/// # Errors
///
/// [`Kind::Missing`] where the repository is not there, and as the forge
/// refuses, or answers what is not a repository.
pub(super) fn empty(forge: Forge, response: &Response) -> Result<bool, Error> {
    if response.status == status::NOT_FOUND {
        return Err(Error::new(Kind::Missing));
    }
    let body = checked(forge, response)?;
    Ok(match forge {
        Forge::GitLab => json::<LabProject>(body)?.empty_repo,
        Forge::GitHub | Forge::Forgejo => json::<HubRepository>(body)?.empty,
    })
}
