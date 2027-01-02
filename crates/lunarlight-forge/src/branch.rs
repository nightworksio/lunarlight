//! A repository's branches: one read with the commit it is at, and one made
//! from a commit.

use lunarlight_bytes::is_lower_hex;
use lunarlight_http::{Method, encode_segment};
use serde::Deserialize;
use serde_json::json;

use crate::answer::json;
use crate::api::{Forge, github_alone};
use crate::error::{Error, Kind};
use crate::file::{moved, path_segments};
use crate::repository::{Repository, queried, segment};
use crate::single::{Acting, Create, Get};

/// What a branch is named under, as a reference.
pub(crate) const HEADS: &str = "refs/heads/";

/// A branch, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Branch {
    name: String,
    sha: String,
    protected: bool,
}

impl Branch {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The sha of the commit it is at.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// Whether a rule of the forge's protects it, as the forge says; a
    /// branch just made is said to be unprotected on GitHub, whose answer
    /// to making one says nothing of it.
    #[must_use]
    pub const fn protected(&self) -> bool {
        self.protected
    }
}

/// A branch, as GitHub describes one.
#[derive(Deserialize)]
struct HubBranch {
    name: String,
    commit: HubCommit,
    #[serde(default)]
    protected: bool,
}

#[derive(Deserialize)]
struct HubCommit {
    sha: String,
}

/// A branch, as GitLab and Forgejo describe one.
#[derive(Deserialize)]
struct LabBranch {
    name: String,
    commit: LabCommit,
    #[serde(default)]
    protected: bool,
}

#[derive(Deserialize)]
struct LabCommit {
    id: String,
}

/// A reference GitHub made, as its Git references API answers it.
#[derive(Deserialize)]
struct HubReference {
    #[serde(rename = "ref")]
    name: String,
    object: HubCommit,
}

/// The branch `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Branch>, Error> {
    Ok(Some(match forge {
        Forge::GitHub => {
            let branch: HubBranch = json(body)?;
            Branch {
                name: branch.name,
                sha: branch.commit.sha,
                protected: branch.protected,
            }
        }
        Forge::GitLab | Forge::Forgejo => {
            let branch: LabBranch = json(body)?;
            Branch {
                name: branch.name,
                sha: branch.commit.id,
                protected: branch.protected,
            }
        }
    }))
}

/// The branch `forge` answered it made: on GitHub the reference it made,
/// and elsewhere the branch.
fn made(forge: Forge, body: &[u8]) -> Result<Option<Branch>, Error> {
    if forge != Forge::GitHub {
        return one(forge, body);
    }
    let made: HubReference = json(body)?;
    let name = made
        .name
        .strip_prefix(HEADS)
        .ok_or_else(|| Error::new(Kind::Malformed))?;
    Ok(Some(Branch {
        name: name.to_owned(),
        sha: made.object.sha,
        protected: false,
    }))
}

/// `name`, a branch to be made, where git names a branch so, as `git
/// check-ref-format --branch` holds one: a forge refuses another, and
/// GitHub refuses it as it refuses a branch that is there, so a caller
/// that makes the branch where it is not there would take the refusal for
/// another's having made it.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty, `.` or `..`, or longer than
/// [`MOST_NAME`](crate::MOST_NAME); where it starts with `-`, is `@` or
/// `HEAD`, or ends with `.`; where it holds `..`, `@{`, a control
/// character, a space or any of `~^:?*[\`; or where a name between its
/// `/`s is empty, starts with `.` or ends with `.lock`.
pub(crate) fn branch_name(name: &str) -> Result<(), Error> {
    segment(name)?;
    let refused = name.starts_with('-')
        || matches!(name, "@" | "HEAD")
        || name.ends_with('.')
        || name.contains("..")
        || name.contains("@{")
        || name
            .bytes()
            .any(|byte| byte.is_ascii_control() || b" ~^:?*[\\".contains(&byte))
        || name.split('/').any(|part| {
            // Compared as git compares it, case and all.
            part.is_empty() || part.starts_with('.') || part.as_bytes().ends_with(b".lock")
        });
    if refused {
        return Err(Error::new(Kind::BadName));
    }
    Ok(())
}

/// Whether `sha` is written as a commit's full object id: 40 hexadecimal
/// digits for SHA-1, 64 for SHA-256, in lower case as git writes them.
pub(crate) fn full_sha(sha: &str) -> bool {
    matches!(sha.len(), 40 | 64) && is_lower_hex(sha)
}

impl Repository {
    /// Where its branch `name` is, below it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is empty, `.` or `..`, or longer than
    /// is read.
    pub(crate) fn branch_at(&self, name: &str) -> Result<String, Error> {
        let name = segment(name)?;
        Ok(match self.forge() {
            Forge::GitLab => format!("/repository/branches/{name}"),
            Forge::GitHub | Forge::Forgejo => format!("/branches/{name}"),
        })
    }

