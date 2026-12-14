//! A repository's tags: listed, and read one at a time with what an
//! annotated tag says of itself.

use jiff::Timestamp;
use lunarlight_http::{Flow, Request, Response, Step, is_segment_value, status};
use serde::Deserialize;

use crate::answer::{at_any, checked, json};
use crate::api::{Forge, sized};
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::file::path_segments;
use crate::list::List;
use crate::repository::{Repository, segment};

/// A tag, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    name: String,
    commit: String,
    message: Option<String>,
    created: Option<Timestamp>,
}

impl Tag {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The sha of the commit it points at, through any tag object between.
    #[must_use]
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// What an annotated tag says, where it says more than white space: a
    /// lightweight tag says nothing, and GitHub's listing names no tag's
    /// message.
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// When an annotated tag was made, where the forge says: GitLab's
    /// `created_at`, and the date of its tagger where it is read one at a
    /// time from GitHub or Forgejo. A lightweight tag is a name for a
    /// commit, made at no time of its own.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// `message`, where it holds more than white space.
fn worded(message: Option<String>) -> Option<String> {
    message.filter(|message| !message.trim().is_empty())
}

/// A commit, as a tag of GitHub and Forgejo names it.
#[derive(Deserialize)]
struct HubCommit {
    sha: String,
}

/// A tag, as GitHub lists it.
#[derive(Deserialize)]
struct HubTag {
    name: String,
    commit: HubCommit,
}

/// A tag, as Forgejo lists it: its `id` is its tag object's, or the
/// commit's for a lightweight tag.
#[derive(Deserialize)]
struct JoTag {
    name: String,
    message: Option<String>,
    id: String,
    commit: HubCommit,
}

impl JoTag {
    /// Whether it is annotated: its id is a tag object's, not its commit's.
    fn annotated(&self) -> bool {
        self.id != self.commit.sha
    }

    fn read(self) -> Tag {
        let annotated = self.annotated();
        Tag {
            name: self.name,
            commit: self.commit.sha,
            // Forgejo writes a lightweight tag's commit's message as its own.
            message: worded(self.message.filter(|_| annotated)),
            created: None,
        }
    }
}

/// A commit, as a tag of GitLab names it.
#[derive(Deserialize)]
struct LabCommit {
    id: String,
}

/// A tag, as GitLab describes it.
#[derive(Deserialize)]
struct LabTag {
    name: String,
    message: Option<String>,
    created_at: Option<String>,
    commit: LabCommit,
}

impl LabTag {
    fn read(self) -> Result<Tag, Error> {
        Ok(Tag {
            name: self.name,
            commit: self.commit.id,
            message: worded(self.message),
            created: at_any(self.created_at.as_deref())?,
        })
    }
}

/// What a reference or a tag object points at, as GitHub and Forgejo name
/// it.
#[derive(Deserialize)]
struct Pointed {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

/// A reference, as GitHub's Git data API names it.
#[derive(Deserialize)]
struct Reference {
    object: Pointed,
}

/// Who made an annotated tag, and when.
#[derive(Deserialize)]
struct Tagger {
    date: Option<String>,
}

/// An annotated tag's object, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
struct TagObject {
    message: Option<String>,
    tagger: Option<Tagger>,
    object: Pointed,
}

/// What a commit is named in a reference and a tag object.
const COMMIT: &str = "commit";

/// What a tag object is named in a reference and a tag object.
const TAG: &str = "tag";

/// The tags one page of `forge`'s lists, and how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Tag>, usize), Error> {
    let read: Vec<Tag> = match forge {
        Forge::GitHub => json::<Vec<HubTag>>(body)?
            .into_iter()
            .map(|tag| Tag {
                name: tag.name,
                commit: tag.commit.sha,
                message: None,
                created: None,
            })
            .collect(),
        Forge::GitLab => json::<Vec<LabTag>>(body)?
            .into_iter()
            .map(LabTag::read)
            .collect::<Result<_, _>>()?,
        Forge::Forgejo => json::<Vec<JoTag>>(body)?
            .into_iter()
            .map(JoTag::read)
            .collect(),
    };
    let listed = read.len();
    Ok((read, listed))
}

/// Where a [`Tagging`] stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// The tag, or on GitHub its reference, is read.
    Named,
    /// A tag object is read, the `followed`th, the tag's message and date
    /// kept from the first, and on Forgejo the commit it points at, which
    /// its listing names.
    Object {
        followed: usize,
        kept: Option<Tag>,
    },
}

/// The flow that reads one tag: it, or nothing where there is none.
///
/// GitHub names a tag by its reference alone, which points at a commit
/// for a lightweight tag or at a tag object for an annotated one, whose
/// message and date are read from it, followed to the commit it points
/// at. Forgejo names the commit, and its tag object is read for its date.
#[derive(Debug)]
pub struct Tagging {
    repository: Repository,
    name: String,
    first: Request,
    stage: Stage,
}

