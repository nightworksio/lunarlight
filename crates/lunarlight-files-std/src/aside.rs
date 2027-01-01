//! What an archive holds, made under a hidden directory as it is read, until
//! all of it was: what is refused on the way leaves nothing at its place.
//!
//! The directory is in the deepest one on the way to the place that was
//! there, so everything in it goes to its place by a rename. What is missing
//! of that way is made in it too, so an archive unpacked into a directory that
//! was not there is put there in one step.

use std::collections::BTreeMap;
use std::fs::{File, FileTimes};
use std::io::Write as _;
use std::time::SystemTime;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Place};
use lunarlight_tar::{EntryKind, Head};

use crate::hidden::unhidden;
use crate::unpack::{Modes, NoTextNames, PassedOver, SEPARATORS, Unpack, UnpackError, Unpacked};
use crate::{ATTEMPTS, Directory, failed, platform, unready};

/// The most rights an owner has, which a directory that is filled gives its
/// own until it is.
pub(crate) const OWNERS: u32 = 0o700;

/// The bits of a mode that say who reads, writes and runs: the set-user,
/// set-group and sticky bits are taken from no archive.
#[cfg(unix)]
const PERMISSIONS: u32 = 0o777;

/// What a directory is given once all it holds is in it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Restored {
    /// Its permission bits.
    #[cfg(unix)]
    pub(crate) mode: Option<u32>,
    /// Its owner and its group.
    #[cfg(unix)]
    pub(crate) owner: Option<(u32, u32)>,
    /// When it was last changed.
    pub(crate) modified: Option<SystemTime>,
}

/// How what was made is put in its place.
///
/// A path in it is that of the archive below the hidden directory, by its
/// bytes, its segments parted by `/`.
#[derive(Debug)]
pub(crate) struct Plan {
    /// Whether a file goes over one that stands at its name.
    pub(crate) replaces: bool,
    /// What the directories on the way are held to.
    #[cfg(unix)]
    pub(crate) kept: lunarlight_files::Kept,
    pub(crate) directories: BTreeMap<Vec<u8>, Restored>,
    /// The name each that is no text is to have, by the directory it is in and
    /// the name it was made under.
    #[cfg(unix)]
    pub(crate) names: BTreeMap<(Vec<u8>, String), Vec<u8>>,
}

/// Why something was not put in its place.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Misplaced {
    /// Its name and those of the directories it is in, the innermost first, as
    /// they are shown.
    pub(crate) at: Vec<String>,
    /// The refusal, or nothing where something stands there.
    pub(crate) why: Option<(FilesErrorKind, String)>,
}

impl Misplaced {
    /// What stands at the name is left as it is.
    pub(crate) const fn taken() -> Self {
        Self {
            at: Vec::new(),
            why: None,
        }
    }

    /// Refused for `kind`, the platform saying `detail`.
    pub(crate) fn refused(kind: FilesErrorKind, detail: impl Into<String>) -> Self {
        Self {
            at: Vec::new(),
            why: Some((kind, detail.into())),
        }
    }

    /// The same, of what is in the directory `name`, or of `name` itself.
    pub(crate) fn under(mut self, name: impl Into<String>) -> Self {
        self.at.push(name.into());
        self
    }
}

impl From<FilesError> for Misplaced {
    fn from(error: FilesError) -> Self {
        Self::refused(error.reason(), error.detail())
    }
}

/// `path` with the segment `name` after it.
pub(crate) fn joined(path: &[u8], name: &[u8]) -> Vec<u8> {
    if path.is_empty() {
        return name.to_vec();
    }
    [path, name].join(&b'/')
}

/// A file that is being written.
struct Filling {
    file: File,
    /// Where it goes.
    place: Below,
    #[cfg(unix)]
    owner: Option<(u32, u32)>,
    modified: Option<SystemTime>,
}

/// Where an entry goes.
struct Way {
    /// Its place, as it is told and refused by.
    place: Below,
    /// Where it stands until then.
    aside: Below,
    /// The path of it below the hidden directory.
    path: Vec<u8>,
}

/// An archive's entries, aside until all of them are there.
pub(crate) struct Aside {
    directory: Directory,
    how: Unpack,
    /// The segments of the place it is unpacked into, and how many of them
    /// were there.
    into: Vec<String>,
    stood: usize,
    /// The hidden directory, once there is anything to put in it.
    at: Option<Below>,
    filling: Option<Filling>,
    directories: BTreeMap<Vec<u8>, Restored>,
    /// The name each that is no text was made under, by the directory it is in
    /// and its bytes.
    names: BTreeMap<(Vec<u8>, Vec<u8>), String>,
    unpacked: Unpacked,
}

