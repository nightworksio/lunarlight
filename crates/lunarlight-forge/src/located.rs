//! An item listed across an owner's repositories, with the repository it
//! is in beside it: the pull requests open across an owner.

use serde::Deserialize;

use crate::answer::{Counted, json};
use crate::api::Forge;
use crate::error::Error;
use crate::list::{End, List, Page};
use crate::owner::{Owner, OwnerKind};
use crate::pull::{HubPull, LabPull, PullRequest};
use crate::repository::queried;

/// An item listed across an owner's repositories, with the repository it
/// is in, as the listing names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located<T> {
    repository: Option<String>,
    repository_id: Option<u64>,
    item: T,
}

impl<T> Located<T> {
    /// The full path of the repository it is in, such as `acme/app`, where
    /// the listing names it.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.repository.as_deref()
    }

    /// The forge's number of the repository it is in, where the listing
    /// names it: GitLab's and Forgejo's, not GitHub's search's.
    #[must_use]
    pub const fn repository_id(&self) -> Option<u64> {
        self.repository_id
    }

    /// The item.
    #[must_use]
    pub const fn item(&self) -> &T {
        &self.item
    }

    /// The item alone.
    #[must_use]
    pub fn into_item(self) -> T {
        self.item
    }
}

/// A pull request open across an owner's repositories, as a page reads it.
type Open = Located<PullRequest>;

/// What GitHub's search answers.
#[derive(Deserialize)]
struct Searched {
    #[serde(default)]
    items: Vec<Found>,
}

/// A pull request, as GitHub's search and Forgejo's issue search list one:
/// an issue that is a pull request, with the repository it is in.
#[derive(Deserialize)]
struct Found {
    #[serde(flatten)]
    pull: HubPull,
    repository_url: Option<String>,
    repository: Option<Holder>,
    pull_request: Option<Meta>,
}

/// A repository, as Forgejo's issue search names the one an issue is in.
#[derive(Deserialize)]
struct Holder {
    id: Option<Counted>,
    full_name: Option<String>,
}

/// What an issue that is a pull request says of it: Forgejo's search tells
/// a draft here alone.
#[derive(Deserialize)]
struct Meta {
    #[serde(default)]
    draft: bool,
}

/// A merge request, as GitLab lists a group's, with its references.
#[derive(Deserialize)]
struct LabFound {
    #[serde(flatten)]
    pull: LabPull,
    references: Option<References>,
}

/// How GitLab names a merge request from anywhere.
#[derive(Deserialize)]
struct References {
    full: Option<String>,
}

/// The full path of the repository GitHub's API names `url`: what follows
/// its `/repos/`, as `https://api.github.com/repos/acme/app` names
/// `acme/app`, where that is an owner and a name.
fn path_of(url: &str) -> Option<String> {
    let (_, path) = url.rsplit_once(REPOS)?;
    let (owner, name) = path.split_once('/')?;
    let named = |part: &str| !part.is_empty() && !part.contains('/');
    (named(owner) && named(name)).then(|| path.to_owned())
}

/// What GitHub's API names a repository below.
const REPOS: &str = "/repos/";

impl Found {
    /// The pull request it is, where it is one, with the repository it is
    /// in.
    fn read(self, forge: Forge) -> Result<Option<Open>, Error> {
        let Some(meta) = self.pull_request else {
            return Ok(None);
        };
        let mut item = self.pull.read(forge)?;
        item.draft = item.draft || meta.draft;
        let (named, id) = match self.repository {
            Some(holder) => (holder.full_name, holder.id.map(|id| id.0)),
            None => (None, None),
        };
        Ok(Some(Located {
            repository: named.or_else(|| self.repository_url.as_deref().and_then(path_of)),
            repository_id: id,
            item,
        }))
    }
}

