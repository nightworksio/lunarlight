//! A GitLab project's container images, as its registry holds them: each
//! image, the tags of one, and one tag read whole, with its digest and size.

use jiff::Timestamp;
use serde::Deserialize;

use crate::answer::{Counted, at_any, json};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::list::List;
use crate::repository::{Repository, segment};
use crate::single::Get;

/// An image a project's container registry holds: the tags pushed under
/// one name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Image {
    id: u64,
    name: String,
    path: String,
    location: String,
    tags: Option<u64>,
    created: Option<Timestamp>,
}

impl Image {
    /// Its id, which [`Repository::image_tags`] names it by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name below the project, empty for the image named as the
    /// project is.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its full path in the registry: the project's, and its name.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where it is pulled from: the registry's host, and its path.
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }

    /// How many tags it has, as GitLab counted them.
    #[must_use]
    pub const fn tags(&self) -> Option<u64> {
        self.tags
    }

    /// When it was first pushed, where GitLab says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// A tag of an image: as GitLab lists it, its name and where it is
/// pulled from, and read whole, the manifest it names too.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageTag {
    name: String,
    path: String,
    location: String,
    digest: Option<String>,
    revision: Option<String>,
    size: Option<u64>,
    created: Option<Timestamp>,
}

impl ImageTag {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its image's path and its name, parted by a `:`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where it is pulled from: the registry's host, and its path.
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }

    /// The digest of the manifest it names, which a pull by digest asks
    /// for, read whole alone.
    #[must_use]
    pub fn digest(&self) -> Option<&str> {
        self.digest.as_deref()
    }

    /// The digest of its image's configuration, read whole alone.
    #[must_use]
    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    /// How many bytes its layers hold, read whole alone.
    #[must_use]
    pub const fn size(&self) -> Option<u64> {
        self.size
    }

    /// When it was pushed, read whole alone.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// An image, as GitLab's registry API answers it.
#[derive(Deserialize)]
struct LabImage {
    id: u64,
    name: String,
    path: String,
    location: String,
    tags_count: Option<Counted>,
    created_at: Option<String>,
}

impl LabImage {
    /// The image it describes.
    fn read(self) -> Result<Image, Error> {
        Ok(Image {
            id: self.id,
            name: self.name,
            path: self.path,
            location: self.location,
            tags: self.tags_count.map(|Counted(tags)| tags),
            created: at_any(self.created_at.as_deref())?,
        })
    }
}

/// A tag, as GitLab's registry API lists it, and answers it read whole.
#[derive(Deserialize)]
struct LabTag {
    name: String,
    path: String,
    location: String,
    digest: Option<String>,
    revision: Option<String>,
    total_size: Option<Counted>,
    created_at: Option<String>,
}

impl LabTag {
    /// The tag it describes.
    fn read(self) -> Result<ImageTag, Error> {
        Ok(ImageTag {
            name: self.name,
            path: self.path,
            location: self.location,
            digest: self.digest,
            revision: self.revision,
            size: self.total_size.map(|Counted(size)| size),
            created: at_any(self.created_at.as_deref())?,
        })
    }
}