    /// The flow that reads the branch `name`: it, with the commit it is
    /// at, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is empty, `.` or `..`, or longer than
    /// is read.
    pub fn branch(&self, name: &str) -> Result<Get<Branch>, Error> {
        let tail = self.branch_at(name)?;
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that makes the branch `name` at the commit `from`, its full
    /// sha, which is what GitHub makes one from.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is no name git gives a branch, as
    /// `git check-ref-format --branch` holds one, or is longer than is
    /// read, or `from` is not a full sha in lower case. Sent, it is
    /// refused as a [`Kind::Conflict`] where the branch is there, and a
    /// [`Kind::Missing`] where the commit or the repository is not.
    pub fn create_branch(&self, name: &str, from: &str) -> Result<Create<Branch>, Error> {
        branch_name(name)?;
        if !full_sha(from) {
            return Err(Error::new(Kind::BadName));
        }
        let request = match self.forge() {
            Forge::GitHub => self.send(
                Method::Post,
                "/git/refs",
                &json!({ "ref": format!("{HEADS}{name}"), "sha": from }),
            ),
            Forge::GitLab => self.send(
                Method::Post,
                &format!(
                    "/repository/branches?branch={}&ref={}",
                    queried(name)?,
                    encode_segment(from)
                ),
                &json!({}),
            ),
            Forge::Forgejo => self.send(
                Method::Post,
                "/branches",
                &json!({ "new_branch_name": name, "old_ref_name": from }),
            ),
        };
        Ok(Create::compared(self.forge(), request, made))
    }

    /// The flow that removes the branch `name`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is no name git gives a branch, as
    /// `git check-ref-format --branch` holds one, or is longer than is
    /// read. Sent, it is refused as a [`Kind::Missing`] where the branch is
    /// not there on GitLab and Forgejo, which answer it `404`; GitHub
    /// answers it `422`, as it answers a branch it will not remove, which
    /// is refused as [`Kind::Answered`] with what GitHub said.
    pub fn delete_branch(&self, name: &str) -> Result<Acting, Error> {
        branch_name(name)?;
        let tail = match self.forge() {
            Forge::GitHub => format!("/git/refs/heads/{}", path_segments(name)),
            Forge::GitLab | Forge::Forgejo => self.branch_at(name)?,
        };
        let request = self.api().request(Method::Delete, self.below(&tail));
        Ok(Acting::new(self.forge(), request))
    }

    /// The flow that moves the branch `name` to the commit `to`, its full
    /// sha, and reads it as it was moved: only to a commit that follows on
    /// from where it is, unless `force` says to move it wherever it is, as
    /// a caller that keeps a branch of its own sets it back. `force` writes
    /// over whatever the branch is at, so a caller that read it first moves
    /// it by [`move_branch_from`](Self::move_branch_from), from the commit
    /// it read alone.
    ///
    /// GitHub alone moves a branch. GitLab and Forgejo only remove one and
    /// make it again, between which another may write to it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo; [`Kind::BadName`] where
    /// `name` is no name git gives a branch, as `git check-ref-format
    /// --branch` holds one, or is longer than is read, or `to` is not a
    /// full sha in lower case. Sent, it is refused as a [`Kind::Conflict`]
    /// where `to` does not follow on from where the branch is and `force`
    /// is not set, and where the branch is not there, both of which GitHub
    /// answers `422`.
    pub fn move_branch(&self, name: &str, to: &str, force: bool) -> Result<Create<Branch>, Error> {
        github_alone(self.forge())?;
        branch_name(name)?;
        if !full_sha(to) {
            return Err(Error::new(Kind::BadName));
        }
        Ok(Create::compared(
            self.forge(),
            moved(self, name, to, force),
            made,
        ))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::response;

    use super::*;
    use crate::api::Api;
    use crate::testing::{answered, first, found, shown};

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn a_branch_is_read_with_the_commit_it_is_at() {
        let github = Api::github().repository("a/b").unwrap();
        let read = github.branch("feature/x").unwrap();
        let body = r#"{"name":"feature/x","commit":{"sha":"c1"},"protected":true}"#;
        let branch = answered(read, 200, body).unwrap().unwrap();
        assert_eq!(
            (branch.name(), branch.sha(), branch.protected()),
            ("feature/x", "c1", true)
        );
        for api in [Api::gitlab(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            let body = r#"{"name":"main","commit":{"id":"c2"}}"#;
            let branch = answered(repository.branch("main").unwrap(), 200, body).unwrap();
            assert_eq!(
                branch.map(|b| (b.sha, b.protected)),
                Some(("c2".into(), false))
            );
            assert_eq!(
                answered(repository.branch("gone").unwrap(), 404, "").unwrap(),
                None
            );
        }
        let gitlab = Api::gitlab().repository("a/b").unwrap();
        let (url, _) = shown(&first(gitlab.branch("feature/x").unwrap()));
        assert_eq!(
            url,
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/branches/feature%2Fx"
        );
        assert_eq!(github.branch("..").unwrap_err().reason(), Kind::BadName);
    }

    #[test]
    fn a_branch_is_made_from_a_full_sha_each_forge_its_own_way() {
        let github = Api::github().repository("a/b").unwrap();
        let (url, body) = shown(&first(github.create_branch("state", SHA).unwrap()));
        assert_eq!(url, "https://api.github.com/repos/a/b/git/refs");
        assert_eq!(body, json!({ "ref": "refs/heads/state", "sha": SHA }));
        let made = r#"{"ref":"refs/heads/state","object":{"sha":"0123"}}"#;
        let branch = found(
            github.create_branch("state", SHA).unwrap(),
            response(201, &[], made),
        )
        .unwrap();
        assert_eq!((branch.name(), branch.sha()), ("state", "0123"));
        let tag = r#"{"ref":"refs/tags/state","object":{"sha":"0123"}}"#;
        let refused = answered(github.create_branch("state", SHA).unwrap(), 201, tag);
        assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
        let there = answered(github.create_branch("state", SHA).unwrap(), 422, "");
        assert_eq!(there.unwrap_err().reason(), Kind::Conflict);

        let gitlab = Api::gitlab().repository("a/b").unwrap();
        let (url, _) = shown(&first(gitlab.create_branch("a+b/c", SHA).unwrap()));
        assert_eq!(
            url,
            format!(
                "https://gitlab.com/api/v4/projects/a%2Fb/repository/branches?branch=a%2Bb%2Fc&ref={SHA}"
            )
        );
        let there = answered(gitlab.create_branch("a", SHA).unwrap(), 400, "");
        assert_eq!(there.unwrap_err().reason(), Kind::Conflict);

        let forgejo = Api::codeberg().repository("a/b").unwrap();
        let (url, body) = shown(&first(forgejo.create_branch("state", SHA).unwrap()));
        assert_eq!(url, "https://codeberg.org/api/v1/repos/a/b/branches");
        assert_eq!(
            body,
            json!({ "new_branch_name": "state", "old_ref_name": SHA })
        );
        let made = r#"{"name":"state","commit":{"id":"c3"}}"#;
        let branch = answered(forgejo.create_branch("state", SHA).unwrap(), 201, made).unwrap();
        assert_eq!(branch.sha(), "c3");
        let gone = answered(forgejo.create_branch("state", SHA).unwrap(), 404, "");
        assert_eq!(gone.unwrap_err().reason(), Kind::Missing);
    }

    #[test]
    fn a_branch_is_made_from_a_full_sha_alone() {
        let github = Api::github().repository("a/b").unwrap();
        let long = SHA.repeat(2);
        let sha256 = &long[..64];
        assert!(github.create_branch("x", sha256).is_ok());
        for from in [
            "main",
            &SHA[..39],
            &SHA.to_uppercase(),
            &format!("{}g", &SHA[..39]),
        ] {
            let refused = github.create_branch("x", from).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName, "{from}");
        }
        assert_eq!(
            github.create_branch("", SHA).unwrap_err().reason(),
            Kind::BadName
        );
    }

    #[test]
    fn a_branch_is_made_with_a_name_git_gives_a_branch_alone() {
        let github = Api::github().repository("a/b").unwrap();
        for name in [
            "state",
            "feature/x",
            "a+b/c",
            "v1.2",
            "x@y",
            "a-",
            "a.lockx",
            "Zoë",
        ] {
            assert!(github.create_branch(name, SHA).is_ok(), "{name}");
        }
        for name in [
            "state.lock",
            "a.lock/b",
            "a..b",
            "x~1",
            "x^",
            "a:b",
            "a b",
            "a?",
            "a*",
            "a[b",
            "a\\b",
            "a\tb",
            "a\u{7f}b",
            "a@{b",
            "@",
            "HEAD",
            "-x",
            "a.",
            ".a",
            "a/.b",
            "/a",
            "a/",
            "a//b",
        ] {
            let refused = github.create_branch(name, SHA).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName, "{name:?}");
        }
        // A branch is read by any name, as one made elsewhere may be named
        // so.
        assert!(github.branch("state.lock").is_ok());
    }

    #[test]
    fn a_branch_is_removed_on_every_forge_and_moved_on_github_alone() {
        let github = Api::github().repository("a/b").unwrap();
        let at = "https://api.github.com/repos/a/b/git/refs/heads/feature/x";
        let removed = shown(&first(github.delete_branch("feature/x").unwrap()));
        assert_eq!(removed, (at.to_owned(), json!(null)));
        let moved = shown(&first(github.move_branch("feature/x", SHA, true).unwrap()));
        assert_eq!(moved, (at.to_owned(), json!({ "sha": SHA, "force": true })));
        for name in ["a/../b", ".a", "a//b"] {
            let refused = github.delete_branch(name).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName, "{name:?}");
            let refused = github.move_branch(name, SHA, false).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName, "{name:?}");
        }
        let short = github.move_branch("b", "0123456", false).unwrap_err();
        assert_eq!(short.reason(), Kind::BadName);
        let behind = r#"{"message":"Update is not a fast forward"}"#;
        let refused = answered(github.move_branch("b", SHA, false).unwrap(), 422, behind);
        assert_eq!(refused.unwrap_err().reason(), Kind::Conflict);
        for api in [Api::gitlab(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            let refused = repository.move_branch("b", SHA, true).unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
            let (url, _) = shown(&first(repository.delete_branch("feature/x").unwrap()));
            assert!(url.ends_with("/branches/feature%2Fx"), "{url}");
        }
    }
}
