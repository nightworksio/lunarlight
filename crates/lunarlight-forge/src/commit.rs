//! A repository's commits: listed from a branch or of a pull request, read
//! one at a time, and the last of a branch's that changed a path.
//!
//! Who a commit says wrote it is what its writer typed. Git takes any name
//! and any address, and no forge checks either as a commit is pushed, so a
//! [`Person`] is a claim. The account a forge ties a commit to is the one
//! whose address the commit names, which is no more than a claim either
//! unless the commit's signature is [verified](Commit::verified).

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::account::{Account, HubTied};
use crate::answer::{at_any, json};
use crate::api::Forge;
use crate::error::Error;
use crate::file::checked_path;
use crate::list::{List, Weighed};
use crate::repository::{Repository, numbered, queried, segment};
use crate::single::Get;

/// The most commits GitHub lists of a pull request, however many it has: of
/// one with as many, a caller is not told whether there are more.
/// (<https://docs.github.com/en/rest/pulls/pulls#list-commits-on-a-pull-request>)
pub const MOST_GITHUB_PULL_COMMITS: usize = 250;

/// Who wrote or committed a commit, as git records them: the name and the
/// address whoever made the commit typed, which nobody checked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Person {
    pub(crate) name: String,
    pub(crate) email: String,
    pub(crate) at: Option<Timestamp>,
}

impl Person {
    /// Their name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Their email address, as git records it.
    #[must_use]
    pub fn email(&self) -> &str {
        &self.email
    }

    /// When they wrote or committed it, where the forge says.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        self.at
    }
}

/// A commit, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub(crate) sha: String,
    pub(crate) message: String,
    pub(crate) author: Option<Person>,
    pub(crate) committer: Option<Person>,
    pub(crate) author_account: Option<Account>,
    pub(crate) committer_account: Option<Account>,
    pub(crate) parents: Vec<String>,
    pub(crate) url: Option<String>,
    pub(crate) verified: Option<bool>,
}

impl Commit {
    /// Its object id.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// Its message, whole.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Who it says wrote it: a name and an address its maker typed.
    #[must_use]
    pub const fn author(&self) -> Option<&Person> {
        self.author.as_ref()
    }

    /// Who it says committed it, as its maker's git wrote them.
    #[must_use]
    pub const fn committer(&self) -> Option<&Person> {
        self.committer.as_ref()
    }

    /// The account GitHub or Forgejo matched its author's email to, where
    /// they matched one. GitLab matches none in its answer. It is whose
    /// address the commit names, and not who made or pushed it.
    #[must_use]
    pub const fn author_account(&self) -> Option<&Account> {
        self.author_account.as_ref()
    }

    /// The account GitHub or Forgejo matched its committer's email to, as
    /// [`author_account`](Self::author_account) does its author's: on GitHub
    /// `web-flow` for a commit made on its web pages.
    #[must_use]
    pub const fn committer_account(&self) -> Option<&Account> {
        self.committer_account.as_ref()
    }

    /// The login of its [`author_account`](Self::author_account).
    #[must_use]
    pub fn login(&self) -> Option<&str> {
        self.author_account().map(Account::login)
    }

    /// The object ids of its parents, in order.
    #[must_use]
    pub fn parents(&self) -> &[String] {
        &self.parents
    }

    /// Its web page, where the forge names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Whether the forge verified its signature, as GitHub and Forgejo say
    /// where they read it: `false` where it is unsigned, or signed by a key
    /// the forge does not tie to its author, as a commit GitHub made through
    /// its own API is signed by GitHub's. GitLab says nothing of it in a
    /// commit, nor Forgejo in a listing of commits, which is asked not to
    /// work it out for each, nor any forge in a push's commits.
    #[must_use]
    pub const fn verified(&self) -> Option<bool> {
        self.verified
    }
}

/// Someone git recorded, as GitHub and Forgejo write them.
#[derive(Deserialize)]
struct HubPerson {
    name: String,
    email: String,
    date: Option<String>,
}

impl HubPerson {
    fn read(self) -> Result<Person, Error> {
        Ok(Person {
            at: at_any(self.date.as_deref())?,
            name: self.name,
            email: self.email,
        })
    }
}

/// Whether a commit's signature was verified, as GitHub and Forgejo write
/// it within the commit git holds.
#[derive(Deserialize)]
struct HubVerification {
    verified: bool,
}

/// The commit git holds, as GitHub and Forgejo write it within theirs.
#[derive(Deserialize)]
struct HubGit {
    message: String,
    author: Option<HubPerson>,
    committer: Option<HubPerson>,
    verification: Option<HubVerification>,
}

