//! What every implementation of files below a directory does.

use lunarlight_files::{Below, Files, FilesError, FilesErrorKind, Kept};

use super::{Failure, ensure};

crate::suite! {
    /// What every [`Files`] does: it reads a file back whole as it was
    /// written, answers nothing for one that is not there, refuses a file
    /// larger than a read's bound rather than cutting it short, replaces a
    /// file whole, makes a directory on the way only where the write says
    /// so, takes a file away and leaves its directory, and holds a file and
    /// a directory apart: neither stands in for the other.
    ///
    /// What the port cannot make, a link or a directory that is somebody
    /// else's, it cannot ask about either: an implementation's own tests
    /// hold it to those.
    ///
    /// Each case keeps to paths under `lunarlight-conformance/<case>`, and
    /// takes away first a file a run before left where one would be in its
    /// way, so a directory that outlives the run is run again as it is. Every write is [`Kept::PRIVATE`], which asks
    /// nothing of whose the directories above the root are.
    pub fn files_conformance<F: Files>:
        a_file_never_written_is_absent,
        a_file_is_read_back_as_it_was_written,
        a_read_takes_at_most_its_bound,
        a_write_replaces_a_file_whole,
        a_removed_file_is_gone_and_its_directory_stays,
        a_directory_is_made_on_the_way_only_where_the_write_says_so,
        a_file_on_the_way_is_no_directory,
        a_directory_is_no_file,
}

/// Contents no text holds, so an implementation that keeps them as text
/// fails.
const CONTENTS: [u8; 6] = [0, 0xff, b'\n', 0x80, b'\r', 0];

/// The path `rest` below the directory of the case `name`.
fn path(name: &str, rest: &str) -> Result<Below, Failure> {
    Ok(Below::new(&format!(
        "lunarlight-conformance/{name}/{rest}"
    ))?)
}

/// Takes away any file at `paths`, which a run before left.
async fn cleared<F: Files>(files: &F, paths: &[&Below]) -> Result<(), FilesError> {
    for at in paths {
        files.remove(at).await?;
    }
    Ok(())
}

/// Whether `answer` is a refusal for `reason`.
fn refused<T>(answer: &Result<T, FilesError>, reason: FilesErrorKind) -> bool {
    matches!(answer, Err(error) if error.reason() == reason)
}

/// Writes `contents` at `at`, making the directories on the way.
async fn written<F: Files>(files: &F, at: &Below, contents: &[u8]) -> Result<(), FilesError> {
    files.write(at, contents.to_vec(), Kept::PRIVATE).await
}

/// What `at` holds, read with a bound it fits in.
async fn held<F: Files>(files: &F, at: &Below) -> Result<Option<Vec<u8>>, FilesError> {
    files.read(at, 1 << 16).await
}

async fn a_file_never_written_is_absent<F: Files>(files: &F) -> Result<(), Failure> {
    let absent = path("absent", "absent")?;
    let unmade = path("absent", "never-made/absent")?;
    cleared(files, &[&absent]).await?;
    ensure(
        held(files, &absent).await?.is_none(),
        "a file that was never written was read",
    )?;
    ensure(
        held(files, &unmade).await?.is_none(),
        "a file in a directory that is not there was read",
    )?;
    ensure(
        !files.remove(&absent).await?,
        "a file that was never written was taken away",
    )?;
    ensure(
        !files.remove(&unmade).await?,
        "a file in a directory that is not there was taken away",
    )
}

async fn a_file_is_read_back_as_it_was_written<F: Files>(files: &F) -> Result<(), Failure> {
    let paths = [
        path("read-back", "kept")?,
        path("read-back", "deep/er/kept")?,
    ];
    for at in &paths {
        for contents in [&CONTENTS[..], b""] {
            written(files, at, contents).await?;
            ensure(
                held(files, at).await?.as_deref() == Some(contents),
                "a file holds other bytes than it was written with",
            )?;
        }
    }
    Ok(())
}

/// A file cut short at the bound is a file the caller takes for whole, and
/// one read past it is memory a stranger's file can take.
async fn a_read_takes_at_most_its_bound<F: Files>(files: &F) -> Result<(), Failure> {
    let at = path("bounded", "kept")?;
    written(files, &at, &CONTENTS).await?;
    let fits = u64::try_from(CONTENTS.len())?;
    ensure(
        files.read(&at, fits).await?.as_deref() == Some(&CONTENTS[..]),
        "a file as large as the bound was not read",
    )?;
    ensure(
        refused(
            &files.read(&at, fits.saturating_sub(1)).await,
            FilesErrorKind::TooLarge,
        ),
        "a file larger than the bound was not refused as too large",
    )?;
    ensure(
        refused(&files.read(&at, 0).await, FilesErrorKind::TooLarge),
        "a file was read with a bound of nothing",
    )?;
    written(files, &at, b"").await?;
    ensure(
        files.read(&at, 0).await?.as_deref() == Some(&[][..]),
        "an empty file was not read with a bound of nothing",
    )
}

