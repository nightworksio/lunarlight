//! What every implementation of files below a directory does.

use lunarlight_files::{
    Below, Cursor, Entry, EntryKind, Files, FilesError, FilesErrorKind, Found, Kept, PassingRule,
    Place, Walk, Walked,
};

use super::{Failure, ensure, together};

crate::suite! {
    /// What every [`Files`] does: it reads a file back whole as it was
    /// written, answers nothing for one that is not there, refuses a file
    /// larger than a read's bound rather than cutting it short, replaces a
    /// file whole, makes a directory on the way only where the write says
    /// so, takes a file away and leaves its directory, and holds a file and
    /// a directory apart: neither stands in for the other.
    ///
    /// It makes a file only where nothing stands, for one of several that
    /// make it at once, moves a file only to a name nothing stands at,
    /// tells what stands at a path and when it was changed, makes a
    /// directory once, takes one away only where it holds nothing, and
    /// lists what a directory holds, in order and within a bound.
    ///
    /// It walks the files below a directory, those of the directory alone
    /// or of every one below it, each by its path from the root, in the
    /// order of the bytes of the paths. It goes on a page at a time after
    /// the cursor of the page before, refuses a cursor that was changed
    /// or is another listing's, and goes no deeper and names no more
    /// files than the walk is bound to, the files of every page counted. It
    /// passes over the directories the walk names and those its rule does,
    /// and refuses the cursor of a walk with another rule.
    ///
    /// An implementation with no move that is one step, that takes no
    /// directory away, with no listing or with no walk, refuses the call as
    /// [`FilesErrorKind::Unsupported`] and passes, where the refusal
    /// changed nothing. A file made only where nothing stands is asked of
    /// every one.
    ///
    /// What the port cannot make, a link or a directory that is somebody
    /// else's, it cannot ask about either: an implementation's own tests
    /// hold it to those.
    ///
    /// Each case keeps to paths under `lunarlight-conformance/<case>`, and
    /// takes away first a file a run before left where one would be in its
    /// way, so a directory that outlives the run is run again as it is.
    /// Every write is [`Kept::PRIVATE`], which asks nothing of whose the
    /// directories above the root are. One case lists the root, to see
    /// that it names `lunarlight-conformance`.
    pub fn files_conformance<F: Files>:
        a_file_never_written_is_absent,
        a_file_is_read_back_as_it_was_written,
        a_read_takes_at_most_its_bound,
        a_write_replaces_a_file_whole,
        a_removed_file_is_gone_and_its_directory_stays,
        a_directory_is_made_on_the_way_only_where_the_write_says_so,
        a_file_on_the_way_is_no_directory,
        a_directory_is_no_file,
        a_file_is_made_only_where_nothing_stands,
        a_file_is_made_at_no_name_that_is_taken_or_has_no_way,
        of_several_making_a_file_at_once_one_makes_it,
        a_move_takes_a_file_only_to_a_name_nothing_stands_at,
        what_stands_at_a_path_is_told_and_when_it_was_changed,
        a_directory_is_made_once_and_never_where_a_file_stands,
        a_directory_is_taken_away_only_where_it_holds_nothing,
        a_listing_names_what_a_directory_holds_in_order,
        a_walk_names_the_files_below_a_directory_in_the_order_of_their_paths,
        a_walk_goes_on_a_page_at_a_time_after_the_cursor_of_the_page_before,
        a_walk_goes_no_deeper_and_names_no_more_files_than_it_is_bound_to,
        a_walk_passes_over_the_directories_it_names_and_those_its_rule_does,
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
pub(super) fn refused<T>(answer: &Result<T, FilesError>, reason: FilesErrorKind) -> bool {
    matches!(answer, Err(error) if error.reason() == reason)
}

/// Writes `contents` at `at`, making the directories on the way.
async fn written<F: Files>(files: &F, at: &Below, contents: &[u8]) -> Result<(), FilesError> {
    files.write(at, contents.to_vec(), Kept::PRIVATE).await
}

/// What `at` holds, read with a bound it fits in.
pub(super) async fn held<F: Files>(files: &F, at: &Below) -> Result<Option<Vec<u8>>, FilesError> {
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

/// Makes a file holding `contents` at `at`, making the directories on the
/// way.
async fn made<F: Files>(files: &F, at: &Below, contents: &[u8]) -> Result<bool, FilesError> {
    files.create(at, contents.to_vec(), Kept::PRIVATE).await
}

/// A file made over another is the lost update the call is there to
/// prevent.
async fn a_file_is_made_only_where_nothing_stands<F: Files>(files: &F) -> Result<(), Failure> {
    let at = path("created", "kept")?;
    cleared(files, &[&at]).await?;
    ensure(
        made(files, &at, &CONTENTS).await?,
        "a file was not made where nothing stood",
    )?;
    ensure(
        held(files, &at).await?.as_deref() == Some(&CONTENTS[..]),
        "a file made holds other bytes than it was made with",
    )?;
    ensure(
        !made(files, &at, b"other").await?,
        "a file was made where one stood",
    )?;
    ensure(
        held(files, &at).await?.as_deref() == Some(&CONTENTS[..]),
        "a file that stood was written over by one made there",
    )
}

async fn a_file_is_made_at_no_name_that_is_taken_or_has_no_way<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let inside = path("created-apart", "directory/inside")?;
    let directory = path("created-apart", "directory")?;
    let through = path("created-apart", "directory/inside/below")?;
    let unmade = path("created-apart", "never-made/kept")?;
    written(files, &inside, b"inside").await?;
    ensure(
        !made(files, &directory, &CONTENTS).await?,
        "a file was made where a directory stands",
    )?;
    ensure(
        refused(
            &made(files, &through, &CONTENTS).await,
            FilesErrorKind::Escaped,
        ),
        "a file made through a file was not refused as escaped",
    )?;
    let unmaking = Kept::PRIVATE.making(false);
    ensure(
        refused(
            &files.create(&unmade, CONTENTS.to_vec(), unmaking).await,
            FilesErrorKind::Absent,
        ),
        "a file made with no directory made was not refused as absent where one is missing",
    )?;
    ensure(
        !files.exists(&unmade).await?,
        "a file whose making was refused was kept",
    )
}

/// Two that each look and then write both find nothing and both write:
/// the name is given in one step, or one of them is lost.
async fn of_several_making_a_file_at_once_one_makes_it<F: Files>(files: &F) -> Result<(), Failure> {
    let at = path("created-at-once", "kept")?;
    cleared(files, &[&at]).await?;
    let makers = 0_u8..4;
    let answers = together(makers.clone().map(|maker| made_by(files, &at, maker))).await;
    let mut made = Vec::new();
    for (maker, answer) in makers.zip(answers) {
        if answer? {
            made.push(maker);
        }
    }
    ensure(
        made.len() == 1,
        "of several that made a file at once, not exactly one was answered that it did",
    )?;
    ensure(
        held(files, &at).await?.as_deref() == Some(&made[..]),
        "a file made at once holds other bytes than those of the one that made it",
    )
}

/// Makes a file at `at` that holds the one byte `maker`.
async fn made_by<F: Files>(files: &F, at: &Below, maker: u8) -> Result<bool, FilesError> {
    made(files, at, &[maker]).await
}

/// A move that replaces is a file lost with nothing said, and one that
/// copies is a file in two places for whoever looks meanwhile.
async fn a_move_takes_a_file_only_to_a_name_nothing_stands_at<F: Files>(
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

async fn what_stands_at_a_path_is_told_and_when_it_was_changed<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let file = path("looked", "directory/file")?;
    let directory = path("looked", "directory")?;
    let absent = path("looked", "directory/absent")?;
    let unmade = path("looked", "never-made/absent")?;
    let through = path("looked", "directory/file/below")?;
    written(files, &file, b"looked").await?;
    let each = [
        (
            &file,
            true,
            "a file was not told to stand",
            "a file was told no time it was changed",
        ),
        (
            &directory,
            true,
            "a directory was not told to stand",
            "a directory was told no time it was changed",
        ),
        (
            &absent,
            false,
            "a file never written was told to stand",
            "a file never written was told a time it was changed",
        ),
        (
            &unmade,
            false,
            "a file in a directory that is not there was told to stand",
            "a file in a directory that is not there was told a time it was changed",
        ),
    ];
    for (at, stands, unseen, untold) in each {
        ensure(files.exists(at).await? == stands, unseen)?;
        ensure(files.modified(at).await?.is_some() == stands, untold)?;
    }
    ensure(
        refused(&files.exists(&through).await, FilesErrorKind::Escaped),
        "a look through a file was not refused as escaped",
    )?;
    ensure(
        refused(&files.modified(&through).await, FilesErrorKind::Escaped),
        "a time asked through a file was not refused as escaped",
    )
}

async fn a_directory_is_made_once_and_never_where_a_file_stands<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let made = path("directory-made", "made/deep")?;
    let inside = path("directory-made", "made/deep/inside")?;
    let file = path("directory-made", "file")?;
    let unmade = path("directory-made", "never-made/deep")?;
    // A run before left it made: the case takes none away.
    let stood = files.exists(&made).await?;
    ensure(
        files.make_directory(&made, Kept::PRIVATE).await? != stood,
        "a directory was not told made where none stood, or was where one did",
    )?;
    ensure(
        !files.make_directory(&made, Kept::PRIVATE).await?,
        "a directory was made twice",
    )?;
    let unmaking = Kept::PRIVATE.making(false);
    files
        .write(&inside, b"inside".to_vec(), unmaking)
        .await
        .map_err(|_| {
            Failure::new("a write that makes no directory was refused in a directory made")
        })?;
    written(files, &file, b"file").await?;
    ensure(
        refused(
            &files.make_directory(&file, Kept::PRIVATE).await,
            FilesErrorKind::Escaped,
        ),
        "a directory made where a file stands was not refused as escaped",
    )?;
    ensure(
        refused(
            &files.make_directory(&unmade, unmaking).await,
            FilesErrorKind::Absent,
        ),
        "a directory made with none made on the way was not refused as absent where one is \
         missing",
    )?;
    ensure(
        !files.exists(&unmade).await?,
        "a directory whose making was refused was made",
    )
}

