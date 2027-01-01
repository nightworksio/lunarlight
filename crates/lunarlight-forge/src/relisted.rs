//! A listing asked again a page at a time with the validators each page
//! was answered with, which reads every page again only where one changed.

use lunarlight_http::{Flow, Request, Response, Step, Validators};

use crate::error::{Error, Kind};
use crate::list::{End, List, Listed};

/// What a listing asked again by its pages' validators found: that no
/// page changed, or every item it lists, with the validators each page
/// was answered with, for the next time it is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relisted<T> {
    /// No page changed since the validators were given, and no page was
    /// added past them: what the caller kept of the listing is what it
    /// lists.
    Unchanged,
    /// A page changed, or one was added: every item the listing lists,
    /// read again, and the validators each page it read was answered with,
    /// in the order of its pages.
    Listed {
        /// What the listing found.
        listed: Listed<T>,
        /// The validators of each page read, the first page's first.
        validators: Vec<Validators>,
    },
}

/// One page a relisting read: its items, the validators it was answered
/// with, how many items it lists in all, and where the listing stands
/// after it.
#[derive(Debug)]
struct Paged<T> {
    items: Vec<T>,
    validators: Validators,
    listed: usize,
    end: End,
}

/// The flow of a listing asked again by the validators each of its pages
/// was answered with, as [`List::relisted`] makes it: that nothing
/// changed, or every item, or nothing where the forge has no such
/// repository or owner, or shows none to the token.
///
/// Its pages are asked by their numbers, the first page asking only for a
/// change since the first validators, and while a page answers that it
/// did not change, the next is asked with its own. Past the last page the
/// validators name, the next page is asked whatever it holds, as a page
/// may have been added: where it lists nothing, nothing changed. It is not
/// asked where the listing [`ended`](Self::ended) with that page. At the
/// first page that changed, or was added, the pages before it, which did
/// not change, are asked again whatever they hold, as their items are
/// needed, and every page after it the same way, until a page that is not
/// full on GitHub and GitLab, or one that lists nothing on Forgejo, or the
/// one at which the pages have listed as many as each page of a tree
/// Forgejo pages says it holds, ends the listing. The most items and pages of the API's limits bound it as
/// they bound any listing, and one stopped by them is not whole.
#[derive(Debug)]
pub struct Relisting<T> {
    list: List<T>,
    known: Vec<Validators>,
    /// Whether the last page the validators name was the listing's last.
    ended: bool,
    /// Each page read, by its number less one: none for a page that did
    /// not change, until it is asked again.
    read: Vec<Option<Paged<T>>>,
    /// The page last asked for, by its number.
    asking: usize,
    /// The first page that changed, or was added, by its number, once one
    /// did.
    changed: Option<usize>,
}

impl<T> List<T> {
    /// The same listing, asked again by `validators`, those each of its
    /// pages was answered with when it was last listed, the first page's
    /// first, as a [`Relisted::Listed`] hands them back: a poll of a
    /// listing that is not by when each item last changed, which reads
    /// every page again only where one changed. Given none, it is listed
    /// whole as any listing is.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the listing is of a GraphQL connection,
    /// which is asked by `POST` and carries no validators.
    pub fn relisted(self, validators: Vec<Validators>) -> Result<Relisting<T>, Error> {
        if self.of_graph() {
            return Err(Error::new(Kind::Unsupported));
        }
        Ok(Relisting {
            list: self,
            known: validators,
            ended: false,
            read: Vec::new(),
            asking: 0,
            changed: None,
        })
    }
}

impl<T> Relisting<T> {
    /// The same relisting, told that the listing ended with the last page
    /// its validators name, as it did where what was listed with them was
    /// [`whole`](Listed::whole): where none of those pages changed, nothing
    /// was added either, and no page past them is asked, which has no
    /// validators and so counts against a rate limit every time.
    ///
    /// The last page of a listing is one that is not full, or lists nothing
    /// where the forge is read to such a page, so an item added changes it.
    /// Told so of a listing its limits stopped, it says nothing changed
    /// where a later page did; and told nothing by its validators, it is
    /// listed whole as it is without this.
    #[must_use]
    pub fn ended(mut self) -> Self {
        self.ended = true;
        self
    }

