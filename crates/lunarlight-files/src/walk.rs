//! The files below a directory, listed a page at a time: how a listing is
//! asked for, what it answers, the cursor it goes on after, and what every
//! implementation holds a listing to.

use std::fmt;
use std::hash::{Hash, Hasher};

use lunarlight_encoding::{decode_hex_lower, encode_hex};

use crate::{Below, Entry, EntryKind, FilesError, Place};

/// The most bytes of a cursor that are read: a longer one is refused
/// unread. A cursor writes a path twice over, so this takes a path of some
/// 32 KiB.
pub const MOST_CURSOR_BYTES: usize = 64 * 1024;

/// What a cursor begins with: the form it is written in.
const FORM: &str = "w1";

/// What parts a cursor.
const PART: char = '.';

/// What parts a path, and ends the key of a directory.
const STEP: char = '/';

/// How a cursor names a listing that goes below the directories it meets.
const DEEP: &str = "d";

/// How a cursor names a listing of one directory alone.
const SHALLOW: &str = "s";

/// A rule of a caller's for the directories a walk does not go into, such
/// as every one whose name starts with a dot, which no list of names says.
///
/// It is named, and its name stands for it wherever a rule is compared or
/// summed, as no two closures can be: two rules of one name are taken for
/// the same one. So a program gives each of its rules a name of its own,
/// and one that comes to pass over others another name, or a cursor of the
/// walk before would go on in a walk that names other files.
///
/// ```
/// use lunarlight_files::{PassingRule, Walk};
///
/// let built = PassingRule::new("built", &|name| name == "dist" || name.ends_with(".egg-info"));
/// assert!(built.passes_over("app.egg-info"));
/// assert!(PassingRule::DOTTED.passes_over(".git"));
/// let walk = Walk::deep().passing_over(&["node_modules"]).passing_over_by(built);
/// assert_eq!(walk.passed_over_by(), Some(built));
/// ```
#[derive(Clone, Copy)]
pub struct PassingRule<'a> {
    name: &'a str,
    passes: &'a (dyn Fn(&str) -> bool + Sync),
}

impl<'a> PassingRule<'a> {
    /// Every directory whose name starts with a dot, as `.git`, `.venv` and
    /// `.idea` do.
    pub const DOTTED: PassingRule<'static> = PassingRule {
        name: "dotted",
        passes: &|name| name.starts_with('.'),
    };

    /// The rule `name`, which passes over each directory whose name, as it
    /// is written and without the path before it, `passes` answers `true`
    /// for. It answers the same for the same name however often it is asked,
    /// as each page of a listing asks it anew.
    #[must_use]
    pub const fn new(name: &'a str, passes: &'a (dyn Fn(&str) -> bool + Sync)) -> Self {
        Self { name, passes }
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'a str {
        self.name
    }

    /// Whether it passes over a directory named `name`.
    #[must_use]
    pub fn passes_over(self, name: &str) -> bool {
        (self.passes)(name)
    }
}

/// Its name, which is what is told of it.
impl fmt::Debug for PassingRule<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PassingRule").field(&self.name).finish()
    }
}

/// By name.
impl PartialEq for PassingRule<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for PassingRule<'_> {}

/// By name, as they are equal by it.
impl Hash for PassingRule<'_> {
    fn hash<S: Hasher>(&self, state: &mut S) {
        self.name.hash(state);
    }
}

/// How the files below a directory are listed: however deep or of that
/// directory alone, within which bounds, and past which directories.
///
/// A listing is a stranger's directory read into memory, so each of its
/// sizes has a bound, and what passes one is refused rather than cut
/// short: a listing cut short is one the caller takes for whole.
///
/// It borrows the names of the directories it passes over, and a rule for
/// them, so it stays a value that is copied, as every bound is: a walk of `node_modules`,
/// `vendor` and `.git` names them where they are written once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Walk<'a> {
    deep: bool,
    depth: usize,
    most: usize,
    page: usize,
    passed: &'a [&'a str],
    rule: Option<PassingRule<'a>>,
}

