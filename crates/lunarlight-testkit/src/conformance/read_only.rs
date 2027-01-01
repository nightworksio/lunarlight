//! What every implementation of files that only reads does.

use lunarlight_files::{
    Below, Cursor, Entry, EntryKind, Files, FilesError, FilesErrorKind, Kept, PassingRule, Place,
    Walk,
};

use super::{Failure, ensure};

/// What a store that only reads holds before
/// [`read_only_files_conformance`] is run over it: each file by its path
/// below the root, and its contents. The caller puts them there by whatever
/// writes what the store reads, as the suite cannot.
pub const READ_ONLY_FILES: [(&str, &[u8]); 4] = [
    ("lunarlight-conformance/read-only/.state/x", b"dotted"),
    (
        "lunarlight-conformance/read-only/a",
        &[0, 0xff, b'\n', 0x80],
    ),
    ("lunarlight-conformance/read-only/b/c", b"deeper"),
    ("lunarlight-conformance/read-only/empty", b""),
];

/// The directory [`READ_ONLY_FILES`] are below.
const BELOW: &str = "lunarlight-conformance/read-only";

crate::suite! {
    /// What every [`Files`] that only reads does, over a store that holds
    /// [`READ_ONLY_FILES`] and nothing else below their directory: it reads
    /// each file whole and within a bound, one below a directory whose name
    /// starts with a dot among them; answers nothing for what is not there;
    /// tells what stands at a path; lists and walks as
    /// [`files_conformance`](super::files_conformance) asks; and refuses
    /// every call that changes something as
    /// [`FilesErrorKind::Unsupported`], whatever stands at the path, with
    /// nothing changed.
    ///
    /// An implementation with no listing, no walk or no time of a change
    /// refuses the call as [`FilesErrorKind::Unsupported`] and passes.
    pub fn read_only_files_conformance<F: Files>:
        each_file_is_read_whole_and_within_its_bound,
        what_stands_at_a_path_is_told,
        a_directory_is_listed_and_walked,
        every_change_is_refused_and_changes_nothing,
}

/// The path `rest` below the directory the files are in.
fn path(rest: &str) -> Result<Below, Failure> {
    Ok(Below::new(&format!("{BELOW}/{rest}"))?)
}

/// Whether `answer` is a refusal for `reason`.
fn refused<T>(answer: &Result<T, FilesError>, reason: FilesErrorKind) -> bool {
    matches!(answer, Err(error) if error.reason() == reason)
}

async fn each_file_is_read_whole_and_within_its_bound<F: Files>(files: &F) -> Result<(), Failure> {
    for (named, contents) in READ_ONLY_FILES {
        let at = Below::new(named)?;
        let length = u64::try_from(contents.len()).unwrap_or(u64::MAX);
        ensure(
            files.read(&at, length).await?.as_deref() == Some(contents),
            "a file was not read whole as it is",
        )?;
        if let Some(less) = length.checked_sub(1) {
            ensure(
                refused(&files.read(&at, less).await, FilesErrorKind::TooLarge),
                "a file larger than the bound was not refused as too large",
            )?;
        }
    }
    for absent in ["absent", "absent/deeper"] {
        ensure(
            files.read(&path(absent)?, 16).await?.is_none(),
            "a file that is not there was read",
        )?;
    }
    ensure(
        refused(&files.read(&path("b")?, 16).await, FilesErrorKind::Escaped),
        "a directory was not refused as no file",
    )
}

async fn what_stands_at_a_path_is_told<F: Files>(files: &F) -> Result<(), Failure> {
    for there in ["a", "b", "b/c", ".state", ".state/x"] {
        let at = path(there)?;
        ensure(files.exists(&at).await?, "what stands at a path was denied")?;
        let changed = files.modified(&at).await;
        ensure(
            refused(&changed, FilesErrorKind::Unsupported) || changed?.is_some(),
            "no time was told of what stands at a path",
        )?;
    }
    for absent in ["absent", "absent/deeper"] {
        let at = path(absent)?;
        ensure(
            !files.exists(&at).await?,
            "something was said to stand where nothing does",
        )?;
        let changed = files.modified(&at).await;
        ensure(
            refused(&changed, FilesErrorKind::Unsupported) || changed?.is_none(),
            "a time was told of what is not there",
        )?;
    }
    Ok(())
}

