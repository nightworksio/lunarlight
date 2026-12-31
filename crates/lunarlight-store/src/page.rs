//! The keys under a prefix, read a page at a time.
//!
//! [`Kv::keys`](crate::Kv::keys) reads every key under a prefix at once,
//! which a prefix that grows without end outgrows.
//! [`Kv::page`](crate::Kv::page) reads at most a [`PageSize`] of them, and
//! answers a [`Cursor`] the next page is asked with, until a [`Page`] comes
//! with none.
//!
//! ```
//! use lunarlight_store::{Cursor, Page, PageSize};
//!
//! let notes = ["notes".to_owned()];
//! let keys = ["b", "a", "c"].map(|note| vec!["notes".to_owned(), note.to_owned()]);
//! let two = PageSize::new(2)?;
//!
//! let first = Page::cut(&notes, keys.to_vec(), None, two)?;
//! assert_eq!(first.keys, [keys[1].clone(), keys[0].clone()]);
//!
//! // A cursor crosses to another request as a text, and is read back.
//! let text = first.next.map(|cursor| cursor.expose()).unwrap_or_default();
//! assert_eq!(text, "notes~.notes~b~");
//! let next = Cursor::read(&text)?;
//!
//! let last = Page::cut(&notes, keys.to_vec(), Some(&next), two)?;
//! assert_eq!(last.keys, [keys[2].clone()]);
//! assert!(last.next.is_none());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt;
use std::num::NonZeroUsize;

use lunarlight_secret::REDACTED;

use crate::error::StoreError;
use crate::messages;
use crate::names;

/// What a cursor's text has between the name of its prefix and the name of
/// the key it stands after: a character no name holds.
const SEAM: char = '.';

/// How many keys a page holds at most: at least one, and no more than
/// [`PageSize::MOST`].
///
/// A size outside those is refused and never brought within them. A caller
/// that asks for no keys, or for more than a store answers at once, has a
/// fault that a page of another size would hide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageSize(NonZeroUsize);

impl PageSize {
    /// The most keys a page holds: what every store answers in one read,
    /// and few enough that a page is never the whole of a large prefix.
    pub const MOST: usize = 1000;

    /// A page of at most `keys` keys.
    ///
    /// # Errors
    ///
    /// [`NoPage`] where `keys` is zero or more than [`PageSize::MOST`].
    pub const fn new(keys: usize) -> Result<Self, NoPage> {
        match NonZeroUsize::new(keys) {
            Some(keys) if keys.get() <= Self::MOST => Ok(Self(keys)),
            _ => Err(NoPage),
        }
    }

    /// The most keys the page holds.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0.get()
    }
}

/// Why a page's size was refused: it is zero, or more than
/// [`PageSize::MOST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoPage;

impl NoPage {
    /// The word for this refusal, `no_page`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_page"
    }
}

lunarlight_said::says!(NoPage => messages::page(PageSize::MOST));

impl Error for NoPage {}

/// Where a listing of the keys under a prefix goes on: after one key, in
/// the order of the store that answered it.
///
/// A cursor is asked of the store and the prefix it was answered for. It
/// names no store, so it is the caller's to keep them together; it does
/// name its prefix, and [`under`](Self::under) refuses another's. Its key
/// is always one under that prefix.
///
/// It holds a key, which is no safer to print than a value, so its `Debug`
/// writes a marker, and its text is written by [`expose`](Self::expose)
/// alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Cursor {
    prefix: Vec<String>,
    after: Vec<String>,
}

/// The key is not shown, and neither is the prefix it lies under.
impl fmt::Debug for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Cursor")
            .field(&format_args!("{REDACTED}"))
            .finish()
    }
}

/// The error of a text no cursor is written as. It quotes none of the
/// text, which may hold a key.
fn no_cursor() -> StoreError {
    StoreError::refused("the text is no cursor")
}

impl Cursor {
    /// The cursor of a listing under `prefix` that answered `key` last: a
    /// store makes one for the page it answers.
    ///
    /// A caller makes none from a key it was answered. A store whose pages
    /// are another's stands its cursors after that store's keys, which the
    /// caller never sees, so the place after one of the caller's own is
    /// not one that store reads on from.
    ///
    /// # Errors
    ///
    /// Where `key` is not under `prefix` and longer than it. A cursor's
    /// key is a place among the keys of its prefix, so a store that reads
    /// on from it reads nothing of another prefix.
    pub fn after(prefix: &[String], key: &[String]) -> Result<Self, StoreError> {
        if key.len() > prefix.len() && key.starts_with(prefix) {
            Ok(Self {
                prefix: prefix.to_vec(),
                after: key.to_vec(),
            })
        } else {
            Err(StoreError::refused(
                "a cursor stands after a key under its prefix",
            ))
        }
    }