impl<'a> Walk<'a> {
    /// How many levels below the directory a listing goes, unless
    /// [`within_depth`](Self::within_depth) says otherwise.
    pub const DEPTH: usize = 32;

    /// How many files a listing names in all, unless
    /// [`at_most`](Self::at_most) says otherwise.
    pub const MOST: usize = 10_000;

    /// How many files one answer names, unless [`by`](Self::by) says
    /// otherwise.
    pub const PAGE: usize = 1_000;

    /// Every file below the directory, however deep, within
    /// [`DEPTH`](Self::DEPTH) levels.
    #[must_use]
    pub const fn deep() -> Self {
        Self {
            deep: true,
            depth: Self::DEPTH,
            most: Self::MOST,
            page: Self::PAGE,
            passed: &[],
            rule: None,
        }
    }

    /// The files of the directory itself, and none of a directory in it.
    #[must_use]
    pub const fn shallow() -> Self {
        Self {
            deep: false,
            ..Self::deep()
        }
    }

    /// The same, going at most `depth` levels below the directory: a file
    /// directly in it is one level below. A directory that lies `depth`
    /// levels below is refused as
    /// [`FilesErrorKind::TooDeep`](crate::FilesErrorKind::TooDeep),
    /// whatever it holds. No listing goes fewer than one level, and one
    /// of the directory alone goes one whatever is said here.
    #[must_use]
    pub const fn within_depth(self, depth: usize) -> Self {
        let depth = if depth == 0 { 1 } else { depth };
        Self { depth, ..self }
    }

    /// The same, naming at most `most` files in all, counted over every
    /// page: the answer that would name one more is refused as
    /// [`FilesErrorKind::TooLarge`](crate::FilesErrorKind::TooLarge). An
    /// implementation that reads a directory at a time reads at most
    /// twice as many names for one answer, those of directories among
    /// them, and refuses a tree that holds more the same way.
    #[must_use]
    pub const fn at_most(self, most: usize) -> Self {
        Self { most, ..self }
    }

    /// The same, naming at most `page` files an answer, and at least one.
    #[must_use]
    pub const fn by(self, page: usize) -> Self {
        let page = if page == 0 { 1 } else { page };
        Self { page, ..self }
    }

    /// The same, passing over every directory below the one listed whose
    /// name is one of `names`: it is not gone into, none of its files is
    /// named, and it is refused as too deep by no bound, so a walk of a
    /// project passes over its `node_modules` and its `.git` however much
    /// they hold. A name is held to a directory's as it is written, byte
    /// for byte, and a file of that name is named as any other. The
    /// directory listed is gone into whatever its name.
    ///
    /// The names are part of the listing: a cursor is taken only by a
    /// walk that passes over the same ones, in any order.
    #[must_use]
    pub const fn passing_over(self, names: &'a [&'a str]) -> Self {
        Self {
            passed: names,
            ..self
        }
    }

    /// The same, passing over every directory below the one listed that
    /// `rule` passes over, beside those it [names](Self::passing_over), and
    /// by the same terms: for what no list of names says, as every directory
    /// that starts with a dot, which [`PassingRule::DOTTED`] is.
    ///
    /// The rule is part of the listing by its name: a cursor is taken only
    /// by a walk with a rule of the same one.
    #[must_use]
    pub const fn passing_over_by(self, rule: PassingRule<'a>) -> Self {
        Self {
            rule: Some(rule),
            ..self
        }
    }

    /// The names of the directories it passes over, as they were given.
    #[must_use]
    pub const fn passed_over(self) -> &'a [&'a str] {
        self.passed
    }

    /// The rule it passes over directories by, where it has one.
    #[must_use]
    pub const fn passed_over_by(self) -> Option<PassingRule<'a>> {
        self.rule
    }

    /// The same bounds over every directory, with no name and no rule it
    /// passes over one by: what is handed to a thread that outlives what
    /// those borrow, and is told them anew there.
    #[must_use]
    pub const fn passing_over_none(self) -> Walk<'static> {
        Walk {
            deep: self.deep,
            depth: self.depth,
            most: self.most,
            page: self.page,
            passed: &[],
            rule: None,
        }
    }

    /// Whether it passes over a directory named `name`.
    fn passes_over(self, name: &str) -> bool {
        self.passed.contains(&name) || self.rule.is_some_and(|rule| rule.passes_over(name))
    }

    /// Whether it goes below the directories it meets.
    #[must_use]
    pub const fn is_deep(self) -> bool {
        self.deep
    }

    /// How many levels below the directory it goes: one where it lists the
    /// directory alone.
    #[must_use]
    pub const fn depth(self) -> usize {
        if self.deep { self.depth } else { 1 }
    }

    /// How many files it names in all.
    #[must_use]
    pub const fn most(self) -> usize {
        self.most
    }

    /// How many files one answer names.
    #[must_use]
    pub const fn page(self) -> usize {
        self.page
    }
}

