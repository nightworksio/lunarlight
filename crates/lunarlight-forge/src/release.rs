//! A repository's releases: listed, read by their tag, and published.

use jiff::Timestamp;
use lunarlight_http::{Method, Stamped};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::answer::{at_any, json};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::list::{List, Weighed};
use crate::repository::{Repository, segment};
use crate::single::{Create, Get};

/// A release, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub(crate) tag: String,
    pub(crate) name: Option<String>,
    pub(crate) body: Option<String>,
    pub(crate) draft: bool,
    pub(crate) prerelease: Option<bool>,
    pub(crate) upcoming: Option<bool>,
    pub(crate) url: String,
    pub(crate) created: Option<Timestamp>,
    pub(crate) published: Option<Timestamp>,
}

impl Release {
    /// The tag it is of.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Its name, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its notes, where it has any.
    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// Whether it is a draft, which only those who may push see. Never on
    /// GitLab, which has none.
    #[must_use]
    pub const fn draft(&self) -> bool {
        self.draft
    }

    /// Whether it is marked a pre-release, on GitHub and Forgejo; nothing
    /// on GitLab, which marks none, and leaves it to the tag to say.
    #[must_use]
    pub const fn prerelease(&self) -> Option<bool> {
        self.prerelease
    }

    /// Whether it is to come, on GitLab: a release whose `released_at` is
    /// still ahead, as GitLab marks one, which is published and not a
    /// draft. Nothing on GitHub and Forgejo, which mark none, and nothing
    /// where GitLab does not say.
    #[must_use]
    pub const fn upcoming(&self) -> Option<bool> {
        self.upcoming
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// When it was made, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it was published: GitHub's and Forgejo's `published_at`, none
    /// for a draft; GitLab's `released_at`, which may be to come.
    #[must_use]
    pub const fn published(&self) -> Option<Timestamp> {
        self.published
    }
}

/// What a new release is published with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRelease {
    tag: String,
    target: Option<String>,
    name: Option<String>,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}

impl NewRelease {
    /// A release of the tag `tag`.
    #[must_use]
    pub fn new(tag: &str) -> Self {
        Self {
            tag: tag.to_owned(),
            target: None,
            name: None,
            body: None,
            draft: false,
            prerelease: false,
        }
    }

    /// The same release, its tag made at `reference`, a branch or a commit,
    /// where the tag is not there yet.
    #[must_use]
    pub fn target(mut self, reference: &str) -> Self {
        self.target = Some(reference.to_owned());
        self
    }

    /// The same release, named `name`.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// The same release, with `notes`.
    #[must_use]
    pub fn body(mut self, notes: &str) -> Self {
        self.body = Some(notes.to_owned());
        self
    }

    /// The same release, as a draft.
    #[must_use]
    pub const fn draft(mut self) -> Self {
        self.draft = true;
        self
    }

    /// The same release, marked a pre-release.
    #[must_use]
    pub const fn prerelease(mut self) -> Self {
        self.prerelease = true;
        self
    }
}

/// A release, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
pub(crate) struct HubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    html_url: String,
    created_at: Option<String>,
    published_at: Option<String>,
}

impl HubRelease {
    pub(crate) fn read(self) -> Result<Release, Error> {
        Ok(Release {
            tag: self.tag_name,
            name: self.name,
            body: self.body,
            draft: self.draft,
            prerelease: Some(self.prerelease),
            upcoming: None,
            url: self.html_url,
            created: at_any(self.created_at.as_deref())?,
            published: at_any(self.published_at.as_deref())?,
        })
    }
}

/// The links GitLab gives a release.
#[derive(Deserialize)]
struct LabLinks {
    #[serde(rename = "self")]
    own: String,
}

/// A release, as GitLab's API describes it.
#[derive(Deserialize)]
struct LabRelease {
    tag_name: String,
    name: Option<String>,
    description: Option<String>,
    created_at: Option<String>,
    released_at: Option<String>,
    upcoming_release: Option<bool>,
    #[serde(rename = "_links")]
    links: LabLinks,
}