async fn a_directory_is_taken_away_only_where_it_holds_nothing<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let empty = path("directory-removed", "empty")?;
    let full = path("directory-removed", "full")?;
    let inside = path("directory-removed", "full/inside")?;
    let file = path("directory-removed", "file")?;
    let unmade = path("directory-removed", "never-made/deep")?;
    written(files, &inside, b"inside").await?;
    // A run before took it away, or left it where it was refused.
    files.make_directory(&empty, Kept::PRIVATE).await?;
    let removed = files.remove_directory(&empty).await;
    if refused(&removed, FilesErrorKind::Unsupported) {
        return ensure(
            files.exists(&empty).await?,
            "a directory whose taking away was refused as unsupported is gone",
        );
    }
    ensure(
        removed?,
        "a directory that holds nothing was not taken away",
    )?;
    ensure(
        !files.exists(&empty).await?,
        "a directory taken away still stands",
    )?;
    ensure(
        !files.remove_directory(&empty).await?,
        "a directory that is not there was taken away",
    )?;
    ensure(
        !files.remove_directory(&unmade).await?,
        "a directory in one that is not there was taken away",
    )?;
    ensure(
        refused(
            &files.remove_directory(&full).await,
            FilesErrorKind::Refused,
        ),
        "a directory that holds a file was not refused",
    )?;
    ensure(
        held(files, &inside).await?.as_deref() == Some(b"inside"),
        "a file in a directory whose taking away was refused is gone",
    )?;
    written(files, &file, b"file").await?;
    ensure(
        refused(
            &files.remove_directory(&file).await,
            FilesErrorKind::Escaped,
        ),
        "a directory taken away where a file stands was not refused as escaped",
    )?;
    ensure(
        held(files, &file).await?.as_deref() == Some(b"file"),
        "a file was taken away as a directory",
    )
}