/// A file a listing found: its path from the implementation's root, and
/// what it is.
///
/// The path is a [`Below`], so it is read, written or removed as it is. A
/// name no path can hold, as one with a `\` in it, is a file the port
/// reaches by no call, and no listing names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Found {
    path: Below,
    kind: EntryKind,
}

impl Found {
    /// What stands at `path`, which is `kind`.
    #[must_use]
    pub const fn new(path: Below, kind: EntryKind) -> Self {
        Self { path, kind }
    }

    /// Its path, from the implementation's root.
    #[must_use]
    pub const fn path(&self) -> &Below {
        &self.path
    }

    /// Its path, taken.
    #[must_use]
    pub fn into_path(self) -> Below {
        self.path
    }

    /// What it is: a plain file, or [`EntryKind::Other`] for a link, a pipe
    /// or a device, which is named and never followed or opened. A
    /// directory is the way to a file and is not named.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.kind
    }
}

/// Where a listing goes on: text an implementation made, which says
/// nothing to its caller.
///
/// It holds the kind of implementation that made it, whether the listing
/// goes deep, how many files the pages before it named, the path it goes
/// on after, and what the implementation pinned the listing to, as a
/// branch's files pin the commit they are read at: nothing of that is a
/// secret, and it holds no other thing. So it may be handed to a stranger
/// and taken back.
///
/// What is taken back is a stranger's text. An implementation reads it
/// within [`MOST_CURSOR_BYTES`], and refuses as
/// [`FilesErrorKind::BadCursor`](crate::FilesErrorKind::BadCursor) one of
/// another kind of implementation, of a listing of another depth, of
/// another directory or of another root, and one whose text is not
/// exactly as it was written. The path in it is held to what every path
/// is held to.
///
/// It ends in a sum of its text, of the directory that is listed, of
/// what the implementation names its root by: a bucket, a directory of
/// the host, a branch, and of the names of the directories the walk
/// passes over and of its rule for them. None of those is written in it, so a cursor is taken
/// only where it was made, and shows nothing of where that is but a sum
/// a guess can be held against.
///
/// The sum tells a cursor that was cut, retyped or carried elsewhere from
/// one that was made here. It is no seal: whoever knows the form and the
/// root can write a cursor. What they gain is a place in a listing they
/// could ask for from its start, and the count of files named before it,
/// which bounds their own listing and no other. Where the implementation
/// pins its listings they choose the pin too, so they list any state it
/// still holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Cursor(String);

impl Cursor {
    /// The cursor of a listing that has named nothing yet: its start.
    #[must_use]
    pub const fn start() -> Self {
        Self(String::new())
    }