impl LabRelease {
    fn read(self) -> Result<Release, Error> {
        Ok(Release {
            tag: self.tag_name,
            name: self.name,
            body: self.description,
            draft: false,
            prerelease: None,
            upcoming: self.upcoming_release,
            url: self.links.own,
            created: at_any(self.created_at.as_deref())?,
            published: at_any(self.released_at.as_deref())?,
        })
    }
}

/// The releases one page of `forge`'s lists, each weighed as a poll does:
/// by its tag, and by when it was published, or else made, so that a draft
/// published since the poll before is read as new where it is listed.
pub(crate) fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Release>>, Error> {
    let read: Vec<Release> = match forge {
        Forge::GitLab => json::<Vec<LabRelease>>(body)?
            .into_iter()
            .map(LabRelease::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubRelease>>(body)?
            .into_iter()
            .map(HubRelease::read)
            .collect::<Result<_, _>>()?,
    };
    let weighed = |release: Release| {
        let at = release.published.or(release.created);
        (Stamped::new(release.tag.clone(), at), Some(release))
    };
    Ok(read.into_iter().map(weighed).collect())
}

/// The release `forge` answered with.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<Release>, Error> {
    match forge {
        Forge::GitLab => json::<LabRelease>(body)?.read().map(Some),
        Forge::GitHub | Forge::Forgejo => json::<HubRelease>(body)?.read().map(Some),
    }
}

impl Repository {
    /// The flow that lists the releases, the newest first. GitHub and
    /// Forgejo list drafts only to a token that may push.
    ///
    /// A poll weighs a release by when it was published, and finds one
    /// where the forge lists it ahead of a release the poll before had
    /// read. GitHub and Forgejo list releases by when each was made, so a
    /// release made long before it was published, as a draft is, sits
    /// past releases published since, and where that is past the page the
    /// read stops at, the poll does not find it, and the read is not cut
    /// for it: nothing in a page says whether a release past it was
    /// published since. GitLab lists releases by when each was released,
    /// which is the time a poll weighs.
    #[must_use]
    pub fn releases(&self) -> List<Release> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        List::stamped(self, &format!("/releases?{}={size}", sized(forge)), page)
    }

    /// The flow that reads the release of the tag `tag`: it, or nothing
    /// where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `tag` is empty, `.` or `..`, or longer than
    /// is read.
    pub fn release(&self, tag: &str) -> Result<Get<Release>, Error> {
        let tag = segment(tag)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/releases/{tag}"),
            Forge::GitHub | Forge::Forgejo => format!("/releases/tags/{tag}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that publishes `release`, and reads it as it was published.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where its tag is blank, and [`Kind::Unsupported`]
    /// where it is a draft or a pre-release on GitLab, which has neither.
    pub fn publish(&self, release: &NewRelease) -> Result<Create<Release>, Error> {
        if blank(&release.tag) {
            return Err(Error::new(Kind::Empty));
        }
        let forge = self.forge();
        let gitlab = forge == Forge::GitLab;
        if gitlab && (release.draft || release.prerelease) {
            return Err(Error::new(Kind::Unsupported));
        }
        let (target, text) = if gitlab {
            ("ref", "description")
        } else {
            ("target_commitish", "body")
        };
        let mut body = Map::new();
        body.insert("tag_name".to_owned(), Value::from(release.tag.as_str()));
        for (name, value) in [
            (target, &release.target),
            ("name", &release.name),
            (text, &release.body),
        ] {
            if let Some(value) = value {
                body.insert(name.to_owned(), Value::from(value.as_str()));
            }
        }
        if !gitlab {
            body.insert("draft".to_owned(), Value::from(release.draft));
            body.insert("prerelease".to_owned(), Value::from(release.prerelease));
        }
        let request = self.send(Method::Post, "/releases", &Value::Object(body));
        Ok(Create::new(forge, request, one))
    }
}

#[cfg(test)]
mod tests;