/// The open pull requests one page of GitHub's search lists for the owner
/// `login`, and how many items it lists in all.
///
/// A search is a text GitHub reads, so what it lists is held to the owner
/// too: a pull request said to be in another's repository is left out.
fn searched(forge: Forge, login: &str, body: &[u8]) -> Result<Page<Open>, Error> {
    let searched: Searched = json(body)?;
    let (mut items, listed) = read_found(forge, searched.items)?;
    items.retain(|one| {
        one.repository()
            .and_then(|path| path.split_once('/'))
            .is_none_or(|(owner, _)| owner.eq_ignore_ascii_case(login))
    });
    Ok(Page {
        items,
        listed,
        end: End::Paged,
    })
}

/// The pull requests among `found`, and how many items it holds.
fn read_found(forge: Forge, found: Vec<Found>) -> Result<(Vec<Open>, usize), Error> {
    let listed = found.len();
    let mut items = Vec::with_capacity(listed);
    for one in found {
        items.extend(one.read(forge)?);
    }
    Ok((items, listed))
}

/// The open pull requests one page of GitLab's merge requests of a group
/// or Forgejo's issue search lists, and how many items it lists in all.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Open>, usize), Error> {
    match forge {
        Forge::GitLab => {
            let found: Vec<LabFound> = json(body)?;
            let listed = found.len();
            let items = found
                .into_iter()
                .map(|one| {
                    let repository = one
                        .references
                        .and_then(|references| references.full)
                        .and_then(|full| full.rsplit_once('!').map(|(path, _)| path.to_owned()));
                    let item = one.pull.read()?;
                    Ok(Located {
                        repository,
                        repository_id: item.repository_id(),
                        item,
                    })
                })
                .collect::<Result<_, Error>>()?;
            Ok((items, listed))
        }
        Forge::GitHub | Forge::Forgejo => read_found(forge, json(body)?),
    }
}

impl Owner {
    /// The flow that lists the pull requests open across the owner's
    /// repositories, each with the repository it is in: GitHub's search of
    /// them, the most recently changed first, whose
    /// [`total`](crate::Listed::total) says how many it found, of which it
    /// lists no more than the first thousand, and of which one it says is in
    /// another owner's repository is left out; GitLab's merge requests of a
    /// group and every project below it, the most recently changed first,
    /// counted as GitLab counts any listing; and Forgejo's issue search of
    /// the owner's pull requests, in the order Forgejo lists them.
    ///
    /// A pull request listed so says what its listing says of it: GitHub's
    /// search and Forgejo's names neither its base nor its head, which
    /// [`pull_detailed`](crate::Repository::pull_detailed) reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`](crate::Kind::Unsupported) where it is a GitLab
    /// user, whose merge requests GitLab lists only by who wrote or reviews
    /// them; and [`Kind::BadName`](crate::Kind::BadName) where its login is
    /// too long to be asked in a query.
    pub fn open_pulls(&self) -> Result<List<Located<PullRequest>>, Error> {
        let api = self.api();
        let size = self.page_size();
        Ok(match self.forge() {
            Forge::GitHub => {
                let qualifier = match self.kind() {
                    OwnerKind::Organization => "org",
                    OwnerKind::User => "user",
                };
                let query = queried(&format!("is:pr is:open {qualifier}:{}", self.login()))?;
                let first = format!(
                    "{}/search/issues?q={query}&sort=updated&order=desc&per_page={size}",
                    api.base()
                );
                List::of_below(api, first, searched, self.login())
            }
            Forge::GitLab => {
                let first = self.group_url(&format!(
                    "/merge_requests?state=opened&scope=all&order_by=updated_at&sort=desc&per_page={size}"
                ))?;
                List::of(api, first, page)
            }
            Forge::Forgejo => {
                let login = queried(self.login())?;
                let first = format!(
                    "{}/repos/issues/search?type=pulls&state=open&owner={login}&limit={size}",
                    api.base()
                );
                List::of(api, first, page)
            }
        })
    }
}

#[cfg(test)]
mod tests;