impl Drop for Aside {
    fn drop(&mut self) {
        self.given_up();
    }
}

/// The path of `segments`, which were checked as they were read.
fn path_of(segments: &[String]) -> Result<Below, UnpackError> {
    Below::with(&segments.join("/"), SEPARATORS).map_err(|error| {
        UnpackError::Files(FilesError::at(FilesErrorKind::Refused, Place::Root, error))
    })
}

/// `error` said of `place`, which is not where it was met.
fn said(error: &FilesError, place: &Below) -> UnpackError {
    UnpackError::Files(FilesError::new(error.reason(), place, error.detail()))
}

/// `segment` as text that is as long, each byte that is none a `_`: what the
/// rules of a name are asked of.
fn stand_in(segment: &[u8]) -> String {
    let mut text = String::with_capacity(segment.len());
    for chunk in segment.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| '_'));
    }
    text
}

/// `number` as a platform counts people and groups. Its largest says that an
/// owner is left as it is, and is nobody's.
fn person(number: u64) -> Option<u32> {
    u32::try_from(number)
        .ok()
        .filter(|number| *number < u32::MAX)
}

impl Aside {
    /// Nothing yet, for an archive unpacked into `into` below `directory`.
    pub(crate) fn new(directory: &Directory, into: Place<'_>, how: Unpack) -> Self {
        Self {
            directory: directory.clone(),
            how,
            into: into.segments().to_vec(),
            stood: 0,
            at: None,
            filling: None,
            directories: BTreeMap::new(),
            names: BTreeMap::new(),
            unpacked: Unpacked::default(),
        }
    }

    /// Takes away all that was made.
    pub(crate) fn given_up(&mut self) {
        // Closed first: Windows takes no file away that is open.
        self.filling = None;
        if let Some(at) = self.at.take() {
            // Nobody is left to tell: a sweep takes away what this cannot.
            let _ = platform::aside::take_tree(&self.directory, &at);
        }
    }

    /// The hidden directory, made where it is not there yet.
    fn hidden(&mut self) -> Result<Below, UnpackError> {
        if let Some(at) = &self.at {
            return Ok(at.clone());
        }
        let mut stood = self.into.len();
        while let Some(here) = self.into.get(..stood).filter(|here| !here.is_empty()) {
            if self.directory.exists_blocking(&path_of(here)?)? {
                break;
            }
            stood = stood.saturating_sub(1);
        }
        let above = self.into.get(..stood).unwrap_or_default();
        // Nobody else reads what is not in its place yet.
        let kept = self
            .how
            .keeps()
            .with_directory_mode(OWNERS)
            .narrowed_by_umask(false);
        for _ in 0..=ATTEMPTS {
            let mut way = above.to_vec();
            way.push(self.directory.staging("unpacked"));
            let at = path_of(&way)?;
            if platform::aside::make_directory(&self.directory, &at, kept)? {
                self.stood = stood;
                self.at = Some(at.clone());
                return Ok(at);
            }
        }
        Err(UnpackError::Files(FilesError::at(
            FilesErrorKind::Refused,
            Place::Root,
            "every hidden name is taken",
        )))
    }

    /// Where the entry whose path has `left` goes, once the leading segments
    /// are left out, held to the names that are asked for. `shown` is its path
    /// as the archive names it.
    fn way(&mut self, left: &[&[u8]], shown: &str) -> Result<Way, UnpackError> {
        let name = |segments: &[String]| {
            Below::with(&segments.join("/"), self.how.reading()).map_err(|error| {
                UnpackError::Name {
                    path: shown.to_owned(),
                    error,
                }
            })
        };
        let mut segments = self.into.clone();
        segments.extend(left.iter().map(|segment| stand_in(segment)));
        let held = name(&segments)?;
        unhidden(&held)?;
        // Told with what is no text shown as that, where such a path is one.
        let mut told = self.into.clone();
        told.extend(
            left.iter()
                .map(|segment| String::from_utf8_lossy(segment).into_owned()),
        );
        let place = name(&told).unwrap_or(held);

        let mut way = self.hidden()?.segments().to_vec();
        let mut path = Vec::new();
        for segment in self.into.get(self.stood..).unwrap_or_default() {
            path = joined(&path, segment.as_bytes());
            way.push(segment.clone());
        }
        for segment in left {
            way.push(match str::from_utf8(segment) {
                Ok(text) => text.to_owned(),
                Err(_) => {
                    let named = (path.clone(), segment.to_vec());
                    let made = || self.directory.staging("no-text");
                    self.names.entry(named).or_insert_with(made).clone()
                }
            });
            path = joined(&path, segment);
        }
        Ok(Way {
            place,
            aside: path_of(&way)?,
            path,
        })
    }