/// The paths a walk of `directory` as `walk` names, page after page, or
/// nothing where the implementation walks nothing.
async fn walked<F: Files>(
    files: &F,
    directory: &Below,
    walk: Walk<'_>,
) -> Result<Option<Vec<String>>, Failure> {
    let (mut after, mut found) = (Cursor::start(), Vec::new());
    // One more page than there are files to name.
    for _ in 0..=READ_ONLY_FILES.len() {
        let page = files.walk(Place::Below(directory), walk, &after).await;
        if refused(&page, FilesErrorKind::Unsupported) {
            return Ok(None);
        }
        let Some(page) = page? else {
            return Err(Failure::new("a directory that is there was not walked"));
        };
        found.extend(page.found().iter().map(|one| one.path().to_string()));
        match page.next() {
            Some(next) => after = next.clone(),
            None => return Ok(Some(found)),
        }
    }
    Err(Failure::new("a walk did not end"))
}

async fn a_directory_is_listed_and_walked<F: Files>(files: &F) -> Result<(), Failure> {
    let root = Below::new(BELOW)?;
    let listed = files.list(Place::Below(&root), 4).await;
    if !refused(&listed, FilesErrorKind::Unsupported) {
        let named = [
            Entry::new(".state", EntryKind::Directory),
            Entry::new("a", EntryKind::File),
            Entry::new("b", EntryKind::Directory),
            Entry::new("empty", EntryKind::File),
        ];
        ensure(
            listed?.as_deref() == Some(&named[..]),
            "a listing did not name what the directory holds, in order",
        )?;
        let fewer = files.list(Place::Below(&root), 3).await;
        ensure(
            refused(&fewer, FilesErrorKind::TooLarge),
            "a listing named more than its bound",
        )?;
        ensure(
            files
                .list(Place::Below(&path("absent")?), 4)
                .await?
                .is_none(),
            "a directory that is not there was listed",
        )?;
    }
    let dotted = path(".state")?;
    let passing = Walk::deep().passing_over_by(PassingRule::DOTTED);
    let all: Vec<&str> = READ_ONLY_FILES.iter().map(|(named, _)| *named).collect();
    for (directory, walk, named) in [
        (&root, Walk::deep().by(1), all.as_slice()),
        (&root, passing, all.get(1..).unwrap_or_default()),
        // The directory that is walked is gone into whatever its name.
        (&dotted, passing, all.get(..1).unwrap_or_default()),
    ] {
        if let Some(found) = walked(files, directory, walk).await? {
            ensure(
                found == named,
                "a walk did not name the files below the directory, in order",
            )?;
        }
    }
    Ok(())
}

async fn every_change_is_refused_and_changes_nothing<F: Files>(files: &F) -> Result<(), Failure> {
    let fresh = path("fresh")?;
    for at in [
        path("a")?,
        path("b")?,
        path("absent")?,
        path("absent/deeper")?,
    ] {
        let contents = || b"changed".to_vec();
        let refusals = [
            (
                "write",
                files.write(&at, contents(), Kept::PRIVATE).await.err(),
            ),
            (
                "create",
                files.create(&at, contents(), Kept::PRIVATE).await.err(),
            ),
            ("remove", files.remove(&at).await.err()),
            (
                "rename",
                files.rename(&at, &fresh, Kept::PRIVATE).await.err(),
            ),
            (
                "make_directory",
                files.make_directory(&at, Kept::PRIVATE).await.err(),
            ),
            ("remove_directory", files.remove_directory(&at).await.err()),
        ];
        for (call, refusal) in refusals {
            if refusal.map(|error| error.reason()) != Some(FilesErrorKind::Unsupported) {
                return Err(Failure::new(format!(
                    "`{call}` was not refused as unsupported by files that only read"
                )));
            }
        }
    }
    for absent in [fresh, path("absent")?] {
        ensure(
            !files.exists(&absent).await?,
            "a change that was refused made something",
        )?;
    }
    each_file_is_read_whole_and_within_its_bound(files).await
}

#[cfg(test)]
mod tests;