    /// The cursor `text` writes, as a caller was handed it back. It is
    /// read by the implementation it is given to.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Whether it is the start of a listing.
    #[must_use]
    pub fn is_start(&self) -> bool {
        self.0.is_empty()
    }

    /// Its text: what a caller hands on and takes back.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One page of a listing: the files it found, in the order of the bytes of
/// their paths, and where the listing goes on.
///
/// The order is that of the whole paths as text, so `a.txt` is before
/// `a/b`, as `.` is before `/`: the order a store of objects names its
/// keys in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walked {
    found: Vec<Found>,
    next: Option<Cursor>,
}

impl Walked {
    /// The page that names `found` and goes on after `next`, or ends where
    /// there is none.
    #[must_use]
    pub const fn new(found: Vec<Found>, next: Option<Cursor>) -> Self {
        Self { found, next }
    }

    /// The files of this page. A page that goes on may name none.
    #[must_use]
    pub fn found(&self) -> &[Found] {
        &self.found
    }

    /// The cursor the next page is asked for with; nothing where this page
    /// is the last.
    #[must_use]
    pub const fn next(&self) -> Option<&Cursor> {
        self.next.as_ref()
    }

    /// The files of this page and the cursor of the next, taken.
    #[must_use]
    pub fn into_parts(self) -> (Vec<Found>, Option<Cursor>) {
        (self.found, self.next)
    }
}

/// A sum of `bytes` that changes with any of them: FNV-1a, in 64 bits. It
/// tells a text that was cut or retyped, and keeps nothing secret.
fn summed(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What an entry sorts by among those of its directory, so that the files
/// of a walk come in the order of their whole paths: a directory by its
/// name and the `/` every path below it goes on with.
fn keyed(entry: &Entry) -> String {
    match entry.kind() {
        EntryKind::Directory => format!("{}{STEP}", entry.name()),
        _ => entry.name().to_owned(),
    }
}

/// One page of a listing as an implementation fills it: what it was asked
/// to go on after, the files offered to it in order, and the bounds they
/// are held to.
///
/// Every implementation lists through one of these, so each holds a
/// listing to the same rules. It reads the cursor, passes over what the
/// pages before named, leaves out a name no path holds, counts the files
/// over every page, and writes the cursor of the next.
///
/// An implementation that has every name at hand gives them to
/// [`cut`](Self::cut). One that reads a directory at a time walks with a
/// [`Descent`]. One whose store names its keys in order offers each with
/// [`offer`](Self::offer) and [`enter`](Self::enter), and ends the page
/// with [`paused`](Self::paused) or [`ended`](Self::ended).
#[derive(Debug)]
pub struct Listing<'a> {
    adapter: &'static str,
    root: String,
    directory: Place<'a>,
    walk: Walk<'a>,
    count: usize,
    after: Option<String>,
    pinned_to: String,
    found: Vec<Found>,
}

impl<'a> Listing<'a> {
    /// The page of the listing of `directory`, read as `walk` says, that
    /// goes on after `after`, by the kind of implementation `adapter`
    /// names: a word of lower-case letters, digits and `-` that no other
    /// kind of implementation names itself by.
    ///
    /// `root` is what the implementation tells its root from every other
    /// by: a bucket and where it is, a directory of the host, a
    /// repository and a branch. It is written in no cursor, and a cursor
    /// is taken only by a listing of the same root, so it holds no secret
    /// that a sum of it would give a guess away of.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::BadCursor`](crate::FilesErrorKind::BadCursor)
    /// where `after` is not the start and not a cursor a listing of
    /// `directory` below `root` by this kind of implementation, as deep
    /// as `walk` goes, gave.
    pub fn resumed(
        adapter: &'static str,
        root: &str,
        directory: Place<'a>,
        walk: Walk<'a>,
        after: &Cursor,
    ) -> Result<Self, FilesError> {
        let mut listing = Self {
            adapter,
            root: root.to_owned(),
            directory,
            walk,
            count: 0,
            after: None,
            pinned_to: String::new(),
            found: Vec::new(),
        };
        if !after.is_start() {
            let read = listing.opened(after.as_str());
            let (count, place, pin) = read.ok_or_else(|| FilesError::bad_cursor(directory))?;
            listing.count = count;
            listing.after = Some(place);
            listing.pinned_to = pin;
        }
        Ok(listing)
    }