    /// Holds that the directory `way` is in is there, or was made by the
    /// archive, where none is to be made for it.
    fn held_above(&self, way: &Way) -> Result<(), UnpackError> {
        let above = way.place.parents();
        if self.how.kept.makes() || above.is_empty() {
            return Ok(());
        }
        let made = path_of(way.aside.parents())?;
        if self.directory.exists_blocking(&path_of(above)?)?
            || self.directory.exists_blocking(&made)?
        {
            return Ok(());
        }
        Err(UnpackError::Files(failed(
            FilesErrorKind::Absent,
            &way.place,
            "the directory it is in is not there, and none is to be made",
        )))
    }

    /// Makes the entry `head` is of, once the one before it is whole. What it
    /// holds follows, by [`bytes`](Self::bytes).
    pub(crate) fn entry(&mut self, head: &Head) -> Result<(), UnpackError> {
        self.filled()?;
        let kind = head.kind();
        let made = matches!(kind, EntryKind::File | EntryKind::Directory);
        let shown = String::from_utf8_lossy(head.path_bytes()).into_owned();
        if !made && !self.how.passes {
            return Err(UnpackError::Other { path: shown, kind });
        }
        let segments = head.path_bytes().split(|byte| *byte == b'/');
        let left: Vec<&[u8]> = segments.skip(self.how.strips).collect();
        if left.is_empty() && kind == EntryKind::Directory {
            return Ok(());
        }
        let text = left.iter().all(|segment| str::from_utf8(segment).is_ok());
        let passed = !text && self.how.no_text == NoTextNames::PassedOver;
        if left.is_empty() || !made || passed {
            let path = head.path_bytes().to_vec();
            self.unpacked.passed_over.push(PassedOver { path, kind });
            return Ok(());
        }
        if !text && !cfg!(unix) {
            return Err(UnpackError::NoText { path: shown });
        }
        let way = self.way(&left, &shown)?;
        self.held_above(&way)?;
        let refused = |detail: &str| {
            let error = failed(FilesErrorKind::Refused, &way.place, detail);
            UnpackError::Files(error)
        };
        let owner = match head.owner().filter(|_| self.how.restores.owners) {
            None => None,
            Some(owner) => Some(
                person(owner.user)
                    .zip(person(owner.group))
                    .ok_or_else(|| refused("its owner is none this platform has"))?,
            ),
        };
        let modified = match head.modified().filter(|_| self.how.restores.times) {
            None => None,
            Some(time) => Some(
                SystemTime::try_from(time)
                    .map_err(|_| refused("its time is none this platform has"))?,
            ),
        };
        // Nobody is given anything where there are no people to give it to.
        #[cfg(not(unix))]
        let _ = owner;
        if kind == EntryKind::File {
            let file = self.made(&way, head.mode())?;
            self.filling = Some(Filling {
                file,
                place: way.place.clone(),
                #[cfg(unix)]
                owner,
                modified,
            });
        } else {
            let kept = self.how.directory(head.mode() | OWNERS);
            platform::aside::make_directory(&self.directory, &way.aside, kept)
                .map_err(|error| said(&error, &way.place))?;
            self.directories.insert(
                way.path.clone(),
                Restored {
                    #[cfg(unix)]
                    mode: (self.how.modes == Modes::Permissions)
                        .then_some(head.mode() & PERMISSIONS),
                    #[cfg(unix)]
                    owner,
                    modified,
                },
            );
        }
        if !text {
            let into = self.into.iter().map(String::as_bytes);
            let whole: Vec<&[u8]> = into.chain(left).collect();
            self.unpacked.no_text.push(whole.join(&b'/'));
        } else if kind == EntryKind::File {
            self.unpacked.files.push(way.place);
        } else {
            self.unpacked.directories.push(way.place);
        }
        Ok(())
    }

