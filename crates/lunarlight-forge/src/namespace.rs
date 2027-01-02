//! Whether a GitLab namespace is a user's or a group's, and a GitLab group
//! by its path.
//!
//! GitLab names a user and a group from one set of paths, so a path a
//! file names, such as an owner in a CODEOWNERS file, may be either; one
//! request of its namespace says which. Its namespaces are those "available
//! to the current user" (<https://docs.gitlab.com/api/namespaces/>), so
//! whether there is a group at a path is asked of the groups themselves.

use lunarlight_http::Method;
use serde::Deserialize;

use crate::answer::{json, number};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::owned::Visibility;
use crate::owner::group_segment;
use crate::single::Get;

/// Which kind of account a GitLab namespace is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NamespaceKind {
    /// A user's, at the user's username.
    User,
    /// A group's or a subgroup's, at its full path.
    Group,
}

impl NamespaceKind {
    /// Every kind, in this order.
    pub const ALL: [Self; 2] = [Self::User, Self::Group];

    /// Its name, as each language writes it, and as GitLab writes its
    /// `kind`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Group => "group",
        }
    }
}

/// A namespace, as GitLab describes one, by its kind.
#[derive(Deserialize)]
struct LabNamespace {
    kind: String,
}

/// The kind of namespace `body` holds.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no namespace, or one of a kind not
/// known.
fn kind(_: Forge, body: &[u8]) -> Result<Option<NamespaceKind>, Error> {
    let read: LabNamespace = json(body)?;
    NamespaceKind::ALL
        .into_iter()
        .find(|kind| kind.name() == read.kind)
        .map(Some)
        .ok_or_else(|| Error::new(Kind::Malformed))
}

/// A GitLab group or subgroup, as GitLab describes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    id: u64,
    path: String,
    name: String,
    url: Option<String>,
    visibility: Visibility,
}

impl Group {
    /// Its id, which stays the same where it is renamed or moved.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its full path, as GitLab writes it, which names it to
    /// [`Api::organization`]: it may differ from the path it was asked by.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its name, which may hold spaces.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its web page, where GitLab names it.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Who may see it: private where GitLab does not say, so it is never
    /// read as more open than it is.
    #[must_use]
    pub const fn visibility(&self) -> Visibility {
        self.visibility
    }
}

/// A group, as GitLab describes one.
#[derive(Deserialize)]
struct LabGroup {
    #[serde(deserialize_with = "number")]
    id: u64,
    full_path: String,
    name: String,
    web_url: Option<String>,
    visibility: Option<String>,
}

/// The group `body` holds.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no group.
fn group(_: Forge, body: &[u8]) -> Result<Option<Group>, Error> {
    let read: LabGroup = json(body)?;
    Ok(Some(Group {
        id: read.id,
        path: read.full_path,
        name: read.name,
        url: read.web_url,
        visibility: read
            .visibility
            .as_deref()
            .map_or(Visibility::Private, Visibility::named),
    }))
}

