//! What every implementation that reads a file a piece at a time does.

use lunarlight_files::{
    Below, DynOpened, Files, FilesError, FilesErrorKind, Kept, OpenedFiles, Version,
};

use super::{Failure, ensure};

crate::suite! {
    /// What every [`OpenedFiles`] does, asked beside the [`Files`] it is: a
    /// file opened says how long it is and which version, and its pieces, each
    /// no longer than was asked, are the file. One written in its place is
    /// never read as the rest of it: the old version is read on, or the read
    /// is refused as changed. What is no file is refused as a read refuses it.
    ///
    /// The cases keep to paths under `lunarlight-conformance/opened-<case>`, as
    /// those of [`files_conformance`](super::files_conformance) keep to theirs.
    pub fn opened_conformance<F: Files + OpenedFiles>:
        a_file_opened_is_read_whole_in_its_pieces,
        a_file_opened_is_read_from_any_byte_and_not_past_its_end,
        a_file_opened_tells_its_version_by_a_strong_tag,
        a_file_replaced_as_it_is_read_is_never_joined_with_the_new_one,
        what_is_not_there_is_not_opened_and_a_directory_is_refused,
}

/// The path `rest` below the directory of the case `name`.
fn path(name: &str, rest: &str) -> Result<Below, Failure> {
    Ok(Below::new(&format!(
        "lunarlight-conformance/opened-{name}/{rest}"
    ))?)
}

/// `length` bytes no two neighbours of which are alike.
fn bytes(length: u8) -> Vec<u8> {
    (0..length).collect()
}

/// The file at `at`, holding `contents`, opened.
async fn opened<F: Files + OpenedFiles>(
    files: &F,
    at: &Below,
    contents: Vec<u8>,
) -> Result<Box<dyn DynOpened>, Failure> {
    files.write(at, contents, Kept::PRIVATE).await?;
    let opened = files.open(at).await?;
    opened.ok_or_else(|| Failure::new("a file that is there was not opened"))
}

/// What is left of `file` from the byte `first`, read by `most` at a time, as
/// far as a file of 256 bytes goes.
async fn rest(file: &mut dyn DynOpened, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
    let mut read = Vec::new();
    for _ in 0..=256 {
        let after = u64::try_from(read.len()).unwrap_or(u64::MAX);
        let piece = file.read_boxed(first.saturating_add(after), most).await?;
        if piece.is_empty() {
            break;
        }
        read.extend(piece);
    }
    Ok(read)
}

async fn a_file_opened_is_read_whole_in_its_pieces<F: Files + OpenedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("whole", "deep/file")?;
    for contents in [bytes(200), bytes(1), Vec::new()] {
        let mut file = opened(files, &at, contents.clone()).await?;
        for most in [1, 7, 1000] {
            let first = file.read_boxed(0, most).await?;
            let first = u64::try_from(first.len()).unwrap_or(u64::MAX);
            ensure(first <= most, "more was read than was asked for")?;
            ensure(
                rest(file.as_mut(), 0, most).await? == contents,
                "the pieces of a file are not the file",
            )?;
        }
    }
    Ok(())
}

async fn a_file_opened_is_read_from_any_byte_and_not_past_its_end<F: Files + OpenedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let whole = bytes(50);
    let mut file = opened(files, &path("any", "file")?, whole.clone()).await?;
    for first in [49_u8, 0, 20, 50, 51] {
        let left: Vec<u8> = whole.iter().skip(usize::from(first)).copied().collect();
        ensure(
            rest(file.as_mut(), first.into(), 9).await? == left,
            "a file was read from another byte than the one asked for",
        )?;
    }
    let nothing = file.read_boxed(0, 0).await?;
    ensure(nothing.is_empty(), "a read of nothing read something")
}

async fn a_file_opened_tells_its_version_by_a_strong_tag<F: Files + OpenedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("version", "file")?;
    let old: Version = opened(files, &at, bytes(9)).await?.version_erased();
    ensure(old.length == 9, "a file is said to be of another length")?;
    let inside = old
        .tag
        .strip_prefix('"')
        .and_then(|tag| tag.strip_suffix('"'));
    let strong = |tag: &str| {
        !tag.is_empty()
            && tag
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && byte != b'"')
    };
    ensure(
        inside.is_some_and(strong),
        "a tag is not written as a strong one is",
    )?;
    ensure(
        old.modified == files.modified(&at).await?,
        "a file opened tells another time than the one it was changed at",
    )?;
    let same = files.open(&at).await?;
    ensure(
        same.is_some_and(|same| same.version_erased() == old),
        "one version of a file has two tags",
    )?;
    let new = opened(files, &at, bytes(10)).await?.version_erased();
    ensure(new.tag != old.tag, "two versions of a file have one tag")
}

async fn a_file_replaced_as_it_is_read_is_never_joined_with_the_new_one<F: Files + OpenedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("replaced", "file")?;
    let old = bytes(40);
    let mut file = opened(files, &at, old.clone()).await?;
    let start = file.read_boxed(0, 10).await?;
    ensure(
        !start.is_empty(),
        "nothing was read of a file that holds some",
    )?;
    // As long as the old one, so that its length does not tell it.
    let new = vec![0xff; old.len()];
    files.write(&at, new, Kept::PRIVATE).await?;
    let after = u64::try_from(start.len()).unwrap_or(u64::MAX);
    match rest(file.as_mut(), after, 10).await {
        Ok(end) => ensure(
            [start, end].concat() == old,
            "a file replaced as it was read was joined with the new one",
        ),
        Err(refused) => ensure(
            refused.reason() == FilesErrorKind::Changed,
            "a file replaced as it was read is refused for another reason",
        ),
    }
}

async fn what_is_not_there_is_not_opened_and_a_directory_is_refused<F: Files + OpenedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("nothing", "directory/file")?;
    files.remove(&at).await?;
    ensure(
        files.open(&at).await?.is_none(),
        "a file that is not there was opened",
    )?;
    let kept = path("nothing", "directory/kept")?;
    files.write(&kept, Vec::new(), Kept::PRIVATE).await?;
    ensure(
        files.open(&at).await?.is_none(),
        "a file that is not there was opened beside one that is",
    )?;
    let directory = files.open(&path("nothing", "directory")?).await;
    ensure(
        directory.is_err_and(|refused| refused.reason() == FilesErrorKind::Escaped),
        "a directory was opened as a file",
    )
}

#[cfg(test)]
mod tests;