/// A listing with no bound is memory a stranger's directory can take, and
/// one cut short at it is a directory the caller takes for whole.
async fn a_listing_names_what_a_directory_holds_in_order<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let directory = path("listed", "directory")?;
    let file = path("listed", "directory/a")?;
    let absent = path("listed", "absent")?;
    let unmade = path("listed", "never-made/absent")?;
    for rest in ["directory/b", "directory/a", "directory/deeper/inside"] {
        written(files, &path("listed", rest)?, b"listed").await?;
    }
    let listed = files.list(Place::Below(&directory), 3).await;
    if refused(&listed, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let holds = [
        Entry::new("a", EntryKind::File),
        Entry::new("b", EntryKind::File),
        Entry::new("deeper", EntryKind::Directory),
    ];
    ensure(
        listed?.as_deref() == Some(&holds[..]),
        "a listing names other than what its directory holds, each as what it is, in order",
    )?;
    ensure(
        refused(
            &files.list(Place::Below(&directory), 2).await,
            FilesErrorKind::TooLarge,
        ),
        "a listing of more names than its bound was not refused as too large",
    )?;
    for none in [&absent, &unmade] {
        ensure(
            files.list(Place::Below(none), 3).await?.is_none(),
            "a directory that is not there was listed",
        )?;
    }
    ensure(
        refused(
            &files.list(Place::Below(&file), 3).await,
            FilesErrorKind::Escaped,
        ),
        "a listing of a file was not refused as escaped",
    )?;
    let root = files.list(Place::Root, usize::MAX).await?;
    let ours = Entry::new("lunarlight-conformance", EntryKind::Directory);
    ensure(
        root.is_some_and(|root| root.contains(&ours)),
        "a listing of the root does not name a directory in it",
    )
}

