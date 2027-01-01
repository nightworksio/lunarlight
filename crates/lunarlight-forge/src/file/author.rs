//! Who a commit says wrote it, and who committed it.
//!
//! A forge names the token's account as both where a write names neither.
//! GitHub's REST API and Forgejo's take an author and a committer, each a
//! name and an email (<https://docs.github.com/en/rest/repos/contents>,
//! <https://docs.github.com/en/rest/git/commits>, and Forgejo's `Identity`
//! of <https://codeberg.org/api/swagger>). GitLab's commits API takes an
//! author alone, by `author_name` and `author_email`, and commits as the
//! token's account
//! (<https://docs.gitlab.com/api/commits/#create-a-commit-with-multiple-files-and-actions>).
//! GitHub's GraphQL API takes neither: `createCommitOnBranch` commits as
//! the token's account.

use serde_json::{Value, json};

use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::repository::MOST_NAME;

/// A person a commit names, as its author or its committer: a name and an
/// email, as git writes one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Author {
    name: String,
    email: String,
}

impl Author {
    /// The person named `name`, at `email`.
    #[must_use]
    pub fn new(name: &str, email: &str) -> Self {
        Self {
            name: name.to_owned(),
            email: email.to_owned(),
        }
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The email.
    #[must_use]
    pub fn email(&self) -> &str {
        &self.email
    }

    /// Nothing, where git writes it as it is.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where its name or its email is blank, and
    /// [`Kind::BadName`] where either is longer than [`MOST_NAME`] or holds
    /// a `<`, a `>` or a line end, by which git tells a name from its email
    /// and a line of a commit from the next, or a NUL.
    fn checked(&self) -> Result<(), Error> {
        for part in [&self.name, &self.email] {
            if part.trim().is_empty() {
                return Err(Error::new(Kind::Empty));
            }
            if part.len() > MOST_NAME || part.contains(['<', '>', '\n', '\r', '\0']) {
                return Err(Error::new(Kind::BadName));
            }
        }
        Ok(())
    }
}

/// Who a commit names, where its caller names anyone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Signed {
    pub(crate) author: Option<Author>,
    pub(crate) committer: Option<Author>,
}

impl Signed {
    /// Whether it names no one, so the forge names the token's account.
    #[cfg(feature = "graphql")]
    pub(crate) const fn is_empty(&self) -> bool {
        self.author.is_none() && self.committer.is_none()
    }

