//! A listing read page by page until the caller's own rule says it has
//! what it looks for.
//!
//! A poll of one repository's packages on Forgejo, which lists them by
//! their owner alone, reads the owner's listing: a [`Poll`](crate::Poll)
//! stops at the first page that holds an item the poll before had read,
//! whichever repository it is of, so in a busy owner's listing it stops
//! before a quiet repository's versions. Only the caller knows when it has
//! read far enough: a page of its repository's own, and one older than
//! what it read before. So the listing hands each page's items to the
//! caller's rule, which answers [`Go::On`] or [`Go::Stop`].

use std::fmt;

use lunarlight_http::{After, Flow, Request, Response, Step};

use crate::error::Error;
use crate::list::List;

/// What a caller's rule answers of a page a listing handed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Go {
    /// Read the next page, where there is one.
    On,
    /// Read no more: the caller has what it looks for.
    Stop,
}

/// What a listing read until the caller's rule stopped it found: every
/// item of the pages it read, in the order the forge listed them, and how
/// the read ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sought<T> {
    items: Vec<T>,
    whole: bool,
    stopped: bool,
    total: Option<u64>,
}

impl<T> Sought<T> {
    /// The items.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// The items, taken.
    #[must_use]
    pub fn into_items(self) -> Vec<T> {
        self.items
    }

    /// Whether they are every item the forge lists, as
    /// [`Listed::whole`](crate::Listed::whole) says: the pages read reached
    /// the listing's end, and the forge counts no more than they listed.
    /// It may be so where the rule stopped the read too, at the last page.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.whole
    }

    /// Whether the caller's rule stopped the read.
    #[must_use]
    pub const fn stopped(&self) -> bool {
        self.stopped
    }

    /// Whether the read ended before the rule stopped it and before the
    /// listing's end, as [`Polled::cut`](crate::Polled::cut) says of a
    /// poll: at the most pages it reads, or where the forge listed only
    /// part of it and lists no more, or its next page is outside the API
    /// and the limits [stop there](crate::Limits::stop_outside). What the
    /// caller looks for may lie past it, and nothing read says whether.
    #[must_use]
    pub const fn cut(&self) -> bool {
        !self.whole && !self.stopped
    }

    /// How many items the forge said the listing holds, as its first page
    /// said, as [`Listed::total`](crate::Listed::total) has it.
    #[must_use]
    pub const fn total(&self) -> Option<u64> {
        self.total
    }
}

/// The flow of a listing read until the caller's rule stops it, as
/// [`List::until`] makes it: the items of every page read, or nothing
/// where the forge has no such repository or owner, or shows none to the
/// token.
///
/// Each page is read as [`List`] reads one, and its items, those the
/// listing asks for, are handed to the rule, a page that lists none of
/// them too, as GitHub's issues leave out its pull requests. The rule
/// sees every page before the next is asked for, so it may keep what it
/// likes of each as it goes. A page the forge refuses, or one that names
/// a next page that cannot be read, is refused as the listing refuses it,
/// whatever the rule answered of the page.
pub struct Until<T, F> {
    list: List<T>,
    rule: F,
    most: usize,
    pages: usize,
    found: Vec<T>,
}

impl<T: fmt::Debug, F> fmt::Debug for Until<T, F> {
    /// The listing and how far it read, without the rule, which is code.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Until")
            .field("list", &self.list)
            .field("most", &self.most)
            .field("pages", &self.pages)
            .field("found", &self.found)
            .finish_non_exhaustive()
    }
}

impl<T> List<T> {
    /// The same listing, read page by page until `rule`, handed each
    /// page's items in turn, answers [`Go::Stop`], reading at most
    /// `most_pages`, the first among them, and one where it is none: in
    /// place of the most items and pages of the API's limits, as
    /// [`read_back`](List::read_back) reads, since the caller says how far
    /// to read.
    ///
    /// What it found says whether the rule stopped it, whether it read
    /// every item the forge lists, and whether it was cut before either,
    /// as [`Sought`] has them.
    #[must_use]
    pub fn until<F>(self, most_pages: usize, rule: F) -> Until<T, F>
    where
        F: FnMut(&[T]) -> Go,
    {
        Until {
            list: self,
            rule,
            most: most_pages,
            pages: 0,
            found: Vec::new(),
        }
    }
}

impl<T, F> Until<T, F> {
    /// What was found, `whole` where it is every item the forge lists and
    /// `stopped` where the rule stopped the read.
    fn done(&mut self, whole: bool, stopped: bool) -> Step<Option<Sought<T>>> {
        Step::Done(Some(Sought {
            items: std::mem::take(&mut self.found),
            whole,
            stopped,
            total: self.list.total(),
        }))
    }
}

impl<T, F> Flow for Until<T, F>
where
    F: FnMut(&[T]) -> Go,
{
    type Output = Option<Sought<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.pages = 1;
        self.found.clear();
        self.list.start()
    }

    /// # Errors
    ///
    /// As [`List`]'s.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let Some((page, weighed)) = self.list.read(&response)? else {
            return Ok(Step::Done(None));
        };
        let mut items = page.items;
        items.extend(weighed.into_iter().filter_map(|(_, item)| item));
        let go = (self.rule)(&items);
        self.found.extend(items);
        let stopped = go == Go::Stop;
        let next = match self.list.after(&response, page.end, page.listed)? {
            After::Page(next) => next,
            After::End => return Ok(self.done(true, stopped)),
            After::Unfollowed => return Ok(self.done(false, stopped)),
        };
        if stopped || self.pages >= self.most {
            return Ok(self.done(false, stopped));
        }
        self.pages = self.pages.saturating_add(1);
        Ok(Step::Send(self.list.follow(next)))
    }
}

#[cfg(test)]
mod tests;