/// The files a case about a walk writes below its directory, in the order
/// a walk names them: that of the bytes of their paths, in which `.` sorts
/// before `/`, and `/` before `0`.
const WALKED: [&str; 6] = ["a.txt", "a/b", "a/c", "a/d/e", "a0", "b"];

/// Writes the files of [`WALKED`] below the directory of the case `name`,
/// the last first, and answers the directory and the files in order.
async fn grown<F: Files>(files: &F, name: &str) -> Result<(Below, Vec<Below>), Failure> {
    let directory = path(name, "directory")?;
    let mut paths = Vec::new();
    for rest in WALKED {
        paths.push(path(name, &format!("directory/{rest}"))?);
    }
    for at in paths.iter().rev() {
        written(files, at, b"walked").await?;
    }
    Ok((directory, paths))
}

/// Whether `page` names `paths`, in order, each as a file.
fn names(page: &Walked, paths: &[&Below]) -> bool {
    page.found()
        .iter()
        .map(Found::path)
        .eq(paths.iter().copied())
        && page
            .found()
            .iter()
            .all(|found| found.kind() == EntryKind::File)
}

/// A walk that names a directory, or a file by its name alone, hands its
/// caller a path that reads nothing, and one in another order is one no
/// two implementations page alike.
async fn a_walk_names_the_files_below_a_directory_in_the_order_of_their_paths<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let (directory, paths) = grown(files, "walked").await?;
    let absent = path("walked", "absent")?;
    let unmade = path("walked", "never-made/absent")?;
    let start = Cursor::start();
    let place = Place::Below(&directory);
    let walked = files.walk(place, Walk::deep(), &start).await;
    if refused(&walked, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let all: Vec<&Below> = paths.iter().collect();
    ensure(
        walked?.is_some_and(|page| names(&page, &all) && page.next().is_none()),
        "a walk names other than the files below its directory, each by its path from the \
         root, in the order of the bytes of the paths, or goes on after the last",
    )?;
    let level = directory.segments().len().saturating_add(1);
    let inside = |at: &&Below| at.segments().len() == level;
    let alone: Vec<&Below> = paths.iter().filter(inside).collect();
    let shallow = files.walk(place, Walk::shallow(), &start).await?;
    ensure(
        shallow.is_some_and(|page| names(&page, &alone)),
        "a walk of a directory alone names other than the files in it, in order",
    )?;
    for none in [&absent, &unmade] {
        let walked = files.walk(Place::Below(none), Walk::deep(), &start).await?;
        ensure(walked.is_none(), "a directory that is not there was walked")?;
    }
    let file = paths.first().unwrap_or(&directory);
    ensure(
        refused(
            &files.walk(Place::Below(file), Walk::deep(), &start).await,
            FilesErrorKind::Escaped,
        ),
        "a walk of a file was not refused as escaped",
    )?;
    let root = files
        .walk(Place::Root, Walk::shallow().by(1), &start)
        .await?;
    let in_it = |found: &Found| found.path().segments().len() == 1;
    ensure(
        root.is_some_and(|page| page.found().iter().all(in_it)),
        "a walk of the root alone was of no directory, or names what is not in it",
    )
}