/// The images one page of GitLab's lists, and how many.
fn images(_forge: Forge, body: &[u8]) -> Result<(Vec<Image>, usize), Error> {
    let read = json::<Vec<LabImage>>(body)?
        .into_iter()
        .map(LabImage::read)
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// The tags one page of GitLab's lists, and how many.
fn tags(_forge: Forge, body: &[u8]) -> Result<(Vec<ImageTag>, usize), Error> {
    let read = json::<Vec<LabTag>>(body)?
        .into_iter()
        .map(LabTag::read)
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// The tag GitLab answered read whole.
fn tag(_forge: Forge, body: &[u8]) -> Result<Option<ImageTag>, Error> {
    json::<LabTag>(body)?.read().map(Some)
}

impl Repository {
    /// The flow that lists the images of a GitLab project's container
    /// registry, each with how many tags it has.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, whose container images
    /// are packages, which [`Owner::packages`](crate::Owner::packages)
    /// lists.
    pub fn images(&self) -> Result<List<Image>, Error> {
        let size = self.registry()?;
        let tail = format!("/registry/repositories?tags_count=true&per_page={size}");
        Ok(List::new(self, &tail, images))
    }

    /// The flow that lists the tags of the image `image` of a GitLab
    /// project's container registry, each by its name and where it is
    /// pulled from, which [`image_tag`](Self::image_tag) reads whole.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo.
    pub fn image_tags(&self, image: u64) -> Result<List<ImageTag>, Error> {
        let size = self.registry()?;
        let tail = format!("/registry/repositories/{image}/tags?per_page={size}");
        Ok(List::new(self, &tail, tags))
    }

    /// The flow that reads the tag `name` of the image `image` of a GitLab
    /// project's container registry whole, with the digest of the manifest
    /// it names and how many bytes its layers hold: or nothing where there
    /// is no such tag, image or project, or none the token is shown.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, and [`Kind::BadName`]
    /// where `name` is empty, `.` or `..`, or longer than is read.
    pub fn image_tag(&self, image: u64, name: &str) -> Result<Get<ImageTag>, Error> {
        self.registry()?;
        let tail = format!("/registry/repositories/{image}/tags/{}", segment(name)?);
        Ok(Get::new(self.forge(), self.get(&tail), tag))
    }

    /// How many of a registry's images or tags are asked to a page, where
    /// the forge keeps a project's registry.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab project.
    fn registry(&self) -> Result<usize, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(self.api().read_within().page_on(Forge::GitLab))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Api;
    use crate::testing::{answered, first, shown};

    const IMAGE: &str = r#"{
      "id": 1, "name": "", "path": "g/p", "project_id": 9,
      "location": "registry.gitlab.com/g/p", "created_at": "2026-01-01T00:00:00Z",
      "cleanup_policy_started_at": null, "tags_count": 3
    }"#;

    const TAG: &str = r#"{
      "name": "v1.0", "path": "g/p:v1.0", "location": "registry.gitlab.com/g/p:v1.0",
      "revision": "abc", "short_revision": "abc", "digest": "sha256:def",
      "created_at": "2026-01-02T00:00:00Z", "total_size": 2048
    }"#;

    #[test]
    fn a_project_s_images_and_their_tags_are_asked_for() {
        let project = Api::gitlab().repository("g/p").unwrap();
        assert_eq!(
            shown(&first(project.images().unwrap())).0,
            "https://gitlab.com/api/v4/projects/g%2Fp/registry/repositories?tags_count=true&per_page=100"
        );
        assert_eq!(
            shown(&first(project.image_tags(1).unwrap())).0,
            "https://gitlab.com/api/v4/projects/g%2Fp/registry/repositories/1/tags?per_page=100"
        );
        assert_eq!(
            shown(&first(project.image_tag(1, "v1.0").unwrap())).0,
            "https://gitlab.com/api/v4/projects/g%2Fp/registry/repositories/1/tags/v1.0"
        );
        let refused = project.image_tag(1, "..").unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
        for api in [Api::github(), Api::codeberg()] {
            let repository = api.repository("a/b").unwrap();
            assert_eq!(repository.images().unwrap_err().reason(), Kind::Unsupported);
            let refused = repository.image_tags(1).unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
            let refused = repository.image_tag(1, "v1").unwrap_err();
            assert_eq!(refused.reason(), Kind::Unsupported);
        }
    }

    #[test]
    fn an_image_and_a_tag_are_read_as_gitlab_describes_them() {
        let (read, listed) = images(Forge::GitLab, format!("[{IMAGE}]").as_bytes()).unwrap();
        assert_eq!(listed, 1);
        let image = &read[0];
        assert_eq!((image.id(), image.name(), image.path()), (1, "", "g/p"));
        assert_eq!(image.location(), "registry.gitlab.com/g/p");
        assert_eq!(image.tags(), Some(3));
        assert_eq!(
            image.created().map(|at| at.to_string()).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        let listed_tag =
            r#"[{"name": "v1.0", "path": "g/p:v1.0", "location": "registry.gitlab.com/g/p:v1.0"}]"#;
        let (read, listed) = tags(Forge::GitLab, listed_tag.as_bytes()).unwrap();
        assert_eq!(listed, 1);
        let tagged = &read[0];
        assert_eq!((tagged.name(), tagged.path()), ("v1.0", "g/p:v1.0"));
        assert_eq!(tagged.location(), "registry.gitlab.com/g/p:v1.0");
        assert_eq!(
            (
                tagged.digest(),
                tagged.revision(),
                tagged.size(),
                tagged.created()
            ),
            (None, None, None, None)
        );
        let project = Api::gitlab().repository("g/p").unwrap();
        let whole = answered(project.image_tag(1, "v1.0").unwrap(), 200, TAG)
            .unwrap()
            .unwrap();
        assert_eq!(
            (whole.digest(), whole.revision(), whole.size()),
            (Some("sha256:def"), Some("abc"), Some(2048))
        );
        assert_eq!(
            whole.created().map(|at| at.to_string()).as_deref(),
            Some("2026-01-02T00:00:00Z")
        );
        assert_eq!(
            answered(project.image_tag(1, "v9").unwrap(), 404, "").unwrap(),
            None
        );
        for body in [
            IMAGE.replace("2026-01-01T00:00:00Z", "then"),
            IMAGE.replace(r#""location": "registry.gitlab.com/g/p","#, ""),
        ] {
            let refused = images(Forge::GitLab, format!("[{body}]").as_bytes()).unwrap_err();
            assert_eq!(refused.reason(), Kind::Malformed, "{body}");
        }
        let late = format!("[{}]", TAG.replace("2026-01-02T00:00:00Z", "then"));
        let refused = tags(Forge::GitLab, late.as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed);
    }
}
