//! What a forge says of a repository beside something else: the one a
//! webhook delivery is of, and the one a package is linked to.
//!
//! A forge says less here than where the repository is read
//! [whole](crate::Details), and each forge other things, so what it did not
//! say is told from what it said is not so: a filter that asks whether a
//! repository is archived must not read silence as no.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::answer::{Counted, filled};
use crate::api::Forge;
use crate::owned::Visibility;

/// A repository, as a forge describes it beside a webhook delivery or a
/// package: its full path, and of the rest what the forge says.
///
/// GitHub and Forgejo describe it as they do where it is asked for. GitLab
/// names its id, its names, its page and who may see it in a delivery, and
/// its id and its path beside a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryInfo {
    pub(crate) id: Option<u64>,
    pub(crate) path: String,
    pub(crate) title: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) visibility: Option<Visibility>,
    pub(crate) topics: Option<Vec<String>>,
    pub(crate) properties: Option<Vec<(String, Vec<String>)>>,
    pub(crate) archived: Option<bool>,
    pub(crate) fork: Option<bool>,
    pub(crate) template: Option<bool>,
    pub(crate) language: Option<String>,
}

impl RepositoryInfo {
    /// The repository at `path` of which nothing else is said.
    pub(crate) const fn at(path: String) -> Self {
        Self {
            id: None,
            path,
            title: None,
            url: None,
            visibility: None,
            topics: None,
            properties: None,
            archived: None,
            fork: None,
            template: None,
            language: None,
        }
    }

    /// Its id on the forge, which stays the same where it is renamed or
    /// moved.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Its full path, which names it to
    /// [`Api::repository`](crate::Api::repository): `owner/name`, or a
    /// GitLab project's path through its groups.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its own name, the last of its path.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(self.path.as_str(), |(_, name)| name)
    }

    /// The name it shows: a GitLab project's display name, which may hold
    /// spaces, and its own [`name`](Self::name) where the forge says no
    /// other.
    #[must_use]
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or_else(|| self.name())
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Who may see it. A caller that shows what it was told takes silence
    /// for [`Private`](Visibility::Private).
    #[must_use]
    pub const fn visibility(&self) -> Option<Visibility> {
        self.visibility
    }

    /// Its topics, in the order the forge lists them. GitLab says none in a
    /// delivery.
    #[must_use]
    pub fn topics(&self) -> Option<&[String]> {
        self.topics.as_deref()
    }

    /// The custom properties GitHub sets on it, each with its values, by
    /// name: one GitHub leaves unset is left out.
    #[must_use]
    pub fn properties(&self) -> Option<&[(String, Vec<String>)]> {
        self.properties.as_deref()
    }

    /// Whether it is archived, and takes no more changes.
    #[must_use]
    pub const fn archived(&self) -> Option<bool> {
        self.archived
    }

    /// Whether it is a fork of another.
    #[must_use]
    pub const fn fork(&self) -> Option<bool> {
        self.fork
    }

    /// Whether it is a template others are made from.
    #[must_use]
    pub const fn template(&self) -> Option<bool> {
        self.template
    }

    /// The language most of its code is in, as GitHub and Forgejo name it.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }
}

/// A custom property's value, as GitHub writes it: one text, or several
/// for a property of several choices.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Property {
    One(String),
    Many(Vec<String>),
}

/// Each custom property `properties` sets, with its values, by name: one
/// GitHub leaves unset, `null`, is left out.
pub(crate) fn set(properties: BTreeMap<String, Option<Property>>) -> Vec<(String, Vec<String>)> {
    properties
        .into_iter()
        .filter_map(|(name, value)| {
            let values = match value? {
                Property::One(value) => vec![value],
                Property::Many(values) => values,
            };
            Some((name, values))
        })
        .collect()
}

/// A repository, as GitHub, Forgejo and Gitea describe it beside something
/// else.
#[derive(Deserialize)]
pub(crate) struct HubInfo {
    full_name: String,
    id: Option<Counted>,
    html_url: Option<String>,
    visibility: Option<String>,
    private: Option<bool>,
    internal: Option<bool>,
    topics: Option<Vec<String>>,
    custom_properties: Option<BTreeMap<String, Option<Property>>>,
    archived: Option<bool>,
    fork: Option<bool>,
    is_template: Option<bool>,
    template: Option<bool>,
    #[serde(default, deserialize_with = "filled")]
    language: Option<String>,
}

impl HubInfo {
    /// The repository, as `forge` describes it.
    pub(crate) fn read(self, forge: Forge) -> RepositoryInfo {
        // GitHub names who may see it; Forgejo flags it, as GitHub does
        // too, where it names nothing.
        let visibility = match (forge, self.visibility.as_deref()) {
            (Forge::GitHub, Some(said)) => Some(Visibility::named(said)),
            _ => self
                .private
                .map(|private| Visibility::flagged(Some(private), self.internal == Some(true))),
        };
        RepositoryInfo {
            id: self.id.map(|Counted(id)| id),
            path: self.full_name,
            title: None,
            url: self.html_url,
            visibility,
            topics: self.topics,
            properties: self.custom_properties.map(set),
            archived: self.archived,
            fork: self.fork,
            template: self.is_template.or(self.template),
            language: self.language,
        }
    }
}

/// The level GitLab's deliveries give a project anyone may see
/// (`Gitlab::VisibilityLevel::PUBLIC`).
#[cfg(feature = "events")]
const LAB_PUBLIC: u64 = 20;