/// `cursor` with its last character another: what a caller that makes up
/// a cursor hands in.
fn changed(cursor: &Cursor) -> Cursor {
    let mut text = cursor.as_str().to_owned();
    let last = text.pop();
    text.push(if last == Some('0') { '1' } else { '0' });
    Cursor::new(text)
}

/// A cursor comes back from whoever the pages were handed to. One that is
/// trusted as it comes names a place of its sender's choosing, and a walk
/// that does not go on from its cursor never ends, or names a file twice.
async fn a_walk_goes_on_a_page_at_a_time_after_the_cursor_of_the_page_before<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let (directory, paths) = grown(files, "paged").await?;
    let other = path("paged", "other")?;
    let place = Place::Below(&directory);
    let walk = Walk::deep().by(2);
    let first = files.walk(place, walk, &Cursor::start()).await;
    if refused(&first, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let given = first?.and_then(|page| page.next().cloned());
    let given = given.ok_or_else(|| {
        Failure::new("a page with more files after it gave no cursor to go on after")
    })?;
    ensure(
        refused(
            &files.walk(place, walk, &changed(&given)).await,
            FilesErrorKind::BadCursor,
        ),
        "a cursor that was changed was not refused as a bad cursor",
    )?;
    ensure(
        refused(
            &files.walk(place, Walk::shallow().by(2), &given).await,
            FilesErrorKind::BadCursor,
        ),
        "a cursor of a walk that goes deep was taken by one of the directory alone",
    )?;
    ensure(
        refused(
            &files.walk(Place::Below(&other), walk, &given).await,
            FilesErrorKind::BadCursor,
        ),
        "a cursor of a walk of another directory was not refused as a bad cursor",
    )?;
    // Every path the cursor could name lies below the directory above too,
    // so only what the cursor is bound to tells the two walks apart.
    let above = Below::new(&directory.parents().join("/"))?;
    ensure(
        refused(
            &files.walk(Place::Below(&above), walk, &given).await,
            FilesErrorKind::BadCursor,
        ),
        "a cursor of a walk of a directory was taken by a walk of the directory above it",
    )?;
    let mut found: Vec<Below> = Vec::new();
    let mut after = Cursor::start();
    let mut ended = false;
    // A page that goes on names a file, so there are no more pages than
    // files.
    for _ in &paths {
        let page = files.walk(place, walk, &after).await?;
        let (named, next) = page.map(Walked::into_parts).unwrap_or_default();
        ensure(named.len() <= 2, "a page names more files than it takes")?;
        found.extend(named.into_iter().map(Found::into_path));
        let Some(next) = next else {
            ended = true;
            break;
        };
        after = next;
    }
    ensure(
        ended,
        "a walk did not end within as many pages as it has files",
    )?;
    ensure(
        found == paths,
        "a walk a page at a time names other than the files below its directory, in order",
    )
}