/// A parent, as GitHub and Forgejo name one.
#[derive(Deserialize)]
struct HubParent {
    sha: String,
}

/// The account a commit is tied to, where it is to one.
fn tied(account: Option<HubTied>) -> Result<Option<Account>, Error> {
    account.map_or(Ok(None), HubTied::read)
}

/// A commit, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
struct HubCommit {
    sha: String,
    html_url: Option<String>,
    commit: HubGit,
    author: Option<HubTied>,
    committer: Option<HubTied>,
    #[serde(default)]
    parents: Vec<HubParent>,
}

impl HubCommit {
    fn read(self) -> Result<Commit, Error> {
        Ok(Commit {
            sha: self.sha,
            message: self.commit.message,
            author: self.commit.author.map(HubPerson::read).transpose()?,
            committer: self.commit.committer.map(HubPerson::read).transpose()?,
            author_account: tied(self.author)?,
            committer_account: tied(self.committer)?,
            parents: self.parents.into_iter().map(|parent| parent.sha).collect(),
            url: self.html_url,
            verified: self
                .commit
                .verification
                .map(|verification| verification.verified),
        })
    }
}

/// A commit, as GitLab's API describes it.
#[derive(Deserialize)]
struct LabCommit {
    id: String,
    message: String,
    author_name: Option<String>,
    author_email: Option<String>,
    authored_date: Option<String>,
    committer_name: Option<String>,
    committer_email: Option<String>,
    committed_date: Option<String>,
    #[serde(default)]
    parent_ids: Vec<String>,
    web_url: Option<String>,
}

/// Someone git recorded, from GitLab's three fields, where it names them.
fn person(
    name: Option<String>,
    email: Option<String>,
    date: Option<&str>,
) -> Result<Option<Person>, Error> {
    let at = at_any(date)?;
    Ok(match (name, email) {
        (None, None) => None,
        (name, email) => Some(Person {
            name: name.unwrap_or_default(),
            email: email.unwrap_or_default(),
            at,
        }),
    })
}

impl LabCommit {
    fn read(self) -> Result<Commit, Error> {
        Ok(Commit {
            author: person(
                self.author_name,
                self.author_email,
                self.authored_date.as_deref(),
            )?,
            committer: person(
                self.committer_name,
                self.committer_email,
                self.committed_date.as_deref(),
            )?,
            sha: self.id,
            message: self.message,
            author_account: None,
            committer_account: None,
            parents: self.parent_ids,
            url: self.web_url,
            verified: None,
        })
    }
}

/// The commits one page of `forge`'s lists, each weighed as a poll does:
/// by its sha alone. A commit never changes, and its sha names it whole,
/// where its dates are what its author's clock wrote: a commit rebased
/// onto the branch after a poll can be dated before what that poll read.
pub(crate) fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Commit>>, Error> {
    let read: Vec<Commit> = match forge {
        Forge::GitLab => json::<Vec<LabCommit>>(body)?
            .into_iter()
            .map(LabCommit::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubCommit>>(body)?
            .into_iter()
            .map(HubCommit::read)
            .collect::<Result<_, _>>()?,
    };
    let weighed = |commit: Commit| (Stamped::new(commit.sha.clone(), None), Some(commit));
    Ok(read.into_iter().map(weighed).collect())
}

/// The commit `forge` answered with.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<Commit>, Error> {
    match forge {
        Forge::GitLab => json::<LabCommit>(body)?.read().map(Some),
        Forge::GitHub | Forge::Forgejo => json::<HubCommit>(body)?.read().map(Some),
    }
}