impl Tagging {
    /// The request for the tag object `sha`.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where `sha` is not a full sha, which every tag
    /// object is named by.
    fn object(&self, sha: &str) -> Result<Request, Error> {
        if !full_sha(sha) {
            return Err(Error::new(Kind::Malformed));
        }
        Ok(self.repository.get(&format!("/git/tags/{sha}")))
    }

    /// What follows the tag object `object`, the `followed`th, where `kept`
    /// holds what an earlier one said.
    fn followed(
        &mut self,
        object: TagObject,
        followed: usize,
        kept: Option<Tag>,
    ) -> Result<Step<Option<Tag>>, Error> {
        let tag = kept.unwrap_or_else(|| Tag {
            name: self.name.clone(),
            commit: String::new(),
            message: worded(object.message),
            created: None,
        });
        let created = match object.tagger.and_then(|tagger| tagger.date) {
            Some(date) if followed == 1 => at_any(Some(&date))?,
            _ => tag.created,
        };
        let tag = Tag { created, ..tag };
        if !tag.commit.is_empty() {
            return Ok(Step::Done(Some(tag)));
        }
        match object.object.kind.as_str() {
            COMMIT => Ok(Step::Done(Some(Tag {
                commit: object.object.sha,
                ..tag
            }))),
            TAG if followed < self.repository.api().read_within().most_pages() => {
                let request = self.object(&object.object.sha)?;
                self.stage = Stage::Object {
                    followed: followed.saturating_add(1),
                    kept: Some(tag),
                };
                Ok(Step::Send(request))
            }
            _ => Err(Error::new(Kind::Malformed)),
        }
    }
}

impl Flow for Tagging {
    type Output = Option<Tag>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Named;
        self.first.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, or answers what is too long or not the
    /// tag; and [`Kind::Malformed`] where GitHub's reference points at what
    /// is neither a commit nor a tag object, or a tag object points at a
    /// tag object past as many as the most pages of a listing.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let stage = std::mem::replace(&mut self.stage, Stage::Named);
        if stage == Stage::Named && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        let body = checked(forge, &response)?;
        match (stage, forge) {
            (Stage::Object { followed, kept }, _) => {
                self.followed(json::<TagObject>(body)?, followed, kept)
            }
            (Stage::Named, Forge::GitLab) => Ok(Step::Done(Some(json::<LabTag>(body)?.read()?))),
            (Stage::Named, Forge::Forgejo) => {
                let listed = json::<JoTag>(body)?;
                if !listed.annotated() {
                    return Ok(Step::Done(Some(listed.read())));
                }
                let request = self.object(&listed.id)?;
                self.stage = Stage::Object {
                    followed: 1,
                    kept: Some(listed.read()),
                };
                Ok(Step::Send(request))
            }
            (Stage::Named, Forge::GitHub) => {
                let pointed = json::<Reference>(body)?.object;
                match pointed.kind.as_str() {
                    COMMIT => Ok(Step::Done(Some(Tag {
                        name: self.name.clone(),
                        commit: pointed.sha,
                        message: None,
                        created: None,
                    }))),
                    TAG => {
                        let request = self.object(&pointed.sha)?;
                        self.stage = Stage::Object {
                            followed: 1,
                            kept: None,
                        };
                        Ok(Step::Send(request))
                    }
                    _ => Err(Error::new(Kind::Malformed)),
                }
            }
        }
    }
}

/// `name`, a tag's, as the path of a URL, each of its names one segment.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty, longer than is read, or holds a
/// name that is empty, `.` or `..`.
fn reference_path(name: &str) -> Result<String, Error> {
    segment(name)?;
    if !name.split('/').all(is_segment_value) {
        return Err(Error::new(Kind::BadName));
    }
    Ok(path_segments(name))
}

impl Repository {
    /// The flow that lists the tags: GitHub as it orders them, by name,
    /// GitLab the last changed first, and Forgejo the newest first.
    #[must_use]
    pub fn tags(&self) -> List<Tag> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match forge {
            Forge::GitLab => format!("/repository/tags?per_page={size}"),
            Forge::GitHub | Forge::Forgejo => format!("/tags?{}={size}", sized(forge)),
        };
        List::new(self, &tail, page)
    }

    /// The flow that reads the tag `name`: it, or nothing where there is
    /// none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `name` is empty, longer than is read, or
    /// holds a name between its `/`s that is empty, `.` or `..`.
    pub fn tag(&self, name: &str) -> Result<Tagging, Error> {
        let tail = match self.forge() {
            Forge::GitHub => format!("/git/ref/tags/{}", reference_path(name)?),
            Forge::GitLab => format!("/repository/tags/{}", segment(name)?),
            Forge::Forgejo => format!("/tags/{}", reference_path(name)?),
        };
        Ok(Tagging {
            first: self.get(&tail),
            repository: self.clone(),
            name: name.to_owned(),
            stage: Stage::Named,
        })
    }
}

#[cfg(test)]
mod tests;
