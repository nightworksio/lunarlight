//! The files below a directory, walked a directory at a time.

use lunarlight_files::{
    Cursor, Descent, Entry, FilesError, FilesErrorKind, Listing, Place, Walk, Walked,
};

/// The kind of implementation a cursor of a walk here names.
const ADAPTER: &str = "std";

/// What lists one directory: its names within a bound, as `Files::list`
/// answers them.
pub(crate) type Lists<'a> = &'a dyn Fn(Place<'_>, usize) -> Result<Option<Vec<Entry>>, FilesError>;

/// One page of the walk below `directory` of the root at `root`, as
/// `Files::walk` says, each directory listed by `list`.
///
/// The cursor of a page is bound to `root`, the path the directory was
/// made of as it was given, so one a walk of another root gave is refused.
/// The path is written in no cursor: a sum of it is, with the rest.
///
/// A directory is reached as every step is, through no link, and what
/// stands at each of its names is looked at and never followed. So a link
/// is named as what is neither a file nor a directory, a link to a
/// directory among them, and nothing below it is read.
pub(crate) fn walked(
    root: &str,
    directory: Place<'_>,
    walk: Walk<'_>,
    after: &Cursor,
    list: Lists<'_>,
) -> Result<Option<Walked>, FilesError> {
    let mut descent = Descent::new(Listing::resumed(ADAPTER, root, directory, walk, after)?);
    // Each turn lists a directory the one before named, and its names are
    // taken from the room the walk has left, so the turns end.
    while let Some(asked) = descent.wanted() {
        let listed = match list(asked.place(), descent.room()) {
            // The bound is the walk's, and is said of the directory walked.
            Err(refused) if refused.reason() == FilesErrorKind::TooLarge => {
                return Err(FilesError::too_many(directory, walk.most()));
            }
            listed => listed?,
        };
        descent.listed(asked, listed)?;
    }
    Ok(descent.finish())
}

#[cfg(test)]
mod tests;