    /// The request for the page numbered `number`, asked only for a change
    /// since its validators where no page has changed yet and the
    /// validators name it.
    fn ask(&mut self, number: usize) -> Request {
        self.asking = number;
        let request = self.list.numbered(number);
        match self.asked_with(number) {
            Some(validators) => validators.asked(request),
            None => request,
        }
    }

    /// The validators the page numbered `number` is asked with, where no page
    /// has changed yet and the validators name it.
    fn asked_with(&self, number: usize) -> Option<&Validators> {
        let known = number.checked_sub(1).and_then(|at| self.known.get(at));
        known.filter(|_| self.changed.is_none())
    }

    /// The page after the changed one and those read past it, or what was
    /// found, where the listing ends or its limits stop it.
    fn onward(&mut self) -> Step<Option<Relisted<T>>> {
        let limits = self.list.limits();
        let last = self.read.last().and_then(Option::as_ref);
        let listed = self.read.iter().flatten().map(|page| page.listed).sum();
        let goes_on = match last.map(|page| page.end.clone().at(listed)) {
            Some(End::Paged) => last.is_some_and(|page| self.list.full(page.listed)),
            _ => false,
        };
        let cut =
            matches!(last.map(|page| &page.end), Some(End::Cut)) || self.list.holds_more(listed);
        let items: usize = self
            .read
            .iter()
            .flatten()
            .map(|page| page.items.len())
            .sum();
        if !goes_on {
            return self.done(!cut);
        }
        if items >= limits.most_items() || self.asking >= limits.most_pages() {
            return self.done(false);
        }
        Step::Send(self.ask(self.asking.saturating_add(1)))
    }

    /// Every page read, its items in order, `whole` where they are every
    /// item the listing lists.
    fn done(&mut self, whole: bool) -> Step<Option<Relisted<T>>> {
        let most = self.list.limits().most_items();
        let mut items = Vec::new();
        let mut validators = Vec::new();
        for page in std::mem::take(&mut self.read).into_iter().flatten() {
            items.extend(page.items);
            validators.push(page.validators);
        }
        let whole = whole && items.len() <= most;
        items.truncate(most);
        Step::Done(Some(Relisted::Listed {
            listed: Listed::counted(items, whole, self.list.total()),
            validators,
        }))
    }
}

impl<T> Flow for Relisting<T> {
    type Output = Option<Relisted<T>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.read.clear();
        self.changed = None;
        self.ask(1)
    }

    /// # Errors
    ///
    /// Where the forge refuses a page, answers one that is too long or not
    /// a listing, or answers that a page asked whatever it holds did not
    /// change.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let number = self.asking;
        let known = self.known.len();
        let asked_with = self.asked_with(number);
        if asked_with.is_some_and(|validators| validators.unchanged(&response)) {
            self.read.push(None);
            let pages = self.list.limits().most_pages();
            if number >= known && (self.ended || number >= pages) {
                // No page the validators name changed, and none past them is
                // read: the listing ended with them, or its limits do.
                return Ok(Step::Done(Some(Relisted::Unchanged)));
            }
            return Ok(Step::Send(self.ask(number.saturating_add(1))));
        }
        let Some((page, weighed)) = self.list.read(&response)? else {
            return Ok(Step::Done(None));
        };
        let mut items = page.items;
        items.extend(weighed.into_iter().filter_map(|(_, item)| item));
        let paged = Paged {
            items,
            validators: Validators::of(&response),
            listed: page.listed,
            end: page.end,
        };
        if self.changed.is_none() && number > known && known > 0 && paged.listed == 0 {
            // Every page the validators name did not change, and none was
            // added past them.
            return Ok(Step::Done(Some(Relisted::Unchanged)));
        }
        let at = number.saturating_sub(1);
        if let Some(slot) = self.read.get_mut(at) {
            *slot = Some(paged);
        } else {
            self.read.push(Some(paged));
        }
        let changed = *self.changed.get_or_insert(number);
        // The pages before the one that changed did not, and are asked
        // again for their items, the first first.
        if let Some(unread) = self.read.iter().take(changed).position(Option::is_none) {
            return Ok(Step::Send(self.ask(unread.saturating_add(1))));
        }
        self.asking = self.read.len();
        Ok(self.onward())
    }
}

#[cfg(test)]
mod tests;
