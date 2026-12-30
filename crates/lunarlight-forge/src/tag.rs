//! A repository's tags: listed, and read one at a time with what an
//! annotated tag says of itself.
//!
//! A poll reads tags back weighed by their names alone: a tag is a name
//! for a commit, and the time it was made, or its commit committed, says
//! nothing of when it was pushed, as an old commit is tagged today. GitLab
//! is asked for the tags last changed first and Forgejo lists the newest
//! first, so a read stops at a page that holds a name the poll before
//! read; GitHub lists them by name, in no order a read can stop at, so its
//! listing is read whole at every poll, with no validators.

#[cfg(feature = "graphql")]
mod newest;

use jiff::Timestamp;
use lunarlight_http::{Flow, Request, Response, Stamped, Step, is_segment_value, status};
use serde::Deserialize;

use crate::answer::{at_any, checked, json, said};
use crate::api::{Forge, sized};
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::file::path_segments;
use crate::list::{List, Weighed};
use crate::repository::{Repository, segment};

/// What an object of git's is that is no commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ObjectKind {
    /// What a file holds.
    Blob,
    /// A directory.
    Tree,
    /// An annotated tag's object, which was not followed to what it points
    /// at.
    Tag,
}

impl ObjectKind {
    /// Every kind.
    pub const ALL: [Self; 3] = [Self::Blob, Self::Tree, Self::Tag];

    /// Its name, as git writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Blob => "blob",
            Self::Tree => "tree",
            Self::Tag => "tag",
        }
    }
}

/// What a tag points at, through each tag object between that was read.
/// Nearly every tag points at a commit, and git lets one point at any object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagTarget {
    /// The commit of this sha.
    Commit(String),
    /// Another object.
    Object {
        /// What it is.
        kind: ObjectKind,
        /// Its sha.
        id: String,
    },
    /// The object of this sha, where the forge does not say what it is: a
    /// listing of Forgejo names what an annotated tag points at and not its
    /// kind. [`Repository::complete_tag`] asks whether it is a commit.
    Unsaid(String),
}

impl TagTarget {
    /// The sha of the object, whatever it is.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Commit(id) | Self::Object { id, .. } | Self::Unsaid(id) => id,
        }
    }

    /// The object `id` of the kind git writes as `kind`, or none where it
    /// has no such kind.
    pub(crate) fn of(kind: &str, id: String) -> Option<Self> {
        if kind == COMMIT {
            return Some(Self::Commit(id));
        }
        let kind = ObjectKind::ALL.into_iter().find(|one| one.name() == kind)?;
        Some(Self::Object { kind, id })
    }
}

/// A tag, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub(crate) name: String,
    pub(crate) target: TagTarget,
    pub(crate) message: Option<String>,
    pub(crate) created: Option<Timestamp>,
    pub(crate) committed: Option<Timestamp>,
    pub(crate) object: Option<String>,
    pub(crate) unconfirmed: bool,
}

impl Tag {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it points at, through each tag object between that was read.
    #[must_use]
    pub const fn target(&self) -> &TagTarget {
        &self.target
    }

    /// The sha of the commit it points at, where the forge says that it is
    /// one, as [`target`](Self::target) says of any object.
    ///
    /// An annotated tag that Forgejo lists has none: its listing does not say
    /// what such a tag points at, which [`Repository::complete_tag`] asks. One
    /// of GitLab's is GitLab's word, as [`unconfirmed`](Self::unconfirmed)
    /// says.
    #[must_use]
    pub fn commit(&self) -> Option<&str> {
        match &self.target {
            TagTarget::Commit(sha) => Some(sha),
            TagTarget::Object { .. } | TagTarget::Unsaid(_) => None,
        }
    }

    /// Whether its commit is the forge's word alone, which may be wrong: so
    /// it is of an annotated tag of GitLab's.
    ///
    /// GitLab names the last commit of the default branch as the commit of a
    /// tag that reaches none, one of a blob or a tree, and its answer tells
    /// such a tag from one of that commit by nothing. Whoever builds or
    /// releases from the commit asks first, by
    /// [`Repository::confirm_tag`].
    #[must_use]
    pub const fn unconfirmed(&self) -> bool {
        self.unconfirmed
    }