/// A file written over a longer one in place keeps the longer one's end.
async fn a_write_replaces_a_file_whole<F: Files>(files: &F) -> Result<(), Failure> {
    let at = path("replaced", "kept")?;
    written(files, &at, b"the first and longer").await?;
    written(files, &at, b"second").await?;
    ensure(
        held(files, &at).await?.as_deref() == Some(b"second"),
        "a file holds other bytes than the write that replaced it",
    )
}

async fn a_removed_file_is_gone_and_its_directory_stays<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("removed", "directory/kept")?;
    let beside = path("removed", "directory/beside")?;
    cleared(files, &[&beside]).await?;
    written(files, &at, &CONTENTS).await?;
    ensure(files.remove(&at).await?, "a file there was not taken away")?;
    ensure(
        held(files, &at).await?.is_none(),
        "a file taken away was read",
    )?;
    ensure(!files.remove(&at).await?, "a file was taken away twice")?;
    files
        .write(&beside, CONTENTS.to_vec(), Kept::PRIVATE.making(false))
        .await
        .map_err(|_| Failure::new("the directory of a file taken away went with it"))?;
    Ok(())
}

async fn a_directory_is_made_on_the_way_only_where_the_write_says_so<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let unmade = path("made", "never-made/kept")?;
    let made = path("made", "made/deep/kept")?;
    let beside = path("made", "made/deep/beside")?;
    cleared(files, &[&beside]).await?;
    let unmaking = Kept::PRIVATE.making(false);
    ensure(
        refused(
            &files.write(&unmade, CONTENTS.to_vec(), unmaking).await,
            FilesErrorKind::Absent,
        ),
        "a write that makes no directory was not refused as absent where one is missing",
    )?;
    ensure(
        held(files, &unmade).await?.is_none(),
        "a write that was refused was kept",
    )?;
    written(files, &made, &CONTENTS).await?;
    ensure(
        held(files, &made).await?.as_deref() == Some(&CONTENTS[..]),
        "a write that makes its directories was not read back",
    )?;
    files
        .write(&beside, CONTENTS.to_vec(), unmaking)
        .await
        .map_err(|_| Failure::new("a write that makes no directory was refused where each is"))?;
    Ok(())
}

/// A file taken for a directory is a way to a name the file system holds
/// elsewhere, or a write that lands nowhere.
async fn a_file_on_the_way_is_no_directory<F: Files>(files: &F) -> Result<(), Failure> {
    let file = path("file-on-the-way", "file")?;
    let through = path("file-on-the-way", "file/below")?;
    written(files, &file, &CONTENTS).await?;
    ensure(
        refused(&held(files, &through).await, FilesErrorKind::Escaped),
        "a read through a file was not refused as escaped",
    )?;
    ensure(
        refused(
            &written(files, &through, &CONTENTS).await,
            FilesErrorKind::Escaped,
        ),
        "a write through a file was not refused as escaped",
    )?;
    ensure(
        refused(&files.remove(&through).await, FilesErrorKind::Escaped),
        "a removal through a file was not refused as escaped",
    )?;
    ensure(
        held(files, &file).await?.as_deref() == Some(&CONTENTS[..]),
        "a file on the way does not hold what it was written with",
    )
}

async fn a_directory_is_no_file<F: Files>(files: &F) -> Result<(), Failure> {
    let inside = path("directory", "directory/inside")?;
    let directory = path("directory", "directory")?;
    written(files, &inside, &CONTENTS).await?;
    ensure(
        refused(&held(files, &directory).await, FilesErrorKind::Escaped),
        "a read of a directory was not refused as escaped",
    )?;
    ensure(
        refused(
            &written(files, &directory, &CONTENTS).await,
            FilesErrorKind::Refused,
        ),
        "a write in place of a directory was not refused",
    )?;
    ensure(
        refused(&files.remove(&directory).await, FilesErrorKind::Refused),
        "a removal of a directory was not refused",
    )?;
    ensure(
        held(files, &inside).await?.as_deref() == Some(&CONTENTS[..]),
        "a file in a directory something was refused at does not hold what it was written with",
    )
}

#[cfg(test)]
mod tests;