impl Api {
    /// The flow that reads the GitLab group at `path`, a group's full path
    /// such as `group/subgroup`: it, or nothing where there is no such
    /// group, or the token may not see it, which GitLab does not tell apart.
    /// A public group is found without a token.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, whose organizations are
    /// no groups; and [`Kind::BadName`] where `path` is longer than is
    /// read, or holds a name that is empty, `.` or `..` or has a character
    /// no GitLab name has, or more names than a group's path.
    pub fn group(&self, path: &str) -> Result<Get<Group>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        // GitLab lists a group's projects with it unless it is told not to.
        let named = group_segment(path)?;
        let url = format!("{}/groups/{named}?with_projects=false", self.base());
        Ok(Get::new(
            Forge::GitLab,
            self.request(Method::Get, url),
            group,
        ))
    }

    /// The flow that reads which kind of GitLab namespace `path` is, a
    /// username or a group's full path such as `group/subgroup`: its kind,
    /// or nothing where there is no such namespace, or the token may not
    /// see it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, whose owners have no
    /// namespaces; and [`Kind::BadName`] where `path` is longer than is
    /// read, or holds a name that is empty, `.` or `..` or has a character
    /// no GitLab name has, or more names than a group's path.
    pub fn namespace(&self, path: &str) -> Result<Get<NamespaceKind>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let url = format!("{}/namespaces/{}", self.base(), group_segment(path)?);
        Ok(Get::new(
            Forge::GitLab,
            self.request(Method::Get, url),
            kind,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{answered, first};

    #[test]
    fn a_namespace_is_asked_by_its_path_on_gitlab_alone() {
        let request = first(Api::gitlab().namespace("group/sub").unwrap());
        assert_eq!(
            request.url.expose().as_str(),
            "https://gitlab.com/api/v4/namespaces/group%2Fsub"
        );
        for other in [Api::github(), Api::codeberg()] {
            assert_eq!(
                other.namespace("a").unwrap_err().reason(),
                Kind::Unsupported
            );
        }
        for refused in ["", "a//b", "a/.."] {
            let error = Api::gitlab().namespace(refused).unwrap_err();
            assert_eq!(error.reason(), Kind::BadName);
        }
    }

    #[test]
    fn a_group_is_asked_by_its_path_on_gitlab_alone() {
        let request = first(Api::gitlab().group("group/sub").unwrap());
        assert_eq!(
            request.url.expose().as_str(),
            "https://gitlab.com/api/v4/groups/group%2Fsub?with_projects=false"
        );
        for other in [Api::github(), Api::codeberg()] {
            assert_eq!(other.group("a").unwrap_err().reason(), Kind::Unsupported);
        }
        for refused in ["", "a//b", "a/.."] {
            let error = Api::gitlab().group(refused).unwrap_err();
            assert_eq!(error.reason(), Kind::BadName);
        }
    }

    #[test]
    fn a_group_is_read_or_is_not_there() {
        let read = |status, body| answered(Api::gitlab().group("a").unwrap(), status, body);
        let found = read(
            200,
            r#"{"id": 4, "full_path": "A/b", "name": "The b", "visibility": "internal",
                "web_url": "https://gitlab.com/groups/A/b"}"#,
        );
        let group = found.unwrap().unwrap();
        assert_eq!((group.id(), group.path()), (4, "A/b"));
        assert_eq!(group.name(), "The b");
        assert_eq!(group.url(), Some("https://gitlab.com/groups/A/b"));
        assert_eq!(group.visibility(), Visibility::Internal);
        let bare = read(200, r#"{"id": 4, "full_path": "a", "name": "a"}"#);
        let bare = bare.unwrap().unwrap();
        assert_eq!((bare.url(), bare.visibility()), (None, Visibility::Private));
        assert_eq!(read(404, "{}").unwrap(), None);
        for refused in ["{}", "[]", r#"{"id": "4", "full_path": "a", "name": "a"}"#] {
            assert_eq!(read(200, refused).unwrap_err().reason(), Kind::Malformed);
        }
    }

    #[test]
    fn a_namespace_is_read_by_its_kind() {
        let read = |status, body| answered(Api::gitlab().namespace("a").unwrap(), status, body);
        let user = read(200, r#"{"id": 1, "path": "a", "kind": "user"}"#);
        assert_eq!(user.unwrap(), Some(NamespaceKind::User));
        let group = read(200, r#"{"id": 2, "full_path": "a", "kind": "group"}"#);
        assert_eq!(group.unwrap(), Some(NamespaceKind::Group));
        assert_eq!(read(404, "{}").unwrap(), None);
        for refused in [r#"{"kind": "project"}"#, "{}", "[]"] {
            assert_eq!(read(200, refused).unwrap_err().reason(), Kind::Malformed);
        }
        let names: Vec<&str> = NamespaceKind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(names, ["user", "group"]);
    }
}