    /// What an annotated tag says, where it says more than white space: a
    /// lightweight tag says nothing, and GitHub's listing names no tag's
    /// message.
    #[must_use]
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// When an annotated tag was made, where the forge says: GitLab's
    /// `created_at`, the date of its tagger in Forgejo's listing, and
    /// GitHub's where it is read one at a time. A lightweight tag is a name for a
    /// commit, made at no time of its own.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When the commit it points at was committed, where the forge says:
    /// GitLab names it in a listing and where one tag is read, Forgejo of a
    /// lightweight tag alone, and GitHub where a lightweight tag is read one
    /// at a time, its commit read for it. A tag pushed today may point at a commit of long ago.
    #[must_use]
    pub const fn committed(&self) -> Option<Timestamp> {
        self.committed
    }

    /// The sha of an annotated tag's object, the first where one points at
    /// another, where the forge names it: GitLab's `target` and Forgejo's
    /// `id`, and GitHub's reference where one tag is read. A lightweight
    /// tag has none, and GitHub's listing names none.
    #[must_use]
    pub fn object(&self) -> Option<&str> {
        self.object.as_deref()
    }
}

/// `message`, where it holds more than white space.
pub(crate) fn worded(message: Option<String>) -> Option<String> {
    message.filter(|message| !message.trim().is_empty())
}

/// A commit, as a tag of GitHub names it.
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

/// What a tag points at, as Forgejo names it: always as a commit, whatever
/// it is, and made when a lightweight tag's commit was committed, or an
/// annotated tag was tagged.
#[derive(Deserialize)]
struct JoCommit {
    sha: String,
    created: Option<String>,
}

/// A tag, as Forgejo lists it: its `id` is its tag object's, or the
/// commit's for a lightweight tag.
#[derive(Deserialize)]
struct JoTag {
    name: String,
    message: Option<String>,
    id: String,
    commit: JoCommit,
}

impl JoTag {
    /// Whether it is annotated: its id is a tag object's, not its commit's.
    fn annotated(&self) -> bool {
        self.id != self.commit.sha
    }

    fn read(self) -> Result<Tag, Error> {
        let at = at_any(self.commit.created.as_deref())?;
        if self.annotated() {
            return Ok(Tag {
                name: self.name,
                target: TagTarget::Unsaid(self.commit.sha),
                message: worded(self.message),
                created: at,
                committed: None,
                object: Some(self.id),
                unconfirmed: false,
            });
        }
        // Forgejo writes a lightweight tag's commit's message as its own.
        Ok(Tag {
            committed: at,
            ..Tag::named(self.name, TagTarget::Commit(self.commit.sha))
        })
    }
}

/// A commit, as a tag of GitLab names it, with when it was committed.
#[derive(Deserialize)]
struct LabCommit {
    id: String,
    committed_date: Option<String>,
}

/// A tag, as GitLab describes it: its `target` is its tag object's, or what
/// a lightweight tag points at, which is its commit.
///
/// Where a tag reaches no commit, GitLab names the last commit of the
/// default branch as its commit, or none in a repository without one. A
/// lightweight tag of that kind is told by its `target`, which is another
/// than the commit's while nobody tagged it. An annotated one is not, so its
/// commit is unconfirmed.
#[derive(Deserialize)]
struct LabTag {
    name: String,
    message: Option<String>,
    created_at: Option<String>,
    target: Option<String>,
    commit: Option<LabCommit>,
}