    /// What the listing is pinned to, as the cursor it goes on after
    /// said: nothing at the start, and where the pages before pinned it to
    /// nothing. It is a stranger's text, which the implementation holds
    /// to what it pins a listing to before it asks anything by it.
    #[must_use]
    pub fn pin(&self) -> Option<&str> {
        Some(self.pinned_to.as_str()).filter(|pin| !pin.is_empty())
    }

    /// The same listing, pinned to `pin`: what every page of it is read
    /// at, as a commit is, written in the cursor of each page so the next
    /// reads the same. It is no secret. A page not pinned anew keeps the
    /// pin of the cursor it goes on after.
    #[must_use]
    pub fn pinned(mut self, pin: &str) -> Self {
        pin.clone_into(&mut self.pinned_to);
        self
    }

    /// The directory that is listed.
    #[must_use]
    pub const fn directory(&self) -> Place<'a> {
        self.directory
    }

    /// How it is listed.
    #[must_use]
    pub const fn walk(&self) -> Walk<'a> {
        self.walk
    }

    /// What every path below the directory begins with: nothing for the
    /// root, and the directory's path and a `/` otherwise.
    #[must_use]
    pub fn prefix(&self) -> String {
        match self.directory {
            Place::Root => String::new(),
            Place::Below(below) => format!("{below}{STEP}"),
        }
    }

    /// The path the page goes on after, from the root, as the cursor
    /// named it: the last file the pages before named. Nothing at the
    /// start.
    #[must_use]
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }

    /// How many levels below the directory listed `below` lies: nothing
    /// where it is not below it, as the directory itself is not.
    fn level(&self, below: &Below) -> Option<usize> {
        let above = self.directory.segments();
        let rest = below.segments().strip_prefix(above)?;
        Some(rest.len()).filter(|level| *level > 0)
    }

    /// Whether `below` lies in a directory the walk passes over, below
    /// the one listed: one on the way to it, or `below` itself where it
    /// is a directory, as `directory` says.
    fn passes(&self, below: &Below, directory: bool) -> bool {
        let way = if directory {
            below.segments()
        } else {
            below.parents()
        };
        let listed = self.directory.segments().len();
        way.iter()
            .skip(listed)
            .any(|step| self.walk.passes_over(step))
    }

    /// Offers the page what stands at `path`, a path from the root, which
    /// is `kind` and no directory. Paths are offered in the order of their
    /// bytes, and answered whether the page takes more: `false` once it is
    /// full, and `path` is then not on it.
    ///
    /// A path the pages before named is passed over, and so is one that is
    /// no [`Below`] as it is written, or is not below the directory
    /// listed. One that lies deeper than a listing of the directory alone
    /// goes is passed over too, and so is one in a directory the walk
    /// passes over, however deep.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::TooDeep`](crate::FilesErrorKind::TooDeep) where
    /// `path` lies deeper than a deep listing goes, and
    /// [`FilesErrorKind::TooLarge`](crate::FilesErrorKind::TooLarge) where
    /// it is one file more than the listing names in all.
    pub fn offer(&mut self, path: &str, kind: EntryKind) -> Result<bool, FilesError> {
        if self.after.as_deref().is_some_and(|after| path <= after) {
            return Ok(true);
        }
        let Some(below) = Below::new(path).ok().filter(|read| read.as_str() == path) else {
            return Ok(true);
        };
        let Some(level) = self.level(&below) else {
            return Ok(true);
        };
        if self.passes(&below, false) {
            return Ok(true);
        }
        if level > self.walk.depth() {
            if self.walk.is_deep() {
                return Err(FilesError::too_deep(&below, self.walk.depth()));
            }
            return Ok(true);
        }
        if self.found.len() >= self.walk.page() {
            return Ok(false);
        }
        if self.count >= self.walk.most() {
            return Err(FilesError::too_many(self.directory, self.walk.most()));
        }
        // A count of files in memory, which no sum of reaches `usize::MAX`.
        self.count = self.count.saturating_add(1);
        self.found.push(Found::new(below, kind));
        Ok(true)
    }

    /// The directory at `path`, a path from the root, where a deep listing
    /// goes below it: nothing where every path below it was named by the
    /// pages before, its path is no [`Below`] as it is written, it is not
    /// below the directory listed, or the walk passes over it or one it is
    /// in.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::TooDeep`](crate::FilesErrorKind::TooDeep) where
    /// the directory lies as many levels below the one listed as the
    /// listing goes.
    pub fn enter(&self, path: &str) -> Result<Option<Below>, FilesError> {
        let key = format!("{path}{STEP}");
        // Every path below it begins with its key, so where what the place
        // the listing goes on after begins with, as long as the key, sorts
        // after the key, each of them was named already.
        let passed = |after: &str| after.bytes().take(key.len()).gt(key.bytes());
        if self.after.as_deref().is_some_and(passed) {
            return Ok(None);
        }
        let Some(below) = Below::new(path).ok().filter(|read| read.as_str() == path) else {
            return Ok(None);
        };
        let Some(level) = self.level(&below) else {
            return Ok(None);
        };
        if self.passes(&below, true) {
            return Ok(None);
        }
        if level >= self.walk.depth() {
            return Err(FilesError::too_deep(&below, self.walk.depth()));
        }
        Ok(Some(below))
    }

    /// The page as the last of its listing.
    #[must_use]
    pub fn ended(self) -> Walked {
        Walked::new(self.found, None)
    }

    /// Whether no file is on the page yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// The page as one its listing goes on after: after the last file on
    /// it. A page with no file on it has nowhere to go on from, and is the
    /// last.
    #[must_use]
    pub fn paused(self) -> Walked {
        let last = self.found.last().map(|last| last.path().as_str());
        let next = last.map(|place| self.sealed(self.count, place, &self.pinned_to));
        Walked::new(self.found, next)
    }

    /// The page of a listing whose every name is at hand: `entries` are
    /// the files and the directories below the directory listed, each
    /// named by its path from the root, in any order. One that is not
    /// below it is passed over.
    ///
    /// # Errors
    ///
    /// As [`offer`](Self::offer) and [`enter`](Self::enter) refuse, each
    /// in the place its path sorts at.
    pub fn cut(mut self, mut entries: Vec<Entry>) -> Result<Walked, FilesError> {
        entries.sort_by_cached_key(keyed);
        for entry in entries {
            if entry.kind() == EntryKind::Directory {
                if self.walk.is_deep() {
                    self.enter(entry.name())?;
                }
            } else if !self.offer(entry.name(), entry.kind())? {
                return Ok(self.paused());
            }
        }
        Ok(self.ended())
    }

    /// The cursor of a listing that has named `count` files, goes on
    /// after `place` and is pinned to `pin`.
    fn sealed(&self, count: usize, place: &str, pin: &str) -> Cursor {
        let depth = if self.walk.is_deep() { DEEP } else { SHALLOW };
        let adapter = self.adapter;
        let (place, pin) = (encode_hex(place.as_bytes()), encode_hex(pin.as_bytes()));
        let text =
            format!("{FORM}{PART}{adapter}{PART}{depth}{PART}{count}{PART}{place}{PART}{pin}");
        let sum = summed(&self.bound(&text));
        Cursor(format!("{text}{PART}{sum:016x}"))
    }

    /// What the sum of a cursor is of: its `text`, the root, the
    /// directory listed and each name the walk passes over, in the order
    /// of their bytes and each once, parted from the next by a NUL, which
    /// neither the text nor a path holds; and last, where it has a rule, the
    /// rule's name after a `/`, which no directory's name holds, so that no
    /// name reads as a rule. So a cursor carried to another
    /// root, another directory or a walk that passes over other names has
    /// another sum than the one it ends in, and one of a walk that passes
    /// over none sums what it would were there no names at all.
    fn bound(&self, text: &str) -> Vec<u8> {
        let directory = match self.directory {
            Place::Root => "",
            Place::Below(below) => below.as_str(),
        };
        let mut passed = self.walk.passed_over().to_vec();
        passed.sort_unstable();
        passed.dedup();
        let rule = self.walk.rule.map(|rule| format!("{STEP}{}", rule.name()));
        let parts: Vec<&str> = [text, self.root.as_str(), directory]
            .into_iter()
            .chain(passed)
            .chain(rule.as_deref())
            .collect();
        parts.join("\0").into_bytes()
    }

    /// The count, the place and the pin the cursor `text` names, where it
    /// is one this listing gave: exactly the text that is written for
    /// them.
    fn opened(&self, text: &str) -> Option<(usize, String, String)> {
        if text.len() > MOST_CURSOR_BYTES {
            return None;
        }
        let mut parts = text.split(PART).skip(3);
        let count: usize = parts.next()?.parse().ok()?;
        let place = String::from_utf8(decode_hex_lower(parts.next()?)?).ok()?;
        let pin = String::from_utf8(decode_hex_lower(parts.next()?)?).ok()?;
        let written = self.sealed(count, &place, &pin);
        (written.as_str() == text && self.reaches(&place)).then_some((count, place, pin))
    }

    /// Whether `place` is one the listing goes on after: a path as it is
    /// kept, below the directory listed and no deeper than the listing
    /// goes.
    fn reaches(&self, place: &str) -> bool {
        let Ok(below) = Below::new(place) else {
            return false;
        };
        let within = |level: usize| level <= self.walk.depth();
        below.as_str() == place && self.level(&below).is_some_and(within)
    }
}

