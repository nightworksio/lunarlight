//! What a move of files below a directory does: of a file, of a directory with
//! all it holds, where a file or nothing is on the way, and by several at once.

use lunarlight_files::{Below, Files, FilesErrorKind, Kept};

use super::{Failure, cleared, ensure, held, path, refused, together, written};

/// A move that replaces is a file lost with nothing said, and one that
/// copies is a file in two places for whoever looks meanwhile.
pub(super) async fn a_move_takes_a_file_only_to_a_name_nothing_stands_at<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let from = path("moved", "from")?;
    let to = path("moved", "deep/to")?;
    let taken = path("moved", "taken")?;
    let free = path("moved", "free")?;
    cleared(files, &[&from, &to, &taken]).await?;
    written(files, &from, b"moved").await?;
    let moved = files.rename(&from, &to, Kept::PRIVATE).await;
    if refused(&moved, FilesErrorKind::Unsupported) {
        return ensure(
            held(files, &from).await?.as_deref() == Some(b"moved") && !files.exists(&to).await?,
            "a move refused as unsupported changed what stands",
        );
    }
    ensure(moved?, "a file was not moved to a name nothing stood at")?;
    ensure(
        !files.exists(&from).await?,
        "a file moved still stands at the name it had",
    )?;
    ensure(
        held(files, &to).await?.as_deref() == Some(b"moved"),
        "a file moved holds other bytes than it had",
    )?;
    written(files, &taken, b"taken").await?;
    ensure(
        !files.rename(&to, &taken, Kept::PRIVATE).await?,
        "a file was moved to a name one stood at",
    )?;
    ensure(
        held(files, &taken).await?.as_deref() == Some(b"taken")
            && held(files, &to).await?.as_deref() == Some(b"moved"),
        "a move to a name one stood at changed what stands",
    )?;
    ensure(
        refused(
            &files.rename(&from, &free, Kept::PRIVATE).await,
            FilesErrorKind::Absent,
        ),
        "a move of what is not there was not refused as absent",
    )
}

/// What the case about a directory moved writes below it, each holding its
/// own path.
const INSIDE: [&str; 2] = ["inside", "deeper/inside"];

