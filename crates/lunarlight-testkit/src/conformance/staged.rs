//! What every implementation that takes a file a piece at a time does.

use lunarlight_files::{Below, DynStaged, Files, FilesError, FilesErrorKind, Kept, StagedFiles};

use super::files::held;
use super::{Failure, ensure};

crate::suite! {
    /// What every [`StagedFiles`] does, asked beside the [`Files`] it is: a
    /// file staged is seen by nobody until it lands, and is then the pieces
    /// it was given, whole, in place of the file that was there. One that is
    /// abandoned or let go of leaves that file as it was, and one that is
    /// spent refuses every call. It is staged where a file may be written, and
    /// makes the directories on the way as a write does.
    ///
    /// What a crash leaves the port cannot make, so an implementation's own
    /// tests hold its sweep to that. The cases keep to paths under
    /// `lunarlight-conformance/staged-<case>`, as those of
    /// [`files_conformance`](super::files_conformance) keep to theirs.
    pub fn staged_conformance<F: Files + StagedFiles>:
        a_staged_file_is_seen_by_nobody_until_it_lands_whole,
        a_staged_file_lands_in_place_of_the_one_that_was_there,
        a_staged_file_of_no_piece_lands_empty,
        a_staged_file_given_up_on_leaves_the_old_as_it_was,
        a_staged_file_that_is_spent_refuses_every_call,
        a_file_is_staged_only_where_its_directory_is_or_is_made,
}

/// The pieces of a file, one of them empty, of bytes no text holds.
const PIECES: [&[u8]; 4] = [&[0, 0xff, b'\n'], &[], &[0x80, b'\r', 0, 7, 7], &[1]];

/// The path `rest` below the directory of the case `name`.
fn path(name: &str, rest: &str) -> Result<Below, Failure> {
    Ok(Below::new(&format!(
        "lunarlight-conformance/staged-{name}/{rest}"
    ))?)
}

/// A file staged for `at`, given `pieces`.
async fn staged<F: StagedFiles>(
    files: &F,
    at: &Below,
    pieces: &[&[u8]],
) -> Result<Box<dyn DynStaged>, FilesError> {
    let mut staged = files.stage(at, Kept::PRIVATE).await?;
    for piece in pieces {
        staged.add_boxed(piece.to_vec()).await?;
    }
    Ok(staged)
}

async fn a_staged_file_is_seen_by_nobody_until_it_lands_whole<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("new", "deep/file")?;
    files.remove(&at).await?;
    let mut new = staged(files, &at, &PIECES).await?;
    ensure(
        held(files, &at).await?.is_none(),
        "a file was read before it landed",
    )?;
    new.land_boxed().await?;
    ensure(
        held(files, &at).await? == Some(PIECES.concat()),
        "a file that landed is not the pieces it was given",
    )
}

async fn a_staged_file_lands_in_place_of_the_one_that_was_there<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("old", "file")?;
    files.write(&at, b"old".to_vec(), Kept::PRIVATE).await?;
    let mut new = staged(files, &at, &[b"n", b"ew"]).await?;
    ensure(
        held(files, &at).await? == Some(b"old".to_vec()),
        "the old file was not there until the new one landed",
    )?;
    new.land_boxed().await?;
    ensure(
        held(files, &at).await? == Some(b"new".to_vec()),
        "a file that landed did not replace the old one whole",
    )
}

async fn a_staged_file_of_no_piece_lands_empty<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("empty", "file")?;
    staged(files, &at, &[]).await?.land_boxed().await?;
    ensure(
        held(files, &at).await? == Some(Vec::new()),
        "a file of no piece did not land empty",
    )
}

async fn a_staged_file_given_up_on_leaves_the_old_as_it_was<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("given-up", "file")?;
    files.write(&at, b"old".to_vec(), Kept::PRIVATE).await?;
    staged(files, &at, &PIECES).await?.abandon_boxed().await?;
    drop(staged(files, &at, &PIECES).await?);
    ensure(
        held(files, &at).await? == Some(b"old".to_vec()),
        "a file given up on changed the one that was there",
    )
}

async fn a_staged_file_that_is_spent_refuses_every_call<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("spent", "file")?;
    let mut landed = staged(files, &at, &[b"kept"]).await?;
    landed.land_boxed().await?;
    let mut abandoned = staged(files, &at, &[b"lost"]).await?;
    abandoned.abandon_boxed().await?;
    for spent in [&mut landed, &mut abandoned] {
        let added = spent.add_boxed(b"more".to_vec()).await;
        ensure(added.is_err(), "a file that is spent took a piece")?;
        ensure(
            spent.land_boxed().await.is_err(),
            "a file that is spent landed",
        )?;
        ensure(
            spent.abandon_boxed().await.is_err(),
            "a file that is spent was abandoned",
        )?;
    }
    ensure(
        held(files, &at).await? == Some(b"kept".to_vec()),
        "a call of a file that is spent changed the one that landed",
    )
}

async fn a_file_is_staged_only_where_its_directory_is_or_is_made<F: Files + StagedFiles>(
    files: &F,
) -> Result<(), Failure> {
    let at = path("way", "never-made/file")?;
    let refused = files.stage(&at, Kept::PRIVATE.making(false)).await;
    ensure(
        refused.is_err_and(|error| error.reason() == FilesErrorKind::Absent),
        "a file was staged where no directory is, and none was to be made",
    )
}

#[cfg(test)]
pub(super) mod tests;