/// The level GitLab's deliveries give a project anyone signed in may see
/// (`Gitlab::VisibilityLevel::INTERNAL`).
#[cfg(feature = "events")]
const LAB_INTERNAL: u64 = 10;

/// A project, as GitLab describes it in a delivery.
#[cfg(feature = "events")]
#[derive(Deserialize)]
pub(crate) struct LabInfo {
    path_with_namespace: String,
    id: Option<Counted>,
    name: Option<String>,
    web_url: Option<String>,
    visibility_level: Option<Counted>,
}

#[cfg(feature = "events")]
impl LabInfo {
    /// The project. A level GitLab adds is read as private, so it is never
    /// read as more open than it is.
    pub(crate) fn read(self) -> RepositoryInfo {
        RepositoryInfo {
            id: self.id.map(|Counted(id)| id),
            title: self.name,
            url: self.web_url,
            visibility: self.visibility_level.map(|Counted(level)| match level {
                LAB_PUBLIC => Visibility::Public,
                LAB_INTERNAL => Visibility::Internal,
                _ => Visibility::Private,
            }),
            ..RepositoryInfo::at(self.path_with_namespace)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answer::json;

    fn hub(forge: Forge, body: &str) -> RepositoryInfo {
        json::<HubInfo>(body.as_bytes()).unwrap().read(forge)
    }

    #[cfg(feature = "events")]
    fn lab(body: &str) -> RepositoryInfo {
        json::<LabInfo>(body.as_bytes()).unwrap().read()
    }

    #[test]
    fn a_repository_is_described_as_github_and_forgejo_do() {
        let body = r#"{"id": 7, "name": "app", "full_name": "acme/app", "html_url": "https://h/acme/app",
            "visibility": "internal", "private": true, "topics": ["cli"],
            "custom_properties": {"team": "core", "langs": ["rust", "ts"], "unset": null},
            "archived": true, "fork": false, "is_template": true, "language": "Rust"}"#;
        let info = hub(Forge::GitHub, body);
        assert_eq!((info.id(), info.path()), (Some(7), "acme/app"));
        assert_eq!((info.name(), info.title()), ("app", "app"));
        assert_eq!(info.url(), Some("https://h/acme/app"));
        assert_eq!(info.visibility(), Some(Visibility::Internal));
        assert_eq!(info.topics(), Some(&["cli".to_owned()][..]));
        assert_eq!(
            info.properties(),
            Some(
                &[
                    ("langs".to_owned(), vec!["rust".to_owned(), "ts".to_owned()]),
                    ("team".to_owned(), vec!["core".to_owned()]),
                ][..]
            )
        );
        assert_eq!(
            (info.archived(), info.fork(), info.template()),
            (Some(true), Some(false), Some(true))
        );
        assert_eq!(info.language(), Some("Rust"));
        let bare = hub(Forge::GitHub, r#"{"full_name": "app", "language": ""}"#);
        assert_eq!((bare.name(), bare.title()), ("app", "app"));
        assert_eq!(bare, RepositoryInfo::at("app".to_owned()));
        assert_eq!((bare.id(), bare.url()), (None, None));
        assert_eq!((bare.visibility(), bare.topics()), (None, None));
        assert_eq!((bare.properties(), bare.language()), (None, None));
        assert_eq!(
            (bare.archived(), bare.fork(), bare.template()),
            (None, None, None)
        );
    }

    #[test]
    fn who_may_see_it_is_said_as_each_forge_says_it() {
        for (forge, said, seen) in [
            (
                Forge::GitHub,
                r#""private": false"#,
                Some(Visibility::Public),
            ),
            (
                Forge::GitHub,
                r#""private": true"#,
                Some(Visibility::Private),
            ),
            // Forgejo's flags say it, and no name it might write.
            (
                Forge::Forgejo,
                r#""private": false, "internal": true, "visibility": "public""#,
                Some(Visibility::Internal),
            ),
            (
                Forge::Forgejo,
                r#""private": false, "internal": false"#,
                Some(Visibility::Public),
            ),
            (Forge::Forgejo, r#""internal": true"#, None),
        ] {
            let body = format!(r#"{{"full_name": "a/b", {said}}}"#);
            assert_eq!(hub(forge, &body).visibility(), seen, "{said}");
        }
        #[cfg(feature = "events")]
        for (level, seen) in [
            (0, Visibility::Private),
            (10, Visibility::Internal),
            (15, Visibility::Private),
            (20, Visibility::Public),
        ] {
            let body = format!(r#"{{"path_with_namespace": "g/p", "visibility_level": {level}}}"#);
            assert_eq!(lab(&body).visibility(), Some(seen), "{level}");
        }
        assert_eq!(
            hub(Forge::Forgejo, r#"{"full_name": "a/b", "template": true}"#).template(),
            Some(true)
        );
    }

    #[cfg(feature = "events")]
    #[test]
    fn a_project_shows_its_own_name() {
        let info = lab(
            r#"{"id": 9, "name": "My App", "path_with_namespace": "group/sub/app", "web_url": "https://l/app"}"#,
        );
        assert_eq!((info.id(), info.path()), (Some(9), "group/sub/app"));
        assert_eq!((info.name(), info.title()), ("app", "My App"));
        assert_eq!(info.url(), Some("https://l/app"));
        assert_eq!((info.visibility(), info.topics()), (None, None));
    }
}
