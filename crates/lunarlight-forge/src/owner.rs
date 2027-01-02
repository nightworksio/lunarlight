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
    /// is read, or holds a character no login of the forge has, as
    /// [`user`](Self::user) says, or on GitLab where it holds a name that
    /// is empty, `.` or `..`, or more names than a group's path.
    pub fn organization(&self, login: &str) -> Result<Owner, Error> {
        let url = match self.forge() {
            Forge::GitLab => format!("{}/groups/{}", self.base(), group_segment(login)?),
            Forge::GitHub | Forge::Forgejo => {
                format!(
                    "{}/orgs/{}",
                    self.base(),
                    login_segment(self.forge(), login)?
                )
            }
        };
        Ok(self.owner(login, OwnerKind::Organization, url))
    }

    /// The user `login` names.
    ///
    /// A login is written into searches as well as paths, where a space or a
    /// `:` would begin another term and ask for more than the owner's. So one
    /// is taken only in the characters its forge names accounts by: ASCII
    /// letters and digits, `-` and `_`, and on GitHub an app's `[bot]` at the
    /// end; on GitLab `.` as well; and on Forgejo `.`, and the `@`, `:` and
    /// letters past ASCII of an account federated from another server, such
    /// as `@ana@example.com`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `login` is empty, `.` or `..`, longer than
    /// is read, or holds a character no login of the forge has.
    pub fn user(&self, login: &str) -> Result<Owner, Error> {
        let url = format!(
            "{}/users/{}",
            self.base(),
            login_segment(self.forge(), login)?
        );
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

/// What ends the login of a GitHub app's own account, such as
/// `dependabot[bot]`.
const BOT: &str = "[bot]";

/// Whether `login` holds only the characters `forge` names an account by.
///
/// GitHub's are letters, digits and dashes, and an `_` before the short code
/// of a managed user's enterprise
/// (<https://docs.github.com/en/enterprise-cloud@latest/admin/managing-iam/iam-configuration-reference/username-considerations-for-external-authentication>).
/// GitLab's add a `.` (<https://docs.gitlab.com/user/reserved_names/>), and
/// so do Forgejo's and Gitea's, and Forgejo names an account of another
/// server by its handle, whose letters may be of any script: nothing it is
/// asked by a login reads one of them as more than a letter.
fn names_on(forge: Forge, login: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    match forge {
        Forge::GitHub => {
            let login = login.strip_suffix(BOT).unwrap_or(login);
            !login.is_empty() && login.bytes().all(plain)
        }
        Forge::GitLab => login.bytes().all(|byte| plain(byte) || byte == b'.'),
        Forge::Forgejo => login
            .bytes()
            .all(|byte| plain(byte) || matches!(byte, b'.' | b'@' | b':') || !byte.is_ascii()),
    }
}

/// `login`, an account's on `forge`, as one segment of a path.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty, `.` or `..`, longer than is read,
/// or holds a character no login of the forge has, a `/` among them.
pub(crate) fn login_segment(forge: Forge, login: &str) -> Result<String, Error> {
    if !names_on(forge, login) {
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
/// is empty, `.` or `..` or has a character no GitLab name has, or more
/// names than a group's path.
pub(crate) fn group_segment(path: &str) -> Result<String, Error> {
    // The length is held first, so a path of many `/` is never split into
    // as many names.
    let held = path.len() <= MOST_PATH
        && path.split('/').count() < MOST_GITLAB_NAMES
        && path
            .split('/')
            .all(|name| is_segment_value(name) && names_on(Forge::GitLab, name));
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
                "octo-cat_acme",
                "https://api.github.com/users/octo-cat_acme",
            ),
            (
                Api::github(),
                OwnerKind::User,
                "dependabot[bot]",
                "https://api.github.com/users/dependabot%5Bbot%5D",
            ),
            (
                Api::codeberg(),
                OwnerKind::User,
                "@zoë.b-c_1@example.com:8443",
                "https://codeberg.org/api/v1/users/%40zo%C3%AB.b-c_1%40example.com%3A8443",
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
                "group/sub-a_b.c",
                "https://gitlab.com/api/v4/groups/group%2Fsub-a_b.c",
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

    #[test]
    fn a_login_that_would_add_to_what_is_asked_is_refused() {
        for (api, login) in [
            (Api::github(), "acme user:victim"),
            (Api::github(), "acme:victim"),
            (Api::github(), "acme\"victim"),
            (Api::github(), "acme.app"),
            (Api::github(), "acmé"),
            (Api::github(), "[bot]"),
            (Api::github(), "a[bot]b"),
            (Api::gitlab(), "acme victim"),
            (Api::gitlab(), "@acme"),
            (Api::gitlab(), "acme:victim"),
            (Api::gitlab(), "acmé"),
            (Api::gitlab(), "acme[bot]"),
            (Api::codeberg(), "acme victim"),
            (Api::codeberg(), "acme\tvictim"),
            (Api::codeberg(), "acme&victim"),
            (Api::codeberg(), "acme[bot]"),
        ] {
            for refused in [api.organization(login), api.user(login)] {
                assert_eq!(refused.unwrap_err().reason(), Kind::BadName, "{login}");
            }
        }
        let grouped = Api::gitlab().organization("group/sub group");
        assert_eq!(grouped.unwrap_err().reason(), Kind::BadName);
    }
}