impl LabTag {
    fn read(self) -> Result<Tag, Error> {
        let message = worded(self.message);
        let created = at_any(self.created_at.as_deref())?;
        let named = self.commit.as_ref().map(|commit| &commit.id);
        let object = self.target.filter(|target| Some(target) != named);
        let tagged = message.is_some() || created.is_some();
        let (target, committed, object) = match (self.commit, object) {
            (Some(commit), object) if tagged || object.is_none() => {
                let committed = at_any(commit.committed_date.as_deref())?;
                (TagTarget::Commit(commit.id), committed, object)
            }
            (None, Some(id)) if tagged => {
                let kind = ObjectKind::Tag;
                let target = TagTarget::Object {
                    kind,
                    id: id.clone(),
                };
                (target, None, Some(id))
            }
            (_, Some(id)) => (TagTarget::Unsaid(id), None, None),
            (_, None) => return Err(Error::new(Kind::Malformed)),
        };
        Ok(Tag {
            name: self.name,
            message,
            created,
            committed,
            unconfirmed: object.is_some() && matches!(target, TagTarget::Commit(_)),
            target,
            object,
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

/// Who made an annotated tag, or committed a commit, and when.
#[derive(Deserialize)]
struct Tagger {
    date: Option<String>,
}

/// A commit, as GitHub's Git data API describes it.
#[derive(Deserialize)]
struct GitCommit {
    committer: Option<Tagger>,
}

/// An annotated tag's object, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
struct TagObject {
    message: Option<String>,
    tagger: Option<Tagger>,
    object: Pointed,
}

/// What git names a commit, as a reference and a tag object do.
const COMMIT: &str = "commit";

/// The tags one page of `forge`'s lists, each weighed by its name.
fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Tag>>, Error> {
    let read: Vec<Tag> = match forge {
        Forge::GitHub => json::<Vec<HubTag>>(body)?
            .into_iter()
            .map(|tag| Tag::named(tag.name, TagTarget::Commit(tag.commit.sha)))
            .collect(),
        Forge::GitLab => json::<Vec<LabTag>>(body)?
            .into_iter()
            .map(LabTag::read)
            .collect::<Result<_, _>>()?,
        Forge::Forgejo => json::<Vec<JoTag>>(body)?
            .into_iter()
            .map(JoTag::read)
            .collect::<Result<_, _>>()?,
    };
    Ok(read
        .into_iter()
        .map(|tag| (Stamped::new(tag.name.clone(), None), Some(tag)))
        .collect())
}

impl Tag {
    /// The tag `name` of `target`, where the forge says nothing more.
    const fn named(name: String, target: TagTarget) -> Self {
        Self {
            name,
            target,
            message: None,
            created: None,
            committed: None,
            object: None,
            unconfirmed: false,
        }
    }
}

/// Where a [`Tagging`] stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// The tag, or on GitHub its reference, is read.
    Named,
    /// A tag object is read, the `followed`th, the tag kept as the listing
    /// and the objects before it said: its message and date are the first's.
    Object { followed: usize, kept: Tag },
    /// On GitHub, the commit a lightweight tag points at is read for when
    /// it was committed.
    Commit(Tag),
    /// On GitLab, the commit an annotated tag's object reaches is read.
    Confirm(Tag),
}

/// The flow that reads one tag: it, or nothing where there is none.
///
/// GitHub names a tag by its reference alone, which points at a commit
/// for a lightweight tag, read from its Git data for when it was
/// committed, or at a tag object for an annotated one, whose message and
/// date are read from it, followed to what it points at. Forgejo names
/// what an annotated tag points at and not whether it is a commit, for
/// which its tag object is read.
///
/// A tag of a blob or a tree is found with it as its
/// [`target`](Tag::target). So is one of a tag object past as many as the
/// most pages of a listing, which [`Repository::complete_tag`] follows on.
#[derive(Debug)]
pub struct Tagging {
    repository: Repository,
    name: String,
    first: Request,
    /// Where it stands at the answer to `first`.
    begins: Stage,
    stage: Stage,
}

/// The request for the Git object `sha` of `repository`, of the kind
/// `kind`, as GitHub's Git data API names one: `tags` or `commits`.
///
/// # Errors
///
/// [`Kind::Malformed`] where `sha` is not a full sha, which every Git object
/// is named by.
fn git(repository: &Repository, kind: &str, sha: &str) -> Result<Request, Error> {
    if !full_sha(sha) {
        return Err(Error::new(Kind::Malformed));
    }
    Ok(repository.get(&format!("/git/{kind}/{sha}")))
}

/// What GitLab says of a commit that is not there, beside a `404`, which it
/// answers of a project it does not show too.
const NO_COMMIT: &str = "404 Commit Not Found";

/// `tag`, whose object reaches no commit, and GitLab does not say what.
fn reaching_none(mut tag: Tag) -> Tag {
    if let Some(id) = tag.object.clone() {
        let kind = ObjectKind::Tag;
        tag.target = TagTarget::Object { kind, id };
    }
    tag.committed = None;
    tag.unconfirmed = false;
    tag
}

/// What a reference or a tag object points at.
///
/// # Errors
///
/// [`Kind::Malformed`] where git has no such kind of object.
fn target(pointed: Pointed) -> Result<TagTarget, Error> {
    TagTarget::of(&pointed.kind, pointed.sha).ok_or_else(|| Error::new(Kind::Malformed))
}

impl Tagging {
    /// What follows the tag object `sha`, the `followed`th, asked for, the
    /// tag kept as `kept`.
    fn follow(
        &mut self,
        sha: &str,
        followed: usize,
        kept: Tag,
    ) -> Result<Step<Option<Tag>>, Error> {
        let request = git(&self.repository, "tags", sha)?;
        self.stage = Stage::Object { followed, kept };
        Ok(Step::Send(request))
    }

    /// What follows the tag object `object`, the `followed`th, where `kept`
    /// holds what the listing or an earlier object said: the first's
    /// message, where nothing before said one, and its tagger's date.
    fn followed(
        &mut self,
        object: TagObject,
        followed: usize,
        kept: Tag,
    ) -> Result<Step<Option<Tag>>, Error> {
        let first = followed == 1;
        let message = kept
            .message
            .or_else(|| worded(object.message).filter(|_| first));
        let created = match object.tagger.and_then(|tagger| tagger.date) {
            Some(date) if first => at_any(Some(&date))?,
            _ => kept.created,
        };
        let tag = Tag {
            target: target(object.object)?,
            message,
            created,
            ..kept
        };
        let most = self.repository.api().read_within().most_pages();
        match &tag.target {
            TagTarget::Object {
                kind: ObjectKind::Tag,
                id,
            } if followed < most => self.follow(&id.clone(), followed.saturating_add(1), tag),
            _ => Ok(Step::Done(Some(tag))),
        }
    }
}

impl Flow for Tagging {
    type Output = Option<Tag>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = self.begins.clone();
        self.first.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, or answers what is too long or not the
    /// tag; and [`Kind::Malformed`] where a reference or a tag object points
    /// at what git has no such kind of, or names a commit or a tag object to
    /// read by what is no full sha.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let stage = std::mem::replace(&mut self.stage, Stage::Named);
        if stage == Stage::Named && response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        if let (Stage::Object { kept, .. }, Forge::Forgejo, status::BAD_REQUEST) =
            (&stage, forge, response.status)
        {
            // Forgejo follows the object to its commit itself, and answers
            // so where there is none.
            return Ok(Step::Done(Some(kept.clone())));
        }
        if let Stage::Confirm(tag) = &stage
            && response.status == status::NOT_FOUND
            && said(&response).is_some_and(|said| said.as_str() == NO_COMMIT)
        {
            return Ok(Step::Done(Some(reaching_none(tag.clone()))));
        }
        let body = checked(forge, &response)?;
        match (stage, forge) {
            (Stage::Commit(tag), _) => {
                let date = json::<GitCommit>(body)?.committer.and_then(|by| by.date);
                let committed = at_any(date.as_deref())?;
                Ok(Step::Done(Some(Tag { committed, ..tag })))
            }
            (Stage::Confirm(tag), _) => {
                let commit: LabCommit = json(body)?;
                Ok(Step::Done(Some(Tag {
                    committed: at_any(commit.committed_date.as_deref())?,
                    target: TagTarget::Commit(commit.id),
                    unconfirmed: false,
                    ..tag
                })))
            }
            (Stage::Object { followed, kept }, _) => {
                self.followed(json::<TagObject>(body)?, followed, kept)
            }
            (Stage::Named, Forge::GitLab) => Ok(Step::Done(Some(json::<LabTag>(body)?.read()?))),
            (Stage::Named, Forge::Forgejo) => {
                let tag = json::<JoTag>(body)?.read()?;
                match tag.object.clone() {
                    Some(object) => self.follow(&object, 1, tag),
                    None => Ok(Step::Done(Some(tag))),
                }
            }
            (Stage::Named, Forge::GitHub) => {
                let pointed = target(json::<Reference>(body)?.object)?;
                let mut tag = Tag::named(self.name.clone(), pointed);
                match &tag.target {
                    TagTarget::Commit(sha) => {
                        let request = git(&self.repository, "commits", sha)?;
                        self.stage = Stage::Commit(tag);
                        Ok(Step::Send(request))
                    }
                    TagTarget::Object {
                        kind: ObjectKind::Tag,
                        id,
                    } => {
                        let object = id.clone();
                        tag.object = Some(object.clone());
                        self.follow(&object, 1, tag)
                    }
                    _ => Ok(Step::Done(Some(tag))),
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
    ///
    /// An annotated tag that Forgejo lists has no [`commit`](Tag::commit)
    /// until [`complete_tag`](Self::complete_tag) has asked, as the listing
    /// names what the tag points at and not what that is. GitLab names a
    /// commit for each, which of an annotated tag is
    /// [`unconfirmed`](Tag::unconfirmed).
    #[must_use]
    pub fn tags(&self) -> List<Tag> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match forge {
            Forge::GitLab => format!("/repository/tags?per_page={size}"),
            Forge::GitHub | Forge::Forgejo => format!("/tags?{}={size}", sized(forge)),
        };
        List::stamped(self, &tail, page)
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
            begins: Stage::Named,
            stage: Stage::Named,
        })
    }

    /// The flow that reads of `tag`, which a listing, a [`Batch`](crate::Batch)
    /// or an earlier reading named, what it does not say and the forge does,
    /// and finds the whole tag, asking for no more than that; or nothing where
    /// there is nothing more to ask.
    ///
    /// GitLab says all it says of a tag in its listing, and
    /// [`confirm_tag`](Self::confirm_tag) asks whether it is so. Forgejo's says all
    /// but whether an annotated tag points at a commit, which one request
    /// asks; where it answers that it reaches none, the tag is found as it
    /// was given. GitHub's listing says a name and a commit alone, so the
    /// tag is read as [`tag`](Self::tag) reads it, where a batch names the
    /// tag's object, which is then all that is read. A tag that points at a
    /// tag object is followed on from there.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] as [`tag`](Self::tag) says, and [`Kind::Malformed`]
    /// where the tag names an object by what is no full sha.
    pub fn complete_tag(&self, tag: &Tag) -> Result<Option<Tagging>, Error> {
        let forge = self.forge();
        let Some(object) = tag.object.as_deref() else {
            let bare = tag.commit().is_some() && tag.committed.is_none();
            return if forge == Forge::GitHub && bare {
                self.tag(&tag.name).map(Some)
            } else {
                Ok(None)
            };
        };
        let (sha, followed) = match &tag.target {
            _ if forge == Forge::GitLab => return Ok(None),
            TagTarget::Object {
                kind: ObjectKind::Tag,
                id,
            } if tag.created.is_some() => (id.as_str(), 2),
            TagTarget::Commit(_) | TagTarget::Object { .. } if tag.created.is_some() => {
                return Ok(None);
            }
            _ => (object, 1),
        };
        let begins = Stage::Object {
            followed,
            kept: tag.clone(),
        };
        Ok(Some(Tagging {
            first: git(self, "tags", sha)?,
            repository: self.clone(),
            name: tag.name.clone(),
            stage: begins.clone(),
            begins,
        }))
    }

    /// The flow that asks GitLab whether `tag`, an annotated one, reaches the
    /// commit it names, as [`Tag::unconfirmed`] says it may not, in one
    /// request; or nothing where the commit is no forge's word alone.
    ///
    /// It finds the tag with the commit its object reaches, or, where it
    /// reaches none, with that object as its target, as GitLab does not say
    /// what the object points at.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where the tag names its object by what is no full
    /// sha.
    pub fn confirm_tag(&self, tag: &Tag) -> Result<Option<Tagging>, Error> {
        let Some(object) = tag.object.as_deref().filter(|_| tag.unconfirmed) else {
            return Ok(None);
        };
        if !full_sha(object) {
            return Err(Error::new(Kind::Malformed));
        }
        let begins = Stage::Confirm(tag.clone());
        Ok(Some(Tagging {
            first: self.get(&format!("/repository/commits/{object}")),
            repository: self.clone(),
            name: tag.name.clone(),
            stage: begins.clone(),
            begins,
        }))
    }
}

#[cfg(test)]
mod tests;