/// A walk with no bound is memory and time a stranger's directory can
/// take, and one cut short at a bound is a tree the caller takes for
/// whole. A bound a page at a time is no bound on the walk.
async fn a_walk_goes_no_deeper_and_names_no_more_files_than_it_is_bound_to<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let (directory, paths) = grown(files, "bounded").await?;
    let place = Place::Below(&directory);
    let start = Cursor::start();
    let every = |walked: Result<Option<Walked>, FilesError>| {
        walked.is_ok_and(|page| page.is_some_and(|page| page.found().len() == paths.len()))
    };
    // The deepest file lies three levels down, in a directory two down.
    let shallowest = files
        .walk(place, Walk::deep().within_depth(2), &start)
        .await;
    if refused(&shallowest, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    ensure(
        refused(&shallowest, FilesErrorKind::TooDeep),
        "a walk that met a directory as deep as it goes was not refused as too deep",
    )?;
    ensure(
        every(
            files
                .walk(place, Walk::deep().within_depth(3), &start)
                .await,
        ),
        "a walk that goes as deep as its files lie names other than every file",
    )?;
    let fewer = paths.len().saturating_sub(1);
    ensure(
        refused(
            &files.walk(place, Walk::deep().at_most(fewer), &start).await,
            FilesErrorKind::TooLarge,
        ),
        "a walk of more files than its bound was not refused as too large",
    )?;
    ensure(
        every(
            files
                .walk(place, Walk::deep().at_most(paths.len()), &start)
                .await,
        ),
        "a walk of as many files as its bound names other than every file",
    )?;
    let paged = Walk::deep().by(3).at_most(fewer);
    let first = files.walk(place, paged, &start).await;
    let next = first.as_ref().ok().and_then(Option::as_ref);
    let rest = match next.and_then(Walked::next) {
        Some(next) => files.walk(place, paged, next).await,
        None => Ok(None),
    };
    ensure(
        refused(&rest, FilesErrorKind::TooLarge),
        "the files of the pages before were not counted in the bound of a walk",
    )
}

/// A walk of a project that goes into what it is told to pass over reads
/// all of it, and is refused for a bound nothing its caller asked for
/// passes. A file is no directory, whatever its name.
async fn a_walk_passes_over_the_directories_it_names_and_those_its_rule_does<F: Files>(
    files: &F,
) -> Result<(), Failure> {
    let directory = path("passed", "directory")?;
    let kept = [
        path("passed", "directory/.kept")?,
        path("passed", "directory/kept/a")?,
        path("passed", "directory/kept/named")?,
    ];
    for at in &kept {
        written(files, at, b"walked").await?;
    }
    for rest in ["named/b", ".cache/deep/c", "kept/.cache/d"] {
        let at = path("passed", &format!("directory/{rest}"))?;
        written(files, &at, b"passed over").await?;
    }
    let place = Place::Below(&directory);
    let start = Cursor::start();
    let walk = Walk::deep().within_depth(2).passing_over(&["named"]);
    let dotted = walk.passing_over_by(PassingRule::DOTTED);
    let walked = files.walk(place, dotted, &start).await;
    if refused(&walked, FilesErrorKind::Unsupported) {
        return Ok(());
    }
    let every: Vec<&Below> = kept.iter().collect();
    ensure(
        walked.is_ok_and(|page| page.is_some_and(|page| names(&page, &every))),
        "a walk went into a directory it was to pass over, or left out a file that is in none",
    )?;
    let first = files.walk(place, dotted.by(1), &start).await?;
    let given = first.and_then(|page| page.next().cloned());
    let given = given.ok_or_else(|| {
        Failure::new("a page of a walk that passes over directories gave no cursor to go on after")
    })?;
    let other = PassingRule::new("other", &|name| name.starts_with('.'));
    let answer = files
        .walk(place, walk.passing_over_by(other).by(1), &given)
        .await;
    ensure(
        refused(&answer, FilesErrorKind::BadCursor),
        "a cursor of a walk was taken by one that passes over directories by another rule",
    )
}

#[cfg(test)]
mod tests;