/// A directory a [`Descent`] asks to have listed.
#[derive(Debug)]
pub struct Asked {
    below: Option<Below>,
    prefix: String,
    top: bool,
}

impl Asked {
    /// The directory: the root, or one below it.
    #[must_use]
    pub fn place(&self) -> Place<'_> {
        Place::from(self.below.as_ref())
    }
}

/// The directories of a walk that are open: what each path in one begins
/// with, and its entries not yet met.
#[derive(Debug)]
struct Open {
    prefix: String,
    entries: std::vec::IntoIter<Entry>,
}

/// A walk below a directory by an implementation that reads one directory
/// at a time, as [`Files::list`](crate::Files::list) answers one: which
/// directory to list next, and what the page holds once none is left.
///
/// It reads nothing itself. The implementation lists each directory
/// [`wanted`](Self::wanted) asks for and hands the answer to
/// [`listed`](Self::listed), until `wanted` asks for none; then
/// [`finish`](Self::finish) is the page. Each directory is taken in turn
/// only once the one before is answered, so the loop ends.
///
/// The directories are gone into in the order of their keys, so the files
/// come in the order of their whole paths, and one whose every path the
/// pages before named is never listed. A listing of the directory alone
/// asks for that one directory.
///
/// How many names it reads in one call is bounded: twice as many as the
/// files the listing names in all, the names of directories and of the
/// files the pages before named among them. So a tree within the bound on
/// its files is read whole where it has no more directories than that,
/// and one of directories without end is refused.
/// [`room`](Self::room) is what is left of it.
#[derive(Debug)]
pub struct Descent<'a> {
    listing: Listing<'a>,
    open: Vec<Open>,
    asked: Option<Asked>,
    read: usize,
    absent: bool,
    full: bool,
}