/// The first commit `forge` listed, the newest, or nothing where it listed
/// none: every commit of the page is read, so a page that is not commits is
/// refused whichever of them is asked for.
fn newest(forge: Forge, body: &[u8]) -> Result<Option<Commit>, Error> {
    let read: Vec<Commit> = match forge {
        Forge::GitLab => json::<Vec<LabCommit>>(body)?
            .into_iter()
            .map(LabCommit::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubCommit>>(body)?
            .into_iter()
            .map(HubCommit::read)
            .collect::<Result<_, _>>()?,
    };
    Ok(read.into_iter().next())
}

impl Repository {
    /// The flow that lists the commits reachable from `reference`, a branch,
    /// a tag or a commit, or from the default branch where it names none,
    /// the newest first. On Forgejo, what each commit changed is not asked
    /// for, which it would otherwise work out for every one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `reference` is empty
    /// or longer than is read.
    pub fn commits(&self, reference: Option<&str>) -> Result<List<Commit>, Error> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match forge {
            Forge::GitHub => format!("/commits?per_page={size}"),
            Forge::GitLab => format!("/repository/commits?per_page={size}"),
            Forge::Forgejo => {
                format!("/commits?limit={size}&stat=false&verification=false&files=false")
            }
        };
        let list = List::stamped(self, &tail, page);
        let Some(reference) = reference else {
            return Ok(list);
        };
        let name = match forge {
            Forge::GitLab => "ref_name",
            Forge::GitHub | Forge::Forgejo => "sha",
        };
        Ok(list.asking(name, &queried(reference)?))
    }

    /// The flow that lists the commits of the pull request `number`, in the
    /// order the forge lists them: those its head holds past its base, or on
    /// GitLab those of the merge request's latest version.
    ///
    /// [`Listed::whole`](crate::Listed::whole) tells a whole list from one
    /// that is not, and a caller that judges a pull request by who added a
    /// commit to it takes no other. GitHub lists
    /// [`MOST_GITHUB_PULL_COMMITS`] and says nothing of the rest, so a list
    /// of as many is not whole. GitLab and Forgejo say how many there are,
    /// and a list of fewer is not whole. Nor is one cut at the
    /// [`Limits`](crate::Limits) it is read within.
    ///
    /// A list is of the pull request as it stands while it is read. A caller
    /// that acts on the list holds its act to a head: it looks for that head
    /// among the commits, and names it where it approves or merges. GitLab
    /// makes a merge request's version after the request is made, so a list
    /// of no commits says nothing of it yet.
    ///
    /// The name and the address of each commit's author and committer are
    /// what its maker typed, and an account is the one that address is of: a
    /// commit in somebody else's name is made by writing theirs. So who
    /// wrote a commit is a reason to refuse an approval and never to take
    /// one, and [`Commit::verified`], which Forgejo is not asked for here,
    /// is what ties a commit to a key.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn pull_commits(&self, number: u64) -> Result<List<Commit>, Error> {
        let number = numbered(number)?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        Ok(match forge {
            Forge::GitHub => {
                let tail = format!("/pulls/{number}/commits?per_page={size}");
                List::stamped(self, &tail, page).ending_at(MOST_GITHUB_PULL_COMMITS)
            }
            Forge::GitLab => {
                let tail = format!("/merge_requests/{number}/commits?per_page={size}");
                List::stamped(self, &tail, page)
            }
            Forge::Forgejo => {
                let tail =
                    format!("/pulls/{number}/commits?limit={size}&verification=false&files=false");
                List::stamped(self, &tail, page)
            }
        })
    }

    /// The flow that reads the commit `sha`, or the one a branch or a tag
    /// names: it, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `sha` is empty, `.` or
    /// `..`, or longer than is read.
    pub fn commit(&self, sha: &str) -> Result<Get<Commit>, Error> {
        let sha = segment(sha)?;
        let tail = match self.forge() {
            Forge::GitHub => format!("/commits/{sha}"),
            Forge::GitLab => format!("/repository/commits/{sha}"),
            Forge::Forgejo => format!("/git/commits/{sha}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that reads the last commit reachable from `reference`, a
    /// branch, a tag or a commit, that changed `path`, a file or what lies
    /// below a directory: it, or nothing where none did, as where nothing
    /// is at the path. Its committer's time is when the path last changed
    /// there, which no read of a file or a tree says.
    ///
    /// One page of one commit is asked of the forge's listing of commits,
    /// so the forge walks the history and answers the newest alone.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPath`](crate::Kind::BadPath) where `path` is not a
    /// file's path, and [`Kind::BadName`](crate::Kind::BadName) where
    /// `reference` is empty or longer than is read.
    pub fn last_commit(&self, reference: &str, path: &str) -> Result<Get<Commit>, Error> {
        let path = lunarlight_encoding::percent::form(checked_path(path)?.as_bytes());
        let reference = queried(reference)?;
        let tail = match self.forge() {
            Forge::GitHub => format!("/commits?per_page=1&sha={reference}&path={path}"),
            Forge::GitLab => {
                format!("/repository/commits?per_page=1&ref_name={reference}&path={path}")
            }
            Forge::Forgejo => format!(
                "/commits?limit=1&stat=false&verification=false&files=false\
                 &sha={reference}&path={path}"
            ),
        };
        Ok(Get::new(self.forge(), self.get(&tail), newest))
    }
}

#[cfg(test)]
mod tests;