    /// Nothing, where a commit on `forge` names whom it names.
    ///
    /// # Errors
    ///
    /// As an [`Author`] is refused, and [`Kind::Unsupported`] where it
    /// names a committer on GitLab, which commits as the token's account.
    pub(crate) fn checked(&self, forge: Forge) -> Result<(), Error> {
        for person in [&self.author, &self.committer].into_iter().flatten() {
            person.checked()?;
        }
        if forge == Forge::GitLab && self.committer.is_some() {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(())
    }

    /// Nothing, where a commit of GitHub's GraphQL API names whom it names:
    /// no one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it names anyone.
    #[cfg(feature = "graphql")]
    pub(crate) fn unnamed(&self) -> Result<(), Error> {
        if self.is_empty() {
            Ok(())
        } else {
            Err(Error::new(Kind::Unsupported))
        }
    }

    /// `body`, the JSON object of a request that makes a commit on `forge`,
    /// naming whom it names, as that forge takes them.
    pub(crate) fn onto(&self, forge: Forge, mut body: Value) -> Value {
        let Some(members) = body.as_object_mut() else {
            return body;
        };
        let person = |who: &Author| json!({ "name": who.name, "email": who.email });
        match forge {
            Forge::GitLab => {
                if let Some(author) = &self.author {
                    members.insert("author_name".to_owned(), json!(author.name));
                    members.insert("author_email".to_owned(), json!(author.email));
                }
            }
            Forge::GitHub | Forge::Forgejo => {
                if let Some(author) = &self.author {
                    members.insert("author".to_owned(), person(author));
                }
                if let Some(committer) = &self.committer {
                    members.insert("committer".to_owned(), person(committer));
                }
            }
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed(author: Option<Author>, committer: Option<Author>) -> Signed {
        Signed { author, committer }
    }

    #[test]
    fn each_forge_is_told_whom_a_commit_names_as_it_takes_them() {
        let (ada, bot) = (
            Author::new("Ada", "ada@example.com"),
            Author::new("Bot", "bot@example.com"),
        );
        let both = signed(Some(ada.clone()), Some(bot));
        for forge in [Forge::GitHub, Forge::Forgejo] {
            assert_eq!(
                both.onto(forge, json!({ "message": "m" })),
                json!({
                    "message": "m",
                    "author": { "name": "Ada", "email": "ada@example.com" },
                    "committer": { "name": "Bot", "email": "bot@example.com" },
                })
            );
        }
        let author = signed(Some(ada), None);
        assert_eq!(
            author.onto(Forge::GitLab, json!({ "branch": "b" })),
            json!({ "branch": "b", "author_name": "Ada", "author_email": "ada@example.com" })
        );
        assert_eq!(Signed::default().onto(Forge::GitHub, json!({})), json!({}));
        assert_eq!(both.onto(Forge::GitHub, json!([1])), json!([1]));
    }

    #[test]
    fn what_a_forge_or_git_cannot_take_is_refused() {
        let ada = || Author::new("Ada", "ada@example.com");
        assert_eq!(signed(Some(ada()), None).checked(Forge::GitLab), Ok(()));
        let committer = signed(None, Some(ada()));
        assert_eq!(committer.checked(Forge::GitHub), Ok(()));
        assert_eq!(
            committer.checked(Forge::GitLab).unwrap_err().reason(),
            Kind::Unsupported
        );
        for (name, email, refused) in [
            (" ", "a@example.com", Kind::Empty),
            ("Ada", "", Kind::Empty),
            ("Ada <a@example.com>", "a@example.com", Kind::BadName),
            ("Ada", "a@example.com>", Kind::BadName),
            ("Ada\nB", "a@example.com", Kind::BadName),
            ("Ada", "a\0@example.com", Kind::BadName),
        ] {
            let checked = signed(Some(Author::new(name, email)), None).checked(Forge::GitHub);
            assert_eq!(checked.unwrap_err().reason(), refused, "{name:?} {email:?}");
        }
        let long = "a".repeat(MOST_NAME.saturating_add(1));
        let checked =
            signed(None, Some(Author::new(&long, "a@example.com"))).checked(Forge::GitHub);
        assert_eq!(checked.unwrap_err().reason(), Kind::BadName);
        let longest = "a".repeat(MOST_NAME);
        let named = signed(Some(Author::new(&longest, "a@example.com")), None);
        assert_eq!(named.checked(Forge::GitHub), Ok(()));
        assert_eq!(ada().name(), "Ada");
        assert_eq!(ada().email(), "ada@example.com");
    }

    #[cfg(all(feature = "contents", feature = "graphql"))]
    #[test]
    fn a_change_names_whom_it_names_in_the_commit_each_forge_makes() {
        use crate::api::Api;
        use crate::file::{Change, Files};
        use crate::testing::{first, shown};

        let ada = || Author::new("Ada", "ada@example.com");
        let committer = signed(None, Some(ada()));
        assert_eq!(committer.unnamed().unwrap_err().reason(), Kind::Unsupported);
        assert_eq!(Signed::default().unnamed(), Ok(()));
        let named = json!({ "name": "Ada", "email": "ada@example.com" });
        let change = Change::new("m")
            .create("a", "1")
            .by(ada())
            .committed_by(ada());
        assert_eq!(change.author(), Some(&ada()));
        assert_eq!(change.committer(), Some(&ada()));
        for api in [Api::github(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            let body = shown(&first(repository.commit_files("main", &change).unwrap())).1;
            assert_eq!(body["author"], named);
            assert_eq!(body["committer"], named);
            let orphan = first(repository.create_orphan_branch("o", &change).unwrap());
            assert_ne!(format!("{orphan:?}"), "");
        }
        let gitlab = Api::gitlab().repository("a/b").unwrap();
        let authored = Change::new("m").create("a", "1").by(ada());
        let body = shown(&first(gitlab.commit_files("main", &authored).unwrap())).1;
        assert_eq!(body["author_name"], "Ada");
        assert_eq!(body["author_email"], "ada@example.com");
        assert_eq!(body.get("committer"), None);
        let refused = gitlab.commit_files("main", &change).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
        let github = Api::github().repository("a/b").unwrap();
        let graphed = github.commit_files_graphed("main", &authored).unwrap_err();
        assert_eq!(graphed.reason(), Kind::Unsupported);
        let files = Files::new("m").hold("a", "1").by(ada());
        let head = "0".repeat(40);
        let at = github.commit_at("main", &files, &head).unwrap_err();
        assert_eq!(at.reason(), Kind::Unsupported);
        assert!(github.replace_tree("main", &files, &head).is_ok());
        assert!(github.found_branch("pages", &files).is_ok());
        let blank = Change::new("m")
            .create("a", "1")
            .by(Author::new("", "a@example.com"));
        let refused = github.commit_files("main", &blank).unwrap_err();
        assert_eq!(refused.reason(), Kind::Empty);
    }
}
