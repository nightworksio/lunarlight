//! Whether a GitLab namespace is a user's or a group's.
//!
//! GitLab names a user and a group from one set of paths, so a path a
//! file names, such as an owner in a CODEOWNERS file, may be either; one
//! request of its namespace says which.

use lunarlight_http::Method;
use serde::Deserialize;

use crate::answer::json;
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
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

impl Api {
    /// The flow that reads which kind of GitLab namespace `path` is, a
    /// username or a group's full path such as `group/subgroup`: its kind,
    /// or nothing where there is no such namespace, or the token may not
    /// see it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, whose owners have no
    /// namespaces; and [`Kind::BadName`] where `path` is longer than is
    /// read, or holds a name that is empty, `.` or `..`, or more names
    /// than a group's path.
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
