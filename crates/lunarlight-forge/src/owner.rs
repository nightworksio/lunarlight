//! An owner of repositories on a forge: an organization, a GitLab group or
//! a user, and the URLs below it.

use lunarlight_http::{encode_segment, is_segment_value};

use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::repository::{MOST_GITLAB_NAMES, MOST_PATH, segment};

/// Which kind of owner one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OwnerKind {
    /// An organization, or on GitLab a group, which may be a subgroup.
    Organization,
    /// A user.
    User,
}

impl OwnerKind {
    /// Every kind, in this order.
    pub const ALL: [Self; 2] = [Self::Organization, Self::User];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Organization => "organization",
            Self::User => "user",
        }
    }
}

/// An owner of repositories, as its forge's API names it, with what its
/// [`Api`] holds: what it lists, such as its packages and its activity,
/// is asked below it.
#[derive(Debug, Clone)]
pub struct Owner {
    api: Api,
    login: String,
    kind: OwnerKind,
    url: String,
}

impl Api {
    /// The organization `login` names: on GitLab the group at the full
    /// path `login`, such as `group/subgroup`, written as one segment, as
    /// GitLab names a group by its path.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `login` is empty, `.` or `..`, longer than
    /// is read, or holds a `/`, or on GitLab where it holds a name that is
    /// empty, `.` or `..`, or more names than a group's path.
    pub fn organization(&self, login: &str) -> Result<Owner, Error> {
        let url = match self.forge() {
            Forge::GitLab => format!("{}/groups/{}", self.base(), group_segment(login)?),
            Forge::GitHub | Forge::Forgejo => {
                format!("{}/orgs/{}", self.base(), login_segment(login)?)
            }
        };
        Ok(self.owner(login, OwnerKind::Organization, url))
    }

    /// The user `login` names.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `login` is empty, `.` or `..`, longer than
    /// is read, or holds a `/`.
    pub fn user(&self, login: &str) -> Result<Owner, Error> {
        let url = format!("{}/users/{}", self.base(), login_segment(login)?);
        Ok(self.owner(login, OwnerKind::User, url))
    }

    fn owner(&self, login: &str, kind: OwnerKind, url: String) -> Owner {
        Owner {
            api: self.clone(),
            login: login.to_owned(),
            kind,
            url,
        }
    }
}

/// `login` as one segment of a path.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty, `.` or `..`, longer than is read,
/// or holds a `/`.
pub(crate) fn login_segment(login: &str) -> Result<String, Error> {
    if login.contains('/') {
        return Err(Error::new(Kind::BadName));
    }
    segment(login)
}

/// `path`, a GitLab group's or a namespace's full path such as
/// `group/subgroup`, as one segment, `/` escaped, as GitLab names one.
///
/// # Errors
///
/// [`Kind::BadName`] where it is longer than is read, or holds a name that
/// is empty, `.` or `..`, or more names than a group's path.
pub(crate) fn group_segment(path: &str) -> Result<String, Error> {
    // The length is held first, so a path of many `/` is never split into
    // as many names.
    let held = path.len() <= MOST_PATH
        && path.split('/').count() < MOST_GITLAB_NAMES
        && path.split('/').all(is_segment_value);
    if !held {
        return Err(Error::new(Kind::BadName));
    }
    Ok(encode_segment(path))
}

impl Owner {
    /// The API it is asked through.
    #[must_use]
    pub const fn api(&self) -> &Api {
        &self.api
    }

    /// The forge it is on.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.api.forge()
    }

    /// Its login, or a GitLab group's full path, as it was given.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.login
    }

    /// Which kind of owner it is.
    #[must_use]
    pub const fn kind(&self) -> OwnerKind {
        self.kind
    }

    /// The URL of its API, below which what it lists is asked, but for
    /// Forgejo's packages, which Forgejo lists below its own path.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// How many items a page asks for.
    pub(crate) fn page_size(&self) -> usize {
        self.api.read_within().page_on(self.forge())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_is_named_below_its_api_as_its_forge_names_it() {
        for (api, kind, login, url) in [
            (
                Api::github(),
                OwnerKind::Organization,
                "acme",
                "https://api.github.com/orgs/acme",
            ),
            (
                Api::github(),
                OwnerKind::User,
                "octo cat",
                "https://api.github.com/users/octo%20cat",
            ),
            (
                Api::codeberg(),
                OwnerKind::Organization,
                "forgejo",
                "https://codeberg.org/api/v1/orgs/forgejo",
            ),
            (
                Api::gitlab(),
                OwnerKind::Organization,
                "group/sub",
                "https://gitlab.com/api/v4/groups/group%2Fsub",
            ),
            (
                Api::gitlab(),
                OwnerKind::User,
                "root",
                "https://gitlab.com/api/v4/users/root",
            ),
        ] {
            let owner = match kind {
                OwnerKind::Organization => api.organization(login),
                OwnerKind::User => api.user(login),
            }
            .unwrap();
            assert_eq!(owner.url(), url);
            assert_eq!((owner.login(), owner.kind()), (login, kind));
            assert_eq!(owner.forge(), api.forge());
            assert_eq!(owner.api().base(), api.base());
        }
        assert_eq!(OwnerKind::Organization.name(), "organization");
        assert_eq!(OwnerKind::User.name(), "user");
        let deepest = ["g"].repeat(MOST_GITLAB_NAMES - 1).join("/");
        assert!(Api::gitlab().organization(&deepest).is_ok());
        assert_eq!(
            Api::codeberg().organization("acme").unwrap().page_size(),
            50
        );
    }

    #[test]
    fn a_login_that_names_nothing_or_another_path_is_refused() {
        let deeper = ["g"].repeat(MOST_GITLAB_NAMES).join("/");
        let long = "a".repeat(MOST_PATH + 1);
        for refused in [
            Api::github().organization("acme/app"),
            Api::github().organization(""),
            Api::codeberg().organization(".."),
            Api::github().user("a/b"),
            Api::gitlab().user("group/user"),
            Api::gitlab().organization("group//sub"),
            Api::gitlab().organization("group/.."),
            Api::gitlab().organization(&deeper),
            Api::gitlab().organization(&long),
        ] {
            assert_eq!(refused.unwrap_err().reason(), Kind::BadName);
        }
    }
}
