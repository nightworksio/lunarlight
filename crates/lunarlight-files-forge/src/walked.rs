//! The files below a directory of a branch, walked.

use std::sync::Arc;

use lunarlight_files::{
    Cursor, Descent, Entry, FilesError, FilesErrorKind, Listing, Place, Walk, Walked,
};
use lunarlight_forge::Entry as Listed;
use lunarlight_http::Http;
use lunarlight_http::run;

use crate::branch::{BranchFiles, Standing, failed};

/// The kind of implementation a cursor of a walk here names.
const ADAPTER: &str = "forge";

/// What a forge answered of everything below a directory, asked for in
/// one listing.
pub(crate) enum Tree {
    /// Every entry below it, however deep.
    Whole(Arc<Vec<Listed>>),
    /// Part of it: GitHub cut the tree short past its own limit, or it
    /// holds more than the API's limits read.
    Cut,
    /// Nothing, as no directory is there.
    Nothing,
}

/// Whether `text` is a commit's id as git writes one: forty hexadecimal
/// digits, or sixty-four, in lower case. A cursor's pin is a stranger's
/// text, and nothing else is asked of a forge as a commit.
pub(crate) fn commit(text: &str) -> bool {
    let digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    matches!(text.len(), 40 | 64) && text.bytes().all(digit)
}

impl<H: Http> BranchFiles<H> {
    /// Whether a directory stands at `directory` at the commit `at`, where
    /// the forge listed none there. The root is the caller's: on a branch
    /// that is there it stands, though no file is below it yet.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where something stands at its
    /// name or on the way to it, which is then no directory.
    pub(crate) async fn stands(&self, at: &str, directory: Place<'_>) -> Result<bool, FilesError> {
        let Place::Below(path) = directory else {
            return Ok(true);
        };
        match self.seen(at, path).await?.standing {
            Standing::Nothing => Ok(false),
            _ => Err(FilesError::at(
                FilesErrorKind::Escaped,
                directory,
                "what stands at its name is no directory",
            )),
        }
    }

    /// Everything below `directory` at the commit `at`, as the forge
    /// lists a tree in one listing, or as the handle kept it from the page
    /// before: a commit's tree is the same whenever it is asked for.
    pub(crate) async fn tree(&self, at: &str, directory: Place<'_>) -> Result<Tree, FilesError> {
        let full = self.full(directory.segments());
        if let Some(kept) = self.trees.kept(at, &full) {
            return Ok(Tree::Whole(kept));
        }
        let below = Some(full.as_str()).filter(|full| !full.is_empty());
        let flow = self
            .repository
            .confirmed_tree(at, below)
            .map_err(|error| failed(directory, &error))?;
        let listed = run(flow, &self.http)
            .await
            .map_err(|error| failed(directory, &error))?;
        let Some(listed) = listed else {
            return Ok(Tree::Nothing);
        };
        if !listed.whole() {
            return Ok(Tree::Cut);
        }
        // A git tree holds at least one entry, and GitLab answers a path
        // that is no directory with none.
        let entries = listed.into_items();
        Ok(if entries.is_empty() {
            Tree::Nothing
        } else {
            Tree::Whole(self.trees.keep(at, &full, entries))
        })
    }