/// Whether `directory`, of the case about a directory moved, holds what was
/// written below it.
async fn whole<F: Files>(files: &F, directory: &str) -> Result<bool, Failure> {
    for rest in INSIDE {
        let at = path("moved-whole", &format!("{directory}/{rest}"))?;
        if held(files, &at).await?.as_deref() != Some(rest.as_bytes()) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Takes away the directory at the new name of the case about a directory
/// moved, which a run before left there where it was cut off once it had
/// moved it and before it moved it back.
async fn moved_by_a_run_before<F: Files>(files: &F, new: &Below) -> Result<(), Failure> {
    if !files.exists(new).await? {
        return Ok(());
    }
    for rest in INSIDE {
        let at = path("moved-whole", &format!("deep/new/{rest}"))?;
        cleared(files, &[&at]).await?;
    }
    let deeper = path("moved-whole", "deep/new/deeper")?;
    for directory in [&deeper, new] {
        let taken = files.remove_directory(directory).await;
        // Files that take no directory away may hold none apart from a file.
        if !refused(&taken, FilesErrorKind::Unsupported) {
            taken?;
        }
    }
    Ok(())
}

/// A directory copied a file at a time is in two places meanwhile, and
/// loses what is written to the one that goes.
pub(super) async fn a_move_takes_a_directory_with_all_it_holds_and_never_into_itself<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let old = path("moved-whole", "old")?;
    let new = path("moved-whole", "deep/new")?;
    moved_by_a_run_before(files, &new).await?;
    for rest in INSIDE {
        let at = path("moved-whole", &format!("old/{rest}"))?;
        written(files, &at, rest.as_bytes()).await?;
    }
    let moved = files.rename(&old, &new, Kept::PRIVATE).await;
    if refused(&moved, FilesErrorKind::Unsupported) {
        return ensure(
            whole(files, "old").await? && !files.exists(&new).await?,
            "a directory whose move was refused as unsupported is not as it was",
        );
    }
    ensure(
        moved?,
        "a directory was not moved to a name nothing stood at",
    )?;
    ensure(
        !files.exists(&old).await?,
        "a directory moved still stands at the name it had",
    )?;
    ensure(
        whole(files, "deep/new").await?,
        "a directory moved holds other than it did",
    )?;
    let itself = path("moved-whole", "deep/new/deeper/itself")?;
    ensure(
        refused(
            &files.rename(&new, &itself, Kept::PRIVATE).await,
            FilesErrorKind::Refused,
        ),
        "a directory moved into itself was not refused",
    )?;
    ensure(
        whole(files, "deep/new").await?,
        "a directory whose move into itself was refused holds other than it did",
    )?;
    // So that the next run finds its name free.
    files.rename(&new, &old, Kept::PRIVATE).await?;
    Ok(())
}

pub(super) async fn a_move_goes_through_no_file_and_makes_no_way_it_is_not_told_to<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let file = path("moved-through", "file")?;
    let through = path("moved-through", "file/below")?;
    let free = path("moved-through", "free")?;
    let unmade = path("moved-through", "never-made/free")?;
    written(files, &file, b"file").await?;
    let from = files.rename(&through, &free, Kept::PRIVATE).await;
    if refused(&from, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    ensure(
        refused(&from, FilesErrorKind::Escaped),
        "a move from below a file was not refused as escaped",
    )?;
    let other = path("moved-through", "other")?;
    written(files, &other, b"other").await?;
    ensure(
        refused(
            &files.rename(&other, &through, Kept::PRIVATE).await,
            FilesErrorKind::Escaped,
        ),
        "a move to below a file was not refused as escaped",
    )?;
    let unmaking = Kept::PRIVATE.making(false);
    ensure(
        refused(
            &files.rename(&other, &unmade, unmaking).await,
            FilesErrorKind::Absent,
        ),
        "a move that makes no directory was not refused as absent where one is missing",
    )?;
    ensure(
        held(files, &other).await?.as_deref() == Some(b"other") && !files.exists(&unmade).await?,
        "a move that was refused changed what stands",
    )
}

/// Two that each look and then move both find nothing and both move: the
/// name is taken in one step, or a file of one of them is lost.
pub(super) async fn of_several_moving_to_one_name_at_once_one_does<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let to = path("moved-at-once", "to")?;
    cleared(files, &[&to]).await?;
    let mut movers = Vec::new();
    for mover in 0_u8..4 {
        let from = path("moved-at-once", &format!("from-{mover}"))?;
        written(files, &from, &[mover]).await?;
        movers.push((from, [mover]));
    }
    let asked = movers
        .iter()
        .map(|(from, _)| files.rename(from, &to, Kept::PRIVATE));
    let answers = together(asked).await;
    let unmoved = answers
        .iter()
        .any(|answer| refused(answer, FilesErrorKind::Unsupported));
    let mut moved = Vec::new();
    for (answer, (from, holds)) in answers.into_iter().zip(&movers) {
        if !unmoved && answer? {
            moved.push(holds);
            ensure(
                !files.exists(from).await?,
                "a file moved at once with others still stands at the name it had",
            )?;
            continue;
        }
        ensure(
            held(files, from).await?.as_deref() == Some(&holds[..]),
            "a file that was not moved is not as it was",
        )?;
    }
    if unmoved {
        return ensure(
            !files.exists(&to).await?,
            "a move refused as unsupported put a file at the new name",
        );
    }
    ensure(
        moved.len() == 1,
        "of several that moved to one name at once, not exactly one was answered that it did",
    )?;
    let first = moved.first().map(|holds| &holds[..]);
    ensure(
        held(files, &to).await?.as_deref() == first,
        "a name several moved to at once holds other bytes than those of the one that did",
    )
}
