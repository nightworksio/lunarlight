//! A GitHub App's installations, listed by owner and by user, and an app
//! read by its slug.
//!
//! An organization lists the apps installed on it to its owners, and a
//! user's token lists the installations it may reach to that user: each is
//! an [`Installation`], as [`Finding`](crate::Finding) reads one, with the
//! app's slug and client ID beside its id. An app is read by its slug, the
//! name GitHub gives it in its URLs, with the permissions it asks of
//! whoever installs it.

use lunarlight_http::Method;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::answer::{json, number};
use crate::api::{Api, Forge, sized};
use crate::app::{Installation, installations, permissions};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::owner::{Owner, OwnerKind};
use crate::repository::segment;
use crate::single::Get;

/// A GitHub App, as GitHub describes it to anyone who asks by its slug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    id: u64,
    slug: String,
    client_id: Option<String>,
    name: String,
    permissions: Vec<(String, String)>,
}

impl AppInfo {
    /// Its id, which an installation names it by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its slug, the name GitHub gives it in its URLs.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.slug
    }

    /// Its client ID, where GitHub named it: what its JWT may name it by.
    #[must_use]
    pub fn client_id(&self) -> Option<&str> {
        self.client_id.as_deref()
    }

    /// Its name, as its page shows it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Each permission it asks of whoever installs it, GitHub's name with
    /// its level, by name.
    #[must_use]
    pub fn permissions(&self) -> &[(String, String)] {
        &self.permissions
    }
}

/// An app, as GitHub writes one.
#[derive(Deserialize)]
struct HubApp {
    #[serde(deserialize_with = "number")]
    id: u64,
    slug: String,
    client_id: Option<String>,
    name: String,
    #[serde(default)]
    permissions: Map<String, Value>,
}

/// The app `body` holds.
fn app(_: Forge, body: &[u8]) -> Result<Option<AppInfo>, Error> {
    let read: HubApp = json(body)?;
    Ok(Some(AppInfo {
        id: read.id,
        slug: read.slug,
        client_id: read.client_id,
        name: read.name,
        permissions: permissions(read.permissions)?,
    }))
}

impl Api {
    /// The flow that lists the installations of apps the user whose token
    /// this API carries may reach, a token GitHub made for that user: each
    /// app's installation on each account the user reaches it through.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no apps.
    pub fn user_installations(&self) -> Result<List<Installation>, Error> {
        self.apps()?;
        let size = self.read_within().page_on(Forge::GitHub);
        let first = format!(
            "{}/user/installations?{}={size}",
            self.base(),
            sized(Forge::GitHub)
        );
        Ok(List::of(self, first, installations))
    }

    /// The flow that reads the app whose slug is `slug`: it, or nothing
    /// where GitHub has none, as it answers an app it does not show.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, and [`Kind::BadName`]
    /// where `slug` is empty, `.` or `..`, or longer than is read.
    pub fn app(&self, slug: &str) -> Result<Get<AppInfo>, Error> {
        self.apps()?;
        let url = format!("{}/apps/{}", self.base(), segment(slug)?);
        Ok(Get::new(Forge::GitHub, self.request(Method::Get, url), app))
    }
}

impl Owner {
    /// The flow that lists the installations of apps on it, an
    /// organization, which GitHub lists to its owners alone: nothing where
    /// GitHub shows none to the token.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no apps, and
    /// for a user, whose installations GitHub lists to the user's own token
    /// alone, as [`Api::user_installations`] asks.
    pub fn installations(&self) -> Result<List<Installation>, Error> {
        self.api().apps()?;
        if self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let first = format!(
            "{}/installations?{}={}",
            self.url(),
            sized(Forge::GitHub),
            self.page_size()
        );
        Ok(List::of(self.api(), first, installations))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{answered, first};

    #[test]
    fn installations_are_listed_by_organization_and_by_user() {
        let api = Api::github();
        let owned = first(api.organization("acme").unwrap().installations().unwrap());
        assert_eq!(
            owned.url.expose().as_str(),
            "https://api.github.com/orgs/acme/installations?per_page=100"
        );
        let mine = first(api.user_installations().unwrap());
        assert_eq!(
            mine.url.expose().as_str(),
            "https://api.github.com/user/installations?per_page=100"
        );
        let user = api.user("octocat").unwrap().installations().unwrap_err();
        assert_eq!(user.reason(), Kind::Unsupported);
        for other in [Api::gitlab(), Api::codeberg()] {
            let organization = other.organization("acme").unwrap();
            assert_eq!(
                organization.installations().unwrap_err().reason(),
                Kind::Unsupported
            );
            assert_eq!(
                other.user_installations().unwrap_err().reason(),
                Kind::Unsupported
            );
            assert_eq!(other.app("a").unwrap_err().reason(), Kind::Unsupported);
        }
    }

    #[test]
    fn a_page_of_installations_is_read_with_each_app_s_slug() {
        let body = r#"{"total_count": 2, "installations": [
            {"id": 1, "app_id": 7, "app_slug": "herder", "client_id": "Iv1.a"},
            {"id": 2}
        ]}"#;
        let (read, listed) = installations(Forge::GitHub, body.as_bytes()).unwrap();
        assert_eq!(listed, 2);
        assert_eq!(
            (read[0].slug(), read[0].client_id(), read[0].app()),
            (Some("herder"), Some("Iv1.a"), Some(7))
        );
        assert_eq!((read[1].slug(), read[1].client_id()), (None, None));
        for refused in [r#"[{"id": 1}]"#, r#"{"installations": [{"id": "1"}]}"#] {
            let error = installations(Forge::GitHub, refused.as_bytes()).unwrap_err();
            assert_eq!(error.reason(), Kind::Malformed);
        }
    }

    #[test]
    fn an_app_is_read_by_its_slug() {
        let api = Api::github();
        let request = first(api.app("my app").unwrap());
        assert_eq!(
            request.url.expose().as_str(),
            "https://api.github.com/apps/my%20app"
        );
        assert_eq!(api.app("..").unwrap_err().reason(), Kind::BadName);
        let body = r#"{"id": 7, "slug": "herder", "client_id": "Iv1.a", "name": "Herder",
            "permissions": {"metadata": "read", "contents": "write"}}"#;
        let read = answered(api.app("herder").unwrap(), 200, body)
            .unwrap()
            .unwrap();
        assert_eq!(
            (read.id(), read.slug(), read.name()),
            (7, "herder", "Herder")
        );
        assert_eq!(read.client_id(), Some("Iv1.a"));
        assert_eq!(
            read.permissions(),
            [
                ("contents".to_owned(), "write".to_owned()),
                ("metadata".to_owned(), "read".to_owned())
            ]
        );
        let none = answered(api.app("gone").unwrap(), 404, "{}").unwrap();
        assert_eq!(none, None);
        let bare = answered(
            api.app("a").unwrap(),
            200,
            r#"{"id": 1, "slug": "a", "name": "A"}"#,
        );
        assert_eq!(bare.unwrap().unwrap().client_id(), None);
        let level = r#"{"id": 1, "slug": "a", "name": "A", "permissions": {"x": 1}}"#;
        let refused = answered(api.app("a").unwrap(), 200, level).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed);
    }
}