    /// The file of `way`, made new, over the one the archive named there
    /// before where files are replaced.
    fn made(&self, way: &Way, mode: u32) -> Result<File, UnpackError> {
        let kept = self.how.file(mode);
        let open = || platform::aside::create_open(&self.directory, &way.aside, kept);
        let mut file = open().map_err(|error| said(&error, &way.place))?;
        if file.is_none() && self.how.replaces {
            platform::aside::remove(&self.directory, &way.aside)
                .map_err(|error| said(&error, &way.place))?;
            file = open().map_err(|error| said(&error, &way.place))?;
        }
        file.ok_or_else(|| UnpackError::Taken(way.place.clone()))
    }

    /// Writes the next `bytes` of the file that was made last.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> Result<(), UnpackError> {
        let Some(filling) = &mut self.filling else {
            return Ok(());
        };
        let written = filling.file.write_all(bytes);
        written.map_err(|error| UnpackError::Files(unready(&filling.place, error)))
    }

    /// Ends the file that was made last: its owner, its time, and all of it on
    /// the disk, each by its own handle.
    fn filled(&mut self) -> Result<(), UnpackError> {
        let Some(filling) = self.filling.take() else {
            return Ok(());
        };
        let Filling {
            file,
            place,
            #[cfg(unix)]
            owner,
            modified,
        } = filling;
        let refused = |error| UnpackError::Files(unready(&place, error));
        #[cfg(unix)]
        let file = match owner {
            Some(owner) => platform::aside::give(file, owner).map_err(refused)?,
            None => file,
        };
        if let Some(modified) = modified {
            file.set_times(FileTimes::new().set_modified(modified))
                .map_err(refused)?;
        }
        file.sync_all().map_err(refused)
    }

    /// Puts all of it in its place, and answers what that is.
    pub(crate) fn placed(mut self) -> Result<Unpacked, UnpackError> {
        self.filled()?;
        let Some(at) = self.at.clone() else {
            return Ok(std::mem::take(&mut self.unpacked));
        };
        if self.how.restores.times {
            // A sweep tells what is being made by how new the newest of it is,
            // and every time in it is about to be an old one.
            self.touched(&at)?;
        }
        let plan = Plan {
            replaces: self.how.replaces,
            #[cfg(unix)]
            kept: self.how.keeps(),
            directories: std::mem::take(&mut self.directories),
            #[cfg(unix)]
            names: std::mem::take(&mut self.names)
                .into_iter()
                .map(|((within, name), made)| ((within, made), name))
                .collect(),
        };
        let above = self.into.get(..self.stood).unwrap_or_default();
        let above = if above.is_empty() {
            None
        } else {
            Some(path_of(above)?)
        };
        let put = platform::aside::put(&self.directory, &at, Place::from(above.as_ref()), &plan);
        match put {
            Ok(None) => {
                self.at = None;
                Ok(std::mem::take(&mut self.unpacked))
            }
            Ok(Some(detail)) => {
                // It is in its place, and stays there.
                self.at = None;
                Err(UnpackError::Files(FilesError::at(
                    FilesErrorKind::Unflushed,
                    Place::from(above.as_ref()),
                    format_args!("a directory was not flushed: {detail}"),
                )))
            }
            Err(misplaced) => Err(self.misplaced(misplaced)),
        }
    }

    /// Has the hidden directory `at` changed a moment ago.
    fn touched(&self, at: &Below) -> Result<(), UnpackError> {
        let mut way = at.segments().to_vec();
        way.push(self.directory.staging("touched"));
        let way = path_of(&way)?;
        platform::aside::make_directory(&self.directory, &way, self.how.keeps())?;
        platform::aside::take_tree(&self.directory, &way)?;
        Ok(())
    }

    /// `misplaced`, said of the place of what it is of.
    fn misplaced(&self, misplaced: Misplaced) -> UnpackError {
        let mut segments = self.into.get(..self.stood).unwrap_or_default().to_vec();
        segments.extend(misplaced.at.into_iter().rev());
        let place = path_of(&segments).ok();
        match (misplaced.why, place) {
            (None, Some(place)) => UnpackError::Taken(place),
            (why, place) => {
                let (kind, detail) = why.unwrap_or((
                    FilesErrorKind::Refused,
                    "something stands at its name".to_owned(),
                ));
                UnpackError::Files(FilesError::at(kind, Place::from(place.as_ref()), detail))
            }
        }
    }
}

#[cfg(test)]
mod tests;