impl<'a> Descent<'a> {
    /// The walk that fills `listing`, which asks first for the directory
    /// listed.
    #[must_use]
    pub fn new(listing: Listing<'a>) -> Self {
        let below = match listing.directory() {
            Place::Root => None,
            Place::Below(below) => Some(below.clone()),
        };
        let asked = Asked {
            below,
            prefix: listing.prefix(),
            top: true,
        };
        Self {
            listing,
            open: Vec::new(),
            asked: Some(asked),
            read: 0,
            absent: false,
            full: false,
        }
    }

    /// The directory to list next, once: nothing where the walk is done,
    /// or the directory asked for before was not answered.
    pub fn wanted(&mut self) -> Option<Asked> {
        self.asked.take()
    }

    /// How many names the next directory may hold: what the walk may still
    /// read in this call.
    #[must_use]
    pub const fn room(&self) -> usize {
        let names = self.listing.walk.most().saturating_mul(2);
        names.saturating_sub(self.read)
    }

    /// Takes what the directory `asked` for holds: its names and what
    /// stands at each, or nothing where it is not there. The directory
    /// listed that is not there is no listing at all, and one below it
    /// that is not there, taken away since it was named, holds nothing.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::TooLarge`](crate::FilesErrorKind::TooLarge) where
    /// it holds more names than there is [`room`](Self::room) for, and as
    /// [`Listing::offer`] and [`Listing::enter`] refuse.
    pub fn listed(&mut self, asked: Asked, entries: Option<Vec<Entry>>) -> Result<(), FilesError> {
        let Some(mut entries) = entries else {
            if asked.top {
                self.absent = true;
            }
            return self.advance();
        };
        if entries.len() > self.room() {
            let most = self.listing.walk.most();
            return Err(FilesError::too_many(self.listing.directory, most));
        }
        // A count of names in memory, which no sum of reaches `usize::MAX`.
        self.read = self.read.saturating_add(entries.len());
        // No path reaches a name that is no text, and what is shown of it may
        // be another file's name. It was read, and so is counted.
        entries.retain(Entry::is_text);
        entries.sort_by_cached_key(keyed);
        self.open.push(Open {
            prefix: asked.prefix,
            entries: entries.into_iter(),
        });
        self.advance()
    }