    /// The key the listing goes on after, for a store asked for a page
    /// under `prefix`.
    ///
    /// # Errors
    ///
    /// Where the cursor was answered for another prefix. Its key would be
    /// a place in another listing, and the page from there would leave out
    /// keys with nothing to say so.
    pub fn under(&self, prefix: &[String]) -> Result<&[String], StoreError> {
        if self.prefix == prefix {
            Ok(&self.after)
        } else {
            Err(StoreError::refused(
                "a cursor is asked of the prefix it was answered for",
            ))
        }
    }

    /// The cursor as a text, for a caller that hands it to whoever asks for
    /// the next page: the name of its prefix, a `.`, and the name of its
    /// key, as [`names`] writes them. So it is letters, digits, `-`, `_`,
    /// `~` and `.` alone, which a URL carries as they are.
    ///
    /// The text names a key. A reader that may not know the keys is handed
    /// it sealed.
    #[must_use]
    pub fn expose(&self) -> String {
        let prefix = names::prefix(&self.prefix);
        let after = names::prefix(&self.after);
        format!("{prefix}{SEAM}{after}")
    }

    /// The cursor `text` is, as [`expose`](Self::expose) writes one.
    ///
    /// # Errors
    ///
    /// Where `text` is not what a cursor is written as, or its key does
    /// not lie under its prefix. The error quotes none of it.
    pub fn read(text: &str) -> Result<Self, StoreError> {
        let (prefix, after) = text.split_once(SEAM).ok_or_else(no_cursor)?;
        // The whole store's prefix has no parts, and so no name.
        let prefix = if prefix.is_empty() {
            Vec::new()
        } else {
            names::read(prefix).ok_or_else(no_cursor)?
        };
        let after = names::read(after).ok_or_else(no_cursor)?;
        Self::after(&prefix, &after).map_err(|_| no_cursor())
    }
}

/// Some of the keys under a prefix, as [`Kv::page`](crate::Kv::page)
/// answers them.
#[derive(Clone, PartialEq, Eq)]
pub struct Page {
    /// The keys, in the store's order, no more of them than was asked for.
    pub keys: Vec<Vec<String>>,
    /// What the next page is asked with, or `None` where the listing is
    /// done.
    pub next: Option<Cursor>,
}

/// No key is shown, and whether a page comes after this one is.
impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("keys", &format_args!("{REDACTED}"))
            .field("next", &self.next)
            .finish()
    }
}

impl Page {
    /// The first `size` of `keys`, which are the keys a listing under
    /// `prefix` has left, in the store's order, with a cursor after the
    /// last of them where `keys` has more.
    ///
    /// A store that reads its keys in order hands them over as it reads
    /// them: no more than one past the page is taken.
    ///
    /// # Errors
    ///
    /// Where the page has a next one and its last key is not under
    /// `prefix`, which no listing under it answers.
    pub fn taken(
        prefix: &[String],
        keys: impl IntoIterator<Item = Vec<String>>,
        size: PageSize,
    ) -> Result<Self, StoreError> {
        let mut left = keys.into_iter();
        let keys: Vec<Vec<String>> = left.by_ref().take(size.get()).collect();
        let next = left
            .next()
            .and(keys.last())
            .map(|last| Cursor::after(prefix, last))
            .transpose()?;
        Ok(Self { keys, next })
    }

    /// The page after `after` of `keys`, which are every key under
    /// `prefix` in any order: how a store that reads all its keys at once
    /// answers a page. The order is that of the keys as lists of their
    /// parts, each part compared byte by byte.
    ///
    /// # Errors
    ///
    /// Where `after` was answered for another prefix, or the page ends at
    /// a key that is not under `prefix`.
    pub fn cut(
        prefix: &[String],
        mut keys: Vec<Vec<String>>,
        after: Option<&Cursor>,
        size: PageSize,
    ) -> Result<Self, StoreError> {
        let after = after.map(|cursor| cursor.under(prefix)).transpose()?;
        keys.sort_unstable();
        let left = keys
            .into_iter()
            .filter(|key| after.is_none_or(|after| key.as_slice() > after));
        Self::taken(prefix, left, size)
    }
}

/// What a sweep of one page of keys came to, as each kind of key that ends
/// is swept: those of `Once`, the ids a remote server took, and what a
/// component over the store keeps, such as a cache's entries or a sign-in's
/// records. One type for all, so a job that sweeps several reads each alike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swept {
    /// How many keys past their end it took away.
    pub removed: usize,
    /// How many keys hold what the sweeper did not write, and were left
    /// alone: a sign that another part of the application shares the
    /// prefix.
    pub foreign: usize,
    /// What the next page is asked with, or `None` where every key was
    /// seen.
    pub next: Option<Cursor>,
}

#[cfg(test)]
mod tests;