    /// One page of the walk below `directory`, as
    /// [`Files::walk`](lunarlight_files::Files::walk) says.
    ///
    /// The first page reads the commit the branch is at and pins the walk
    /// to it: the commit's id is written in the cursor, and every page
    /// after is read at that commit, whatever the branch is at by then. So
    /// a walk is of one state of the branch.
    ///
    /// A walk that goes deep asks the forge for the whole tree below the
    /// directory in one listing. Where the forge answers part of it, the
    /// walk goes a directory at a time instead, each listed whole, so a
    /// tree a forge cuts short is never taken for all of it.
    ///
    /// # Errors
    ///
    /// [`BadCursor`](FilesErrorKind::BadCursor) where the cursor pins no
    /// commit, and [`Expired`](FilesErrorKind::Expired) where the forge
    /// holds the commit it pins no more, as after a push by force.
    pub(crate) async fn walked(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        if let Place::Below(path) = directory {
            self.open(path)?;
        }
        let listing = Listing::resumed(ADAPTER, &self.told(), directory, walk, after)?;
        let pinned = listing.pin().map(str::to_owned);
        let (at, listing) = match pinned {
            Some(pin) if commit(&pin) => (pin, listing),
            None if after.is_start() => {
                let Some(at) = self.at(directory).await? else {
                    return Ok(None);
                };
                let listing = listing.pinned(&at);
                (at, listing)
            }
            // A page that goes on is read at the commit of the one before.
            _ => return Err(FilesError::bad_cursor(directory)),
        };
        if walk.is_deep() {
            match self.tree(&at, directory).await? {
                Tree::Whole(listed) => {
                    let entries = listed.iter().filter_map(|entry| self.placed(entry));
                    return listing.cut(entries.collect()).map(Some);
                }
                Tree::Nothing => {
                    let stands = self.there(&at, directory, after).await?;
                    return Ok(stands.then(|| listing.ended()));
                }
                Tree::Cut => {}
            }
        }
        self.descended(&at, directory, listing, after).await
    }

    /// Whether the directory `directory` of a walk stands at the commit
    /// `at`, where the forge listed nothing there, on the page that goes
    /// on after `after`.
    ///
    /// # Errors
    ///
    /// [`Expired`](FilesErrorKind::Expired) on a page that goes on: the
    /// page before was of a directory that was there at this commit, so
    /// where none is listed the forge holds the commit no more. Answered
    /// as a directory with nothing in it, the walk would end short and be
    /// taken for whole. And as [`stands`](Self::stands) refuses.
    async fn there(
        &self,
        at: &str,
        directory: Place<'_>,
        after: &Cursor,
    ) -> Result<bool, FilesError> {
        if !after.is_start() {
            return Err(FilesError::expired(directory));
        }
        self.stands(at, directory).await
    }

    /// The names the directory at `place` holds at the commit `at`, as a
    /// listing names them, or nothing where the forge lists none there. A
    /// refusal is said of `directory`, the one that is walked.
    async fn names_in(
        &self,
        at: &str,
        place: Place<'_>,
        directory: Place<'_>,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        let full = Some(self.full(place.segments())).filter(|full| !full.is_empty());
        let listed = self.entries(at, full.as_deref(), directory).await?;
        Ok(listed.map(|listed| {
            let named = listed.iter().filter_map(|entry| self.named(entry, place));
            named.collect()
        }))
    }

    /// The page of `listing`, which goes on after `after`, of the
    /// directory `directory` at the commit `at`, read a directory at a
    /// time.
    ///
    /// # Errors
    ///
    /// [`Expired`](FilesErrorKind::Expired) where a directory the commit
    /// names is not listed, so no page ends short of what is below one.
    /// And as [`there`](Self::there) and a listing refuse.
    async fn descended(
        &self,
        at: &str,
        directory: Place<'_>,
        listing: Listing<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let mut descent = Descent::new(listing);
        let mut top = true;
        // Each turn lists a directory the one before named, and its names
        // are taken from the room the walk has left, so the turns end.
        while let Some(asked) = descent.wanted() {
            let entries = match self.names_in(at, asked.place(), directory).await? {
                Some(entries) => entries,
                // The commit's own tree named this directory, and a tree
                // never changes: the forge holds the commit no more.
                None if !top => return Err(FilesError::expired(directory)),
                None => {
                    if !self.there(at, directory, after).await? {
                        return Ok(None);
                    }
                    Vec::new()
                }
            };
            top = false;
            descent.listed(asked, Some(entries))?;
        }
        Ok(descent.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::commit;

    #[test]
    fn a_commit_is_forty_or_sixty_four_digits_in_lower_case() {
        for length in [40, 64] {
            assert!(commit(&"0".repeat(length)), "{length}");
            assert!(commit(&"9af".repeat(length)[..length]), "{length}");
            for strange in ["g", "A", "`", "/", ":", "-"] {
                let text = format!("{strange}{}", "0".repeat(length - 1));
                assert!(!commit(&text), "{text}");
            }
        }
        for length in [0, 1, 39, 41, 63, 65] {
            assert!(!commit(&"a".repeat(length)), "{length}");
        }
    }
}