    /// The next entry of the deepest open directory that has one, with
    /// what its path begins with. A directory with none left is closed.
    fn upcoming(&mut self) -> Option<(String, Entry)> {
        while let Some(mut open) = self.open.pop() {
            if let Some(entry) = open.entries.next() {
                let prefix = open.prefix.clone();
                self.open.push(open);
                return Some((prefix, entry));
            }
        }
        None
    }

    /// Goes on through the open directories until one is to be listed, the
    /// page is full, or none is left.
    fn advance(&mut self) -> Result<(), FilesError> {
        while let Some((prefix, entry)) = self.upcoming() {
            let path = format!("{prefix}{}", entry.name());
            if entry.kind() != EntryKind::Directory {
                if !self.listing.offer(&path, entry.kind())? {
                    self.full = true;
                    return Ok(());
                }
            } else if self.listing.walk.is_deep()
                && let Some(below) = self.listing.enter(&path)?
            {
                self.asked = Some(Asked {
                    below: Some(below),
                    prefix: format!("{path}{STEP}"),
                    top: false,
                });
                return Ok(());
            }
        }
        Ok(())
    }

    /// The page, once [`wanted`](Self::wanted) asks for no directory: nothing
    /// where the directory listed is not there.
    #[must_use]
    pub fn finish(self) -> Option<Walked> {
        if self.absent {
            return None;
        }
        Some(if self.full {
            self.listing.paused()
        } else {
            self.listing.ended()
        })
    }
}

#[cfg(test)]
mod tests;
